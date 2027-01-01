//! init, parse and finish must not panic inside a tool's tokio runtime,
//! whether the collector answers, refuses, or the endpoint is invalid.

mod support;

use clap::Parser;
use nospan::Config;
use support::{Collector, spool::scratch};

#[derive(Parser)]
struct Cli {
    #[arg(long)]
    verbose: bool,
}

fn run(env: impl Fn(&str) -> Option<String>) {
    let tel = nospan::init_with_env(Config::new("demo", "1"), env);
    let _: Cli = tel.parse_from(["demo", "--verbose"]).unwrap();
    let _ = tel.finish(0);
}

fn env(pairs: &[(&str, String)]) -> impl Fn(&str) -> Option<String> + use<> {
    let pairs: Vec<(String, String)> = pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect();
    move |key| pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
}

/// Runs `case` on a multi-thread runtime, on one of its workers, and on a
/// current-thread runtime.
fn each_runtime(case: impl Fn() + Send + Sync + Clone + 'static) {
    let multi = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let (first, second) = (case.clone(), case.clone());
    multi.block_on(async move { first() });
    multi.block_on(async move { tokio::spawn(async move { second() }).await.unwrap() });
    let current = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    current.block_on(async move { case() });
}

#[test]
fn exports_from_inside_a_runtime() {
    let collector = std::sync::Arc::new(Collector::start());
    let url = collector.url().to_owned();
    each_runtime(move || run(env(&[("OTEL_EXPORTER_OTLP_ENDPOINT", url.clone())])));
    assert_eq!(collector.spans().len(), 3);
}

#[test]
fn refused_endpoint_inside_a_runtime() {
    each_runtime(|| {
        run(env(&[(
            "OTEL_EXPORTER_OTLP_ENDPOINT",
            "http://127.0.0.1:1".into(),
        )]))
    });
}

#[test]
fn refused_endpoint_with_spool_inside_a_runtime() {
    each_runtime(|| {
        let dir = scratch();
        run(env(&[
            ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://127.0.0.1:1".into()),
            ("NOSPAN_SPOOL", dir.display().to_string()),
        ]));
        assert_eq!(support::spool::files(&dir, "traces").len(), 1);
    });
}

#[test]
fn invalid_endpoint_inside_a_runtime() {
    each_runtime(|| {
        run(env(&[(
            "OTEL_EXPORTER_OTLP_ENDPOINT",
            "http://[::1".into(),
        )]))
    });
}
