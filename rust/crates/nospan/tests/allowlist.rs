//! Allowlist capture: values of flags the code marked safe, scrubbed.
#![cfg(feature = "clap")]

mod support;

use clap::Parser;
use nospan::{Capture, Config};
use support::{Collector, all_text, string, strings};

#[derive(Parser)]
#[command(name = "demo")]
struct Cli {
    #[arg(long)]
    env: Option<String>,
    #[arg(long)]
    endpoint: Option<String>,
    #[arg(long)]
    token: Option<String>,
    #[arg(long)]
    session: Option<String>,
    #[arg(long, default_value = "eu")]
    region: String,
    #[arg(long)]
    tag: Vec<String>,
}

fn config(capture: Capture) -> Config {
    Config::new("demo", "1")
        .capture(capture)
        .allow_flag("env")
        .allow_flag("--endpoint")
        .allow_flag("token")
        .allow_flag("region")
        .allow_flag("tag")
        .force_allow_flag("session")
}

const ARGS: [&str; 13] = [
    "demo",
    "--env",
    "prod",
    "--endpoint",
    "https://u:pw@example.com",
    "--token",
    "s3cr3t",
    "--session",
    "abc token=xyz",
    "--tag",
    "a",
    "--tag",
    "b",
];

fn run(capture: Capture, extra: &[(&str, &str)]) -> opentelemetry_proto::tonic::trace::v1::Span {
    let collector = Collector::start();
    let tel = nospan::init_with_env(config(capture), collector.env(extra));
    let _: Cli = tel.parse_from(ARGS).ok().unwrap();
    let _ = tel.finish(0);
    collector.spans().pop().unwrap()
}

#[test]
fn allowlisted_values_are_recorded_and_scrubbed() {
    let span = run(Capture::Allowlist, &[]);
    let attr = |flag: &str| string(&span.attributes, &format!("nospan.cli.flag.{flag}"));
    assert_eq!(attr("env").as_deref(), Some("prod"));
    let endpoint = attr("endpoint");
    assert_eq!(
        endpoint.as_deref(),
        Some("https://REDACTED:REDACTED@example.com")
    );
    assert_eq!(attr("session").as_deref(), Some("abc token=REDACTED"));
    let tags = strings(&span.attributes, "nospan.cli.flag.tag");
    assert_eq!(tags, Some(vec!["a".into(), "b".into()]));
    assert_eq!(attr("token"), None, "sensitive names need force");
    assert_eq!(
        attr("region"),
        None,
        "defaults were not set on the command line"
    );
    assert!(!all_text(&span).contains("s3cr3t"));
}

#[test]
fn names_ceiling_records_no_values() {
    let span = run(Capture::Names, &[]);
    assert!(!all_text(&span).contains("nospan.cli.flag."));
    let flags = strings(&span.attributes, "nospan.cli.flags").unwrap();
    assert!(flags.contains(&"--env".to_owned()));
}

#[test]
fn env_can_lower_but_not_raise_the_level() {
    let lowered = run(Capture::Allowlist, &[("NOSPAN_CAPTURE", "names")]);
    assert!(!all_text(&lowered).contains("nospan.cli.flag."));
    let raised = run(Capture::Names, &[("NOSPAN_CAPTURE", "allowlist")]);
    assert!(!all_text(&raised).contains("nospan.cli.flag."));
}
