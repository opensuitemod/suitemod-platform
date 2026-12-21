use std::{borrow::Cow, cell::Cell};

use suitemod_platform_access::{
    Access, AccessError, Directory, Grants, Lookup, Membership, Permission, Policy, PolicyError,
};
use suitemod_platform_core::{Application, Availability, Configuration, Module, Platform};

#[derive(Clone, Copy)]
enum Key {
    Enter,
    Alternate,
    Export,
    Read,
    Billing,
}

impl Permission for Key {
    fn key(self) -> &'static str {
        match self {
            Self::Enter => "enter staff",
            Self::Alternate => "enter personnel",
            Self::Export => "export staff",
            Self::Read => "read staff",
            Self::Billing => "enter billing",
        }
    }
}

fn platform() -> Platform {
    let staff = Application::new("staff")
        .with_module(Module::new("directory").enabled_by_default())
        .with_module(Module::new("exports").requires("directory"));
    Platform::new([staff, Application::new("billing").required()], []).unwrap()
}

fn staff() -> Policy {
    Policy::new("staff", Key::Enter)
        .or_entry(Key::Alternate)
        .action(Key::Read)
        .module_action(Key::Export, "exports")
}

struct Store {
    calls: Cell<usize>,
    data: Lookup<'static, u64, u32, &'static str>,
}

impl Store {
    fn new() -> Self {
        let mut configuration = Configuration::default();
        configuration.applications.insert("staff".into(), true);
        configuration
            .modules
            .insert("staff".into(), [("exports".into(), true)].into());
        let grants = Grants {
            direct: ["enter staff".into()].into(),
            roles: [("Manager".into(), ["export staff".into()].into())].into(),
        };
        Self {
            calls: Cell::new(0),
            data: Ok(Some(Membership {
                user: 7,
                organization: 42,
                application: "staff".into(),
                active: true,
                eligible: true,
                configuration: Cow::Owned(configuration),
                grants,
            })),
        }
    }

    fn current(&mut self) -> &mut Membership<'static, u64, u32> {
        self.data.as_mut().unwrap().as_mut().unwrap()
    }

    fn export(&self, access: &Access) -> Result<(), AccessError<&'static str>> {
        access.authorize(self, &7, &42, "staff", Key::Export)
    }
}

impl Directory for Store {
    type UserId = u64;
    type OrganizationId = u32;
    type Error = &'static str;

    // Deliberately ignore the requested keys so a wrong source row reaches the policy check.
    fn lookup(&self, _: &u64, _: &u32, _: &str) -> Lookup<'_, u64, u32, Self::Error> {
        self.calls.set(self.calls.get() + 1);
        let Some(row) = self.data.as_ref().map_err(|err| *err)? else {
            return Ok(None);
        };
        Ok(Some(Membership {
            user: row.user,
            organization: row.organization,
            application: row.application.clone(),
            eligible: row.eligible,
            active: row.active,
            configuration: Cow::Borrowed(&row.configuration),
            grants: row.grants.clone(),
        }))
    }
}

#[test]
fn checks_entry_and_action_with_one_fresh_lookup_each_time() {
    let access = Access::new(platform(), [staff()]).unwrap();
    let mut store = Store::new();
    assert_eq!(store.export(&access), Ok(()));
    assert_eq!(store.calls.get(), 1);
    store.current().grants.roles.clear();
    assert_eq!(store.export(&access), Err(AccessError::MissingPermission));
    assert_eq!(store.calls.get(), 2);
    assert_eq!(access.enter(&store, &7, &42, "staff"), Ok(()));
    assert_eq!(store.calls.get(), 3);
    store.current().grants.direct.clear();
    assert_eq!(
        access.enter(&store, &7, &42, "staff"),
        Err(AccessError::MissingEntry)
    );
}

#[test]
fn removing_one_grant_source_preserves_other_grants() {
    let access = Access::new(platform(), [staff()]).unwrap();
    let mut store = Store::new();
    store.current().grants.direct.insert("export staff".into());
    store.current().grants.roles.clear();
    assert!(store.export(&access).is_ok());
    store.current().grants.direct.remove("export staff");
    store.current().grants.roles = [
        ("Team".into(), ["export staff".into()].into()),
        ("Audit".into(), ["export staff".into()].into()),
    ]
    .into();
    store.current().grants.roles.remove("Team");
    assert!(store.export(&access).is_ok());
    store.current().grants.roles.remove("Audit");
    assert_eq!(store.export(&access), Err(AccessError::MissingPermission));
}

#[test]
fn exact_entry_and_action_permissions_have_distinct_meanings() {
    let access = Access::new(platform(), [staff()]).unwrap();
    let mut store = Store::new();
    store.current().grants.direct =
        ["*".into(), "Enter staff".into(), "enter billing".into()].into();
    assert_eq!(store.export(&access), Err(AccessError::MissingEntry));
    store
        .current()
        .grants
        .roles
        .insert("Operator".into(), ["enter personnel".into()].into());
    assert!(store.export(&access).is_ok());
    assert_eq!(
        access.authorize(&store, &7, &42, "staff", Key::Read),
        Err(AccessError::MissingPermission)
    );
    store.current().grants.direct.insert("read staff".into());
    assert!(
        access
            .authorize(&store, &7, &42, "staff", Key::Read)
            .is_ok()
    );
    assert_eq!(
        access.authorize(&store, &7, &42, "staff", Key::Alternate),
        Err(AccessError::UnknownAction)
    );
}

#[test]
fn a_foreign_grant_never_authorizes_a_staff_action() {
    let access = Access::new(platform(), [staff(), Policy::new("billing", Key::Billing)]).unwrap();
    let mut store = Store::new();
    store.current().grants.direct.insert("enter billing".into());
    assert_eq!(
        access.authorize(&store, &7, &42, "staff", Key::Billing),
        Err(AccessError::UnknownAction)
    );
    store.current().application = "billing".into();
    assert!(access.enter(&store, &7, &42, "billing").is_ok());
    assert_eq!(
        access.authorize(&store, &7, &42, "billing", Key::Export),
        Err(AccessError::UnknownAction)
    );
}

#[test]
fn missing_policy_identity_mismatch_and_lookup_failure_never_fall_back_to_grants() {
    let access = Access::new(platform(), [staff()]).unwrap();
    let mut store = Store::new();
    assert_eq!(
        access.enter(&store, &7, &42, "billing"),
        Err(AccessError::NoPolicy)
    );
    assert_eq!(store.calls.get(), 0);
    assert_eq!(
        access.enter(&store, &8, &42, "staff"),
        Err(AccessError::MismatchedContext)
    );
    assert_eq!(
        access.enter(&store, &7, &43, "staff"),
        Err(AccessError::MismatchedContext)
    );
    store.current().application = "billing".into();
    assert_eq!(store.export(&access), Err(AccessError::MismatchedContext));
    store.data = Ok(None);
    assert_eq!(store.export(&access), Err(AccessError::NoMembership));
    store.data = Err("offline");
    assert_eq!(
        store.export(&access),
        Err(AccessError::Directory("offline"))
    );
}

#[test]
fn suspension_eligibility_and_configuration_are_checked_for_each_operation() {
    let access = Access::new(platform(), [staff()]).unwrap();
    let mut store = Store::new();
    store.current().active = false;
    assert_eq!(store.export(&access), Err(AccessError::Inactive));
    store.current().active = true;
    store.current().eligible = false;
    assert_eq!(store.export(&access), Err(AccessError::Ineligible));
    store.current().eligible = true;
    store.current().configuration.to_mut().applications.clear();
    assert_eq!(
        store.export(&access),
        Err(AccessError::Unavailable(Availability::ApplicationDisabled))
    );
    let config = store.current().configuration.to_mut();
    access
        .platform()
        .set_application(config, "staff", true)
        .unwrap();
    config
        .modules
        .get_mut("staff")
        .unwrap()
        .insert("directory".into(), false);
    assert_eq!(
        store.export(&access),
        Err(AccessError::Unavailable(Availability::BlockedBy(
            "directory".into()
        )))
    );
    assert!(access.enter(&store, &7, &42, "staff").is_ok());
}

#[test]
fn registration_rejects_unowned_targets_and_ambiguous_grants() {
    assert_eq!(
        Access::new(platform(), [staff(), staff()]).unwrap_err(),
        PolicyError::DuplicateApplication("staff".into())
    );
    assert_eq!(
        Access::new(platform(), [Policy::new("absent", Key::Enter)]).unwrap_err(),
        PolicyError::UnknownApplication("absent".into())
    );
    assert_eq!(
        Access::new(
            platform(),
            [
                staff(),
                Policy::new("billing", Key::Billing).action(Key::Export)
            ]
        )
        .unwrap_err(),
        PolicyError::DuplicatePermission("export staff")
    );
    assert_eq!(
        Access::new(platform(), [staff().action(Key::Enter)]).unwrap_err(),
        PolicyError::DuplicatePermission("enter staff")
    );
    assert_eq!(
        Access::new(
            platform(),
            [Policy::new("billing", Key::Billing).module_action(Key::Read, "directory")]
        )
        .unwrap_err(),
        PolicyError::UnknownModule {
            application: "billing".into(),
            module: "directory".into()
        }
    );
}

#[test]
fn malformed_permission_keys_are_rejected_without_normalizing_them() {
    #[derive(Clone, Copy)]
    struct Invalid(&'static str);
    impl Permission for Invalid {
        fn key(self) -> &'static str {
            self.0
        }
    }
    for key in ["", " read", "read ", "read\nrecords"] {
        assert_eq!(
            Access::new(platform(), [Policy::new("staff", Invalid(key))]).unwrap_err(),
            PolicyError::InvalidPermission(key)
        );
    }
}

#[test]
fn immutable_registrations_can_be_shared_by_worker_threads() {
    fn shareable<T: Send + Sync + 'static>() {}
    shareable::<Access>();
}

#[test]
fn lookup_errors_keep_the_cause_out_of_the_access_message() {
    use std::error::Error;
    let private = "directory failure for internal tenant 301";
    let error = AccessError::Directory(std::io::Error::other(private));
    assert!(!error.to_string().contains(private));
    assert_eq!(error.source().unwrap().to_string(), private);
    let denied = AccessError::<std::io::Error>::NoMembership;
    assert!(denied.source().is_none());
    assert_ne!(denied.to_string(), error.to_string());
}
