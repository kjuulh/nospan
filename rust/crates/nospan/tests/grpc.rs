//! `OTEL_EXPORTER_OTLP_{,<SIGNAL>_}PROTOCOL=grpc`: direct export over gRPC
//! with the `grpc` feature, http/protobuf without it. The spool always gets
//! HTTP bodies.

mod support;

use std::{collections::HashMap, fs};

use nospan::Config;
use support::spool;

fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> + use<> {
    let vars: HashMap<String, String> = pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    move |key| vars.get(key).cloned()
}

fn run(pairs: &[(&str, &str)]) {
    let tel = nospan::init_with_env(Config::new("demo", "1"), env(pairs));
    assert!(tel.is_enabled());
    tel.record_invocation(&["demo".into(), "sync".into()], &[]);
    let _ = tel.finish(0);
}

#[test]
fn spool_only_writes_http_bodies_whatever_the_protocol() {
    let dir = spool::scratch();
    let path = dir.to_str().unwrap();
    run(&[
        ("NOSPAN_SPOOL", path),
        ("OTEL_EXPORTER_OTLP_PROTOCOL", "grpc"),
    ]);
    assert_eq!(spool::spans(&dir).len(), 1);
    fs::remove_dir_all(dir).unwrap();
}

#[cfg(not(feature = "grpc"))]
#[test]
fn without_the_feature_grpc_falls_back_to_http() {
    let collector = support::Collector::start();
    let tel = nospan::init_with_env(
        Config::new("demo", "1"),
        collector.env(&[("OTEL_EXPORTER_OTLP_PROTOCOL", "grpc")]),
    );
    let _ = tel.finish(0);
    assert_eq!(collector.spans().len(), 1);
}
