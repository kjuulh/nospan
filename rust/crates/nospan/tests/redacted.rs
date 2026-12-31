//! Redacted capture: the whole argv as `process.command_args`, only when the
//! code opts in.

mod support;

use nospan::{Capture, Config};
use support::{Collector, strings};

fn command_args(capture: Option<Capture>, extra: &[(&str, &str)]) -> Option<Vec<String>> {
    let collector = Collector::start();
    let config = Config::new("demo", "1");
    let config = match capture {
        Some(capture) => config.capture(capture),
        None => config,
    };
    let tel = nospan::init_with_env(config, collector.env(extra));
    let _ = tel.finish(0);
    let span = collector.spans().pop().unwrap();
    strings(&span.attributes, "process.command_args")
}

#[test]
fn redacted_ceiling_records_the_argv() {
    let args = command_args(Some(Capture::Redacted), &[]).unwrap();
    assert_eq!(args.len(), std::env::args().len());
    assert!(args[0].contains("redacted"), "{}", args[0]);
}

#[test]
fn argv_is_not_recorded_by_default() {
    assert_eq!(command_args(None, &[]), None);
}

#[test]
fn env_can_lower_but_not_raise_to_redacted() {
    let lowered = command_args(Some(Capture::Redacted), &[("NOSPAN_CAPTURE", "allowlist")]);
    assert_eq!(lowered, None);
    let raised = command_args(None, &[("NOSPAN_CAPTURE", "redacted")]);
    assert_eq!(raised, None);
}
