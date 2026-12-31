//! `NOSPAN_SPOOL`: spool-only export and spill on failure.

mod support;

use std::{collections::HashMap, fs, path::Path};

use nospan::Config;
use support::{spool, status};

fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> + use<> {
    let vars: HashMap<String, String> = pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    move |key| vars.get(key).cloned()
}

fn run(spool: &Path, endpoint: Option<&str>) {
    let dir = spool.to_str().unwrap();
    let mut pairs = vec![
        ("NOSPAN_SPOOL", dir),
        ("OTEL_EXPORTER_OTLP_TIMEOUT", "1000"),
    ];
    if let Some(url) = endpoint {
        pairs.push(("OTEL_EXPORTER_OTLP_ENDPOINT", url));
    }
    let tel = nospan::init_with_env(Config::new("demo", "1"), env(&pairs));
    assert!(tel.is_enabled());
    tel.record_invocation(&["demo".into(), "sync".into()], &[]);
    let _ = tel.finish(0);
}

#[test]
fn spool_alone_writes_the_trace_request() {
    let dir = spool::scratch();
    run(&dir, None);
    let spans = spool::spans(&dir);
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].name, "demo sync");
    assert!(fs::read_dir(dir.join("traces")).unwrap().all(|e| {
        let name = e.unwrap().file_name();
        !name.to_string_lossy().ends_with(".tmp")
    }));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn server_errors_and_throttling_spill_to_the_spool() {
    for code in [503, 500, 429] {
        let dir = spool::scratch();
        run(&dir, Some(&status::serve(code)));
        assert_eq!(spool::spans(&dir).len(), 1, "status {code}");
        assert_eq!(
            spool::files(&dir, "traces").len(),
            1,
            "no duplicates, {code}"
        );
        fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn network_errors_spill_to_the_spool() {
    let dir = spool::scratch();
    run(&dir, Some(&status::refused()));
    assert_eq!(spool::spans(&dir).len(), 1);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn delivered_and_rejected_batches_are_not_spooled() {
    for code in [200, 400] {
        let dir = spool::scratch();
        run(&dir, Some(&status::serve(code)));
        assert!(!dir.exists(), "status {code} created the spool");
    }
}
