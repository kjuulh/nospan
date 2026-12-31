//! Opt-in metrics: exported once at finish, delta, no per-process attributes.
#![cfg(feature = "metrics")]

mod support;

use std::{collections::HashMap, fs, path::Path};

use nospan::Config;
use opentelemetry_proto::tonic::{
    collector::metrics::v1::ExportMetricsServiceRequest,
    metrics::v1::{AggregationTemporality, Metric, metric::Data},
};
use prost::Message;
use support::{spool, string};

fn run(spool: &Path, opt_in: bool) {
    let vars = HashMap::from([(
        "NOSPAN_SPOOL".to_owned(),
        spool.to_str().unwrap().to_owned(),
    )]);
    let config = Config::new("demo", "1").metrics(opt_in);
    let tel = nospan::init_with_env(config, move |k| vars.get(k).cloned());
    tel.record_invocation(&["demo".into(), "sync".into()], &[]);
    let _ = tel.finish(3);
}

fn metrics(spool: &Path) -> Vec<Metric> {
    spool::files(spool, "metrics")
        .iter()
        .map(|p| ExportMetricsServiceRequest::decode(fs::read(p).unwrap().as_slice()).unwrap())
        .flat_map(|r| r.resource_metrics)
        .flat_map(|rm| rm.scope_metrics)
        .flat_map(|sm| sm.metrics)
        .collect()
}

#[test]
fn opted_in_metrics_are_exported_once_with_delta_temporality() {
    let dir = spool::scratch();
    run(&dir, true);
    assert_eq!(spool::files(&dir, "metrics").len(), 1);
    let metrics = metrics(&dir);
    let find = |name: &str| metrics.iter().find(|m| m.name == name).unwrap().clone();
    let delta = AggregationTemporality::Delta as i32;

    let Some(Data::Histogram(duration)) = find("nospan.command.duration").data else {
        panic!("histogram expected");
    };
    assert_eq!(find("nospan.command.duration").unit, "s");
    assert_eq!(duration.aggregation_temporality, delta);
    let point = &duration.data_points[0];
    assert_eq!(point.count, 1);
    assert_eq!(
        string(&point.attributes, "nospan.cli.command").as_deref(),
        Some("demo sync")
    );
    assert_eq!(
        string(&point.attributes, "error.type").as_deref(),
        Some("exit_3")
    );
    assert!(string(&point.attributes, "process.executable.name").is_some());
    assert_eq!(point.attributes.len(), 3, "no per-process attributes");

    let Some(Data::Sum(invocations)) = find("nospan.command.invocations").data else {
        panic!("sum expected");
    };
    assert_eq!(invocations.aggregation_temporality, delta);
    assert_eq!(invocations.data_points.len(), 1);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn metrics_are_off_without_the_opt_in() {
    let dir = spool::scratch();
    run(&dir, false);
    assert!(!dir.join("metrics").exists());
    assert_eq!(spool::spans(&dir).len(), 1);
    fs::remove_dir_all(dir).unwrap();
}
