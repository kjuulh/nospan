//! The layer exports INFO and above by default, never the export stack's
//! own targets, and `Config::trace_level` lowers the bar.
#![cfg(feature = "tracing")]

mod support;

use std::{collections::HashMap, fs};

use nospan::Config;
use support::spool;
use tracing::Level;
use tracing_subscriber::layer::SubscriberExt;

/// Span names and log bodies exported for one run at `config`.
fn exported(config: Config) -> (Vec<String>, Vec<String>) {
    let dir = spool::scratch();
    let vars = HashMap::from([("NOSPAN_SPOOL", dir.to_str().unwrap().to_owned())]);
    let tel = nospan::init_with_env(config, move |k| vars.get(k).cloned());
    let subscriber = tracing_subscriber::registry().with(tel.layer());
    tracing::subscriber::with_default(subscriber, || {
        tracing::info_span!("info_span").in_scope(|| {});
        tracing::debug_span!("debug_span").in_scope(|| {});
        tracing::info!("info event");
        tracing::debug!("debug event");
        tracing::info!(target: "hyper_util::client", "pool event");
        tracing::error!(target: "opentelemetry_sdk", "export event");
    });
    let _ = tel.finish(0);
    let spans = spool::spans(&dir).into_iter().map(|s| s.name).collect();
    let logs = spool::logs(&dir)
        .into_iter()
        .map(|l| format!("{:?}", l.body))
        .collect();
    fs::remove_dir_all(dir).unwrap();
    (spans, logs)
}

fn has(items: &[String], text: &str) -> bool {
    items.iter().any(|item| item.contains(text))
}

#[test]
fn info_and_above_by_default_without_the_export_stack() {
    let (spans, logs) = exported(Config::new("demo", "1"));
    assert!(
        has(&spans, "info_span") && !has(&spans, "debug_span"),
        "{spans:?}"
    );
    assert!(has(&logs, "info event"), "{logs:?}");
    for dropped in ["debug event", "pool event", "export event"] {
        assert!(!has(&logs, dropped), "{logs:?}");
    }
}

#[test]
fn trace_level_lowers_the_bar_but_keeps_dropping_the_stack() {
    let (spans, logs) = exported(Config::new("demo", "1").trace_level(Level::DEBUG));
    assert!(has(&spans, "debug_span"), "{spans:?}");
    assert!(has(&logs, "debug event"), "{logs:?}");
    assert!(!has(&logs, "pool event") && !has(&logs, "export event"));
}
