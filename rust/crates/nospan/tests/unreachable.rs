//! An unreachable collector must not slow the tool down at exit: one
//! attempt bounded by the connect budget, no retries.

mod support;

use std::time::{Duration, Instant};

use nospan::Config;
use support::spool::{files, scratch};

/// Well above the 100 ms connect budget, so a loaded machine running the
/// whole suite in parallel passes; well below the 2 s request timeout a
/// regression to waiting on the collector would cost.
const BUDGET: Duration = Duration::from_millis(1000);

fn finish_with(pairs: Vec<(&'static str, String)>) -> Duration {
    let env = move |key: &str| {
        pairs
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.clone())
    };
    let tel = nospan::init_with_env(Config::new("demo", "1"), env);
    assert!(tel.is_enabled());
    let started = Instant::now();
    let _ = tel.finish(0);
    started.elapsed()
}

fn endpoint(url: &str) -> Vec<(&'static str, String)> {
    vec![("OTEL_EXPORTER_OTLP_ENDPOINT", url.to_owned())]
}

#[test]
fn refused_connection_costs_no_retries() {
    let elapsed = finish_with(endpoint("http://127.0.0.1:1"));
    assert!(elapsed < BUDGET, "{elapsed:?}");
}

#[test]
fn blackholed_address_costs_the_connect_budget() {
    // Unroutable: either dropped (connect timeout) or refused by the stack.
    let elapsed = finish_with(endpoint("http://10.255.255.1:4318"));
    assert!(elapsed < BUDGET, "{elapsed:?}");
}

#[test]
fn unreachable_collector_spills_to_the_spool() {
    let dir = scratch();
    let mut env = endpoint("http://10.255.255.1:4318");
    env.push(("NOSPAN_SPOOL", dir.display().to_string()));
    let elapsed = finish_with(env);
    assert!(elapsed < BUDGET, "{elapsed:?}");
    assert_eq!(files(&dir, "traces").len(), 1);
    std::fs::remove_dir_all(dir).unwrap();
}
