//! Cost of a single decision for the last module of a fully enabled chain.
//! Excludes registration, user authorization, I/O and database access.
use std::hint::black_box;
use std::time::Instant;
use suitemod_platform_core::{Application, Availability, Configuration, Module, Platform};

fn main() {
    if cfg!(debug_assertions) {
        return;
    }
    for (size, samples) in [(8, 50_000), (64, 5_000), (256, 1_000)] {
        let mut app = Application::new("staff");
        let mut state = Configuration::default();
        let saved = state.modules.entry("staff".into()).or_default();
        for i in 0..size {
            let id = format!("m{i}");
            saved.insert(id.clone(), true);
            let mut module = Module::new(id);
            if i > 0 {
                module = module.requires(format!("m{}", i - 1));
            }
            app = app.with_module(module);
        }
        let host = Platform::new([app], []).unwrap();
        host.set_application(&mut state, "staff", true).unwrap();
        let last = format!("m{}", size - 1);
        let query = || host.availability(black_box(&state), "staff", black_box(&last));
        assert_eq!(query(), Availability::Enabled);
        let mut times = [0; 7];
        for time in &mut times {
            let start = Instant::now();
            for _ in 0..samples {
                black_box(query());
            }
            *time = start.elapsed().as_nanos() / samples;
        }
        times.sort_unstable();
        println!(
            "{size} modules, median {} ns/check, range {}..{}",
            times[3], times[0], times[6]
        );
    }
}
