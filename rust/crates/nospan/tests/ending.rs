//! Ending, exec and command spans from code that holds no handle. The live
//! invocation is process-wide, so these tests take turns.

mod support;

use std::{
    ffi::{OsStr, OsString},
    process::Command,
    sync::Mutex,
};

use nospan::{Capture, Config};
use opentelemetry_proto::tonic::trace::v1::Span;
use support::{Collector, hex, int, string};

static TURN: Mutex<()> = Mutex::new(());

fn span<'a>(spans: &'a [Span], name: &str) -> &'a Span {
    spans.iter().find(|s| s.name == name).expect(name)
}

/// The invocation span: the one without a parent.
fn root(spans: &[Span]) -> &Span {
    spans
        .iter()
        .find(|s| s.parent_span_id.is_empty())
        .expect("root")
}

#[test]
fn end_from_another_thread_ends_the_invocation_once() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let collector = Collector::start();
    let tel = nospan::init_with_env(Config::new("demo", "1"), collector.env(&[]));
    std::thread::spawn(|| nospan::end(3)).join().unwrap();
    let _ = tel.finish(0);

    let spans = collector.spans();
    assert_eq!(spans.len(), 1);
    assert_eq!(int(&spans[0].attributes, "process.exit.code"), Some(3));
}

#[cfg(unix)]
#[test]
fn a_failed_exec_returns_its_error_after_ending_the_span() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let collector = Collector::start();
    let tel = nospan::init_with_env(Config::new("demo", "1"), collector.env(&[]));
    let error = nospan::exec(&mut Command::new("/nonexistent/tool"));
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    drop(tel);

    let spans = collector.spans();
    let root = root(&spans);
    assert_eq!(
        string(&root.attributes, "nospan.cli.exec").as_deref(),
        Some("tool")
    );
    assert_eq!(int(&root.attributes, "process.exit.code"), None);
    assert_eq!(string(&root.attributes, "error.type"), None);
}

#[test]
fn command_spans_and_children_join_the_invocation_from_any_thread() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let collector = Collector::start();
    let tel = nospan::init_with_env(Config::new("demo", "1"), collector.env(&[]));
    let traceparent = std::thread::spawn(|| {
        let command = nospan::start_command(
            OsStr::new("git"),
            &[OsString::from("status")],
            Capture::Names,
        );
        command.end(0, None);
        nospan::child_env()
            .into_iter()
            .find(|(k, _)| k == "TRACEPARENT")
            .map(|(_, v)| v)
    })
    .join()
    .unwrap()
    .expect("a worker thread still propagates");
    let _ = tel.finish(0);

    let spans = collector.spans();
    let (root, git) = (root(&spans), span(&spans, "git"));
    assert_eq!(git.trace_id, root.trace_id);
    assert_eq!(git.parent_span_id, root.span_id);
    assert!(traceparent.contains(&hex(&root.span_id)), "{traceparent}");
}

#[cfg(feature = "tracing")]
#[test]
fn command_spans_nest_under_the_current_tracing_span() {
    use tracing_subscriber::layer::SubscriberExt;
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let collector = Collector::start();
    let tel = nospan::init_with_env(Config::new("demo", "1"), collector.env(&[]));
    let subscriber = tracing_subscriber::registry().with(tel.layer());
    tracing::subscriber::with_default(subscriber, || {
        tracing::info_span!("doctor").in_scope(|| {
            nospan::start_command(OsStr::new("e2fsck"), &[], Capture::Names).end(0, None);
        });
    });
    let _ = tel.finish(0);

    let spans = collector.spans();
    let (doctor, fsck) = (span(&spans, "doctor"), span(&spans, "e2fsck"));
    assert_eq!(fsck.parent_span_id, doctor.span_id);
}
