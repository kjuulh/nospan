//! Root tracing spans and events join the invocation trace on any thread.
#![cfg(feature = "tracing")]

mod support;

use std::{collections::HashMap, fs, path::Path};

use nospan::Config;
use support::{hex, spool};
use tracing::Dispatch;
use tracing_subscriber::layer::SubscriberExt;

/// Runs `work` on a tokio worker thread with the tel layer as the default.
fn run(spool: &Path, work: fn()) {
    let vars = HashMap::from([("NOSPAN_SPOOL", spool.to_str().unwrap().to_owned())]);
    let tel = nospan::init_with_env(Config::new("demo", "1"), move |k| vars.get(k).cloned());
    let dispatch = Dispatch::new(tracing_subscriber::registry().with(tel.layer()));
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .build()
        .unwrap();
    runtime.block_on(async move {
        let task = tokio::spawn(async move {
            assert_ne!(std::thread::current().name(), Some("main"));
            tracing::dispatcher::with_default(&dispatch, work);
        });
        task.await.unwrap();
    });
    let _ = tel.finish(0);
}

#[test]
fn worker_thread_roots_are_children_of_the_invocation() {
    let dir = spool::scratch();
    run(&dir, || {
        tracing::info_span!("x").in_scope(|| tracing::info_span!("y").in_scope(|| {}));
        tracing::info!("outside any span");
    });
    let spans = spool::spans(&dir);
    let find = |name: &str| spans.iter().find(|s| s.name == name).unwrap();
    let root = spans.iter().find(|s| s.parent_span_id.is_empty()).unwrap();
    let (x, y) = (find("x"), find("y"));
    assert_eq!(hex(&x.trace_id), hex(&root.trace_id));
    assert_eq!(hex(&x.parent_span_id), hex(&root.span_id));
    assert_eq!(hex(&y.parent_span_id), hex(&x.span_id));
    let logs = spool::logs(&dir);
    assert_eq!(hex(&logs[0].trace_id), hex(&root.trace_id));
    assert_eq!(hex(&logs[0].span_id), hex(&root.span_id));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn explicit_roots_still_start_a_new_trace() {
    let dir = spool::scratch();
    run(&dir, || {
        tracing::info_span!(parent: None, "detached").in_scope(|| {});
    });
    let spans = spool::spans(&dir);
    let roots: Vec<_> = spans
        .iter()
        .filter(|s| s.parent_span_id.is_empty())
        .collect();
    assert_eq!(roots.len(), 2, "{spans:?}");
    assert_ne!(hex(&roots[0].trace_id), hex(&roots[1].trace_id));
    fs::remove_dir_all(dir).unwrap();
}
