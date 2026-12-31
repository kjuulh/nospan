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

#[cfg(feature = "grpc")]
mod grpc {
    use std::time::Instant;

    use super::*;
    use support::grpc::GrpcCollector;

    fn names(collector: &GrpcCollector) -> Vec<String> {
        let requests = collector.requests();
        let spans = requests
            .iter()
            .flat_map(|r| &r.resource_spans)
            .flat_map(|rs| &rs.scope_spans)
            .flat_map(|ss| &ss.spans);
        spans.map(|s| s.name.clone()).collect()
    }

    #[test]
    fn generic_protocol_exports_over_grpc_to_the_endpoint_as_is() {
        let collector = GrpcCollector::start();
        run(&[
            ("OTEL_EXPORTER_OTLP_ENDPOINT", &collector.endpoint),
            ("OTEL_EXPORTER_OTLP_PROTOCOL", "grpc"),
        ]);
        assert_eq!(names(&collector), ["demo sync"]);
    }

    #[test]
    fn signal_protocol_wins_over_the_generic_one() {
        let collector = GrpcCollector::start();
        run(&[
            ("OTEL_EXPORTER_OTLP_TRACES_ENDPOINT", &collector.endpoint),
            ("OTEL_EXPORTER_OTLP_PROTOCOL", "http/protobuf"),
            ("OTEL_EXPORTER_OTLP_TRACES_PROTOCOL", "grpc"),
        ]);
        assert_eq!(names(&collector), ["demo sync"]);
    }

    #[test]
    fn works_when_the_tool_runs_its_own_tokio_runtime() {
        let collector = GrpcCollector::start();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            run(&[
                ("OTEL_EXPORTER_OTLP_ENDPOINT", &collector.endpoint),
                ("OTEL_EXPORTER_OTLP_PROTOCOL", "grpc"),
            ]);
        });
        assert_eq!(names(&collector), ["demo sync"]);
    }

    #[test]
    fn grpc_with_a_spool_does_not_spill() {
        let dir = spool::scratch();
        let started = Instant::now();
        run(&[
            ("NOSPAN_SPOOL", dir.to_str().unwrap()),
            ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://127.0.0.1:9"),
            ("OTEL_EXPORTER_OTLP_PROTOCOL", "grpc"),
            ("OTEL_EXPORTER_OTLP_TIMEOUT", "500"),
        ]);
        assert!(started.elapsed().as_secs() < 5, "bounded by the deadline");
        assert!(spool::files(&dir, "traces").is_empty());
        let _ = fs::remove_dir_all(dir);
    }
}
