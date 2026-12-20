use crate::Availability;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// Explicit choices keyed by stable identifier.
pub type States = BTreeMap<String, bool>;

/// A trusted definition. Identifiers are validated when the catalog is built.
#[derive(Debug, Clone)]
#[must_use]
pub struct Module {
    id: String,
    default: bool,
    requires: BTreeSet<String>,
}

impl Module {
    /// Declare an opt-in module.
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            default: false,
            requires: BTreeSet::new(),
        }
    }

    /// Use an enabled default when no explicit choice exists.
    pub fn enabled_by_default(mut self) -> Self {
        self.default = true;
        self
    }

    /// Add a prerequisite in the same application. All prerequisites must hold.
    pub fn requires(mut self, id: impl Into<String>) -> Self {
        self.requires.insert(id.into());
        self
    }
}

/// Errors in a module graph or a proposed configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModuleError {
    /// Expected a stable lowercase identifier with at most 64 ASCII bytes.
    InvalidId(String),
    /// More than one definition claimed the same identifier.
    Duplicate(String),
    /// The module requires an unregistered identifier.
    MissingDependency {
        /// Module declaring the dependency.
        module: String,
        /// Absent module.
        dependency: String,
    },
    /// Ordered cycle including the repeated starting module.
    Cycle(Vec<String>),
    /// The proposed edit names an uninstalled module.
    Unknown(String),
    /// The enabled module has a disabled prerequisite.
    Unsatisfied {
        /// Module being enabled.
        module: String,
        /// Required module that needs enabling first.
        dependency: String,
    },
}

impl fmt::Display for ModuleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidId(id) => write!(f, "invalid module identifier {id:?}"),
            Self::Duplicate(id) => write!(f, "duplicate module {id}"),
            Self::MissingDependency { module, dependency } => {
                write!(f, "{module} requires missing module {dependency}")
            }
            Self::Cycle(path) => write!(f, "module cycle {}", path.join(" -> ")),
            Self::Unknown(id) => write!(f, "unknown module {id}"),
            Self::Unsatisfied { module, dependency } => {
                write!(f, "enable {dependency} before enabling {module}")
            }
        }
    }
}

impl std::error::Error for ModuleError {}

/// Known choices after defaults and prerequisite evaluation.
/// Neither view includes dormant keys from absent packages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolution {
    /// Configured choices with defaults filled in.
    pub configured: States,
    /// Choices after disabling modules with unmet dependencies.
    pub effective: States,
}

// Resolve dependency names once at registration. These indices are private to
// this immutable catalog. Only stable string identifiers reach stored settings.
#[derive(Debug, Clone)]
struct Node {
    id: String,
    default: bool,
    requires: Vec<usize>,
}

impl Node {
    fn configured(&self, saved: &States) -> bool {
        saved.get(&self.id).copied().unwrap_or(self.default)
    }

    fn blocker(&self, effective: &[bool]) -> Option<usize> {
        self.requires.iter().copied().find(|&i| !effective[i])
    }
}

/// An immutable graph local to one application.
#[derive(Debug, Clone)]
pub struct ModuleCatalog {
    // Every edge points to an earlier position in this ordering.
    nodes: Vec<Node>,
    positions: BTreeMap<String, usize>,
}

impl ModuleCatalog {
    /// Reject duplicate or invalid IDs, missing prerequisites, cycles and invalid defaults.
    pub fn new(modules: impl IntoIterator<Item = Module>) -> Result<Self, ModuleError> {
        let mut indexed = BTreeMap::new();
        for module in modules {
            if !super::valid_id(&module.id) {
                return Err(ModuleError::InvalidId(module.id));
            }
            let id = module.id.clone();
            if indexed.insert(id.clone(), module).is_some() {
                return Err(ModuleError::Duplicate(id));
            }
        }
        let mut nodes = Vec::with_capacity(indexed.len());
        let mut positions = BTreeMap::new();
        for id in dependency_order(&indexed)? {
            let module = &indexed[&id];
            let requires = module.requires.iter().map(|key| positions[key]).collect();
            positions.insert(id.clone(), nodes.len());
            nodes.push(Node {
                id,
                default: module.default,
                requires,
            });
        }
        let catalog = Self { nodes, positions };
        catalog.validate_choices(&States::new(), true)?;
        Ok(catalog)
    }

    /// Iterate over installed identifiers in dependency order.
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.nodes.iter().map(|node| node.id.as_str())
    }

    /// Does this installation include the specified module?
    pub fn contains(&self, id: &str) -> bool {
        self.positions.contains_key(id)
    }

    fn effective_before(&self, saved: &States, end: usize) -> Vec<bool> {
        let mut active = Vec::with_capacity(end);
        for node in &self.nodes[..end] {
            active.push(node.configured(saved) && node.blocker(&active).is_none());
        }
        active
    }

    /// Read saved choices defensively. A disabled ancestor blocks its entire subtree.
    pub fn resolve(&self, saved: &States) -> Resolution {
        let configured = self
            .nodes
            .iter()
            .map(|node| (node.id.clone(), node.configured(saved)))
            .collect();
        let effective = self
            .ids()
            .map(str::to_owned)
            .zip(self.effective_before(saved, self.nodes.len()))
            .collect();
        Resolution {
            configured,
            effective,
        }
    }

    pub(super) fn availability(&self, id: &str, saved: &States) -> Availability {
        let Some(&index) = self.positions.get(id) else {
            return Availability::NotInstalled;
        };
        let node = &self.nodes[index];
        if !node.configured(saved) {
            return Availability::Disabled;
        }
        if !node.requires.is_empty()
            && let Some(i) = node.blocker(&self.effective_before(saved, index))
        {
            return Availability::BlockedBy(self.nodes[i].id.clone());
        }
        Availability::Enabled
    }

    /// Check an explicit selection. Missing prerequisites count as off.
    /// For partial edits use [`Self::merge`] instead.
    pub fn validate(&self, states: &States) -> Result<(), ModuleError> {
        self.check_keys(states)?;
        self.validate_choices(states, false)
    }

    fn validate_choices(&self, states: &States, include_defaults: bool) -> Result<(), ModuleError> {
        let selected = |node: &Node| {
            states
                .get(&node.id)
                .copied()
                .unwrap_or(include_defaults && node.default)
        };
        for node in &self.nodes {
            if selected(node)
                && let Some(&i) = node.requires.iter().find(|&&i| !selected(&self.nodes[i]))
            {
                return Err(ModuleError::Unsatisfied {
                    module: node.id.clone(),
                    dependency: self.nodes[i].id.clone(),
                });
            }
        }
        Ok(())
    }

    fn check_keys(&self, states: &States) -> Result<(), ModuleError> {
        if let Some(id) = states.keys().find(|id| !self.contains(id)) {
            return Err(ModuleError::Unknown(id.clone()));
        }
        Ok(())
    }

    /// Apply a partial edit to a copy. Reject unknown edits, retain dormant settings
    /// and validate the merged configuration without materializing defaults in storage.
    pub fn merge(&self, saved: &States, edits: States) -> Result<States, ModuleError> {
        self.check_keys(&edits)?;
        let mut result = saved.clone();
        result.extend(edits);
        self.validate_choices(&result, true)?;
        Ok(result)
    }
}

// Walk explicitly so a deep graph cannot exhaust the call stack.
fn dependency_order(modules: &BTreeMap<String, Module>) -> Result<Vec<String>, ModuleError> {
    let mut order = Vec::with_capacity(modules.len());
    let mut done = BTreeSet::new();
    for root in modules.values() {
        if done.contains(&root.id) {
            continue;
        }
        let mut stack = vec![(&root.id, root.requires.iter())];
        let mut visiting = BTreeMap::from([(&root.id, 0)]);
        while let Some((id, children)) = stack.last_mut() {
            let id = *id;
            let Some(next) = children.next() else {
                stack.pop();
                visiting.remove(id);
                done.insert(id);
                order.push(id.clone());
                continue;
            };
            if done.contains(next) {
                continue;
            }
            if let Some(&start) = visiting.get(next) {
                let mut cycle: Vec<_> = stack[start..]
                    .iter()
                    .map(|(key, _)| (*key).clone())
                    .collect();
                cycle.push(next.clone());
                return Err(ModuleError::Cycle(cycle));
            }
            let dependency = modules
                .get(next)
                .ok_or_else(|| ModuleError::MissingDependency {
                    module: id.clone(),
                    dependency: next.clone(),
                })?;
            visiting.insert(next, stack.len());
            stack.push((next, dependency.requires.iter()));
        }
    }
    Ok(order)
}
