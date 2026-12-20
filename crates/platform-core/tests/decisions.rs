//! Compare both public read paths with a small independent recursive evaluator.
//! Enumerate every edge subset in a four-node DAG with a fixed topological order.
use suitemod_platform_core::{Application, Availability, Configuration, Module, Platform, States};

const IDS: [&str; 4] = ["alpha", "bravo", "charlie", "delta"];

fn enabled(index: usize, choices: u8, graph: &[Vec<usize>]) -> bool {
    choices & (1 << index) != 0 && graph[index].iter().all(|&i| enabled(i, choices, graph))
}

#[test]
fn module_screen_and_runtime_agree_for_all_four_node_graphs() {
    for edges in 0..64 {
        let mut graph = vec![vec![]; 4];
        let mut bit = 0;
        let mut app = Application::new("demo").required();
        // Edges to higher indices force registration order to differ from evaluation order.
        for (i, id) in IDS.iter().enumerate() {
            let mut module = Module::new(*id);
            for (j, parent) in IDS.iter().enumerate().skip(i + 1) {
                if edges & (1 << bit) != 0 {
                    graph[i].push(j);
                    module = module.requires(*parent);
                }
                bit += 1;
            }
            app = app.with_module(module);
        }
        let host = Platform::new([app], []).unwrap();
        let catalog = host.modules("demo").unwrap();
        for choices in 0..16u8 {
            let mut settings = Configuration::default();
            let saved: States = IDS
                .iter()
                .enumerate()
                .map(|(i, id)| ((*id).to_owned(), choices & (1 << i) != 0))
                .collect();
            let screen = catalog.resolve(&saved);
            settings.modules.insert("demo".into(), saved);
            for (i, id) in IDS.iter().enumerate() {
                let runtime = host.availability(&settings, "demo", id);
                let expected = if choices & (1 << i) == 0 {
                    Availability::Disabled
                } else if let Some(&parent) =
                    graph[i].iter().find(|&&j| !enabled(j, choices, &graph))
                {
                    Availability::BlockedBy(IDS[parent].to_owned())
                } else {
                    Availability::Enabled
                };
                assert_eq!(
                    runtime, expected,
                    "edges {edges}, flags {choices}, module {id}"
                );
                assert_eq!(screen.effective[*id], enabled(i, choices, &graph));
            }
        }
    }
}
