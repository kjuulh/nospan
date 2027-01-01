mod support;

use clap::{Parser, Subcommand};
use nospan::Config;
use support::{Collector, all_text, int, strings};

#[derive(Parser)]
#[command(name = "demo")]
struct Cli {
    #[arg(long, global = true)]
    verbose: bool,
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    Deploy {
        #[arg(long)]
        dry_run: bool,
        #[arg(long, default_value = "eu")]
        region: String,
        #[arg(long)]
        token: Option<String>,
        target: String,
    },
}

#[test]
fn records_path_and_set_flag_names_but_no_values() {
    let collector = Collector::start();
    let tel = nospan::init_with_env(Config::new("demo", "1"), collector.env(&[]));
    let args = [
        "demo",
        "deploy",
        "--dry-run",
        "--token",
        "s3cr3t-value",
        "prod-db",
    ];
    let cli: Cli = tel.parse_from(args).ok().unwrap();
    let Cmd::Deploy { target, .. } = cli.command;
    assert_eq!(target, "prod-db");
    let _ = tel.finish(0);

    let span = collector.spans().pop().unwrap();
    assert_eq!(span.name, "demo deploy");
    let flags = strings(&span.attributes, "nospan.cli.flags").unwrap();
    assert_eq!(flags, vec!["--dry-run".to_owned(), "--token".to_owned()]);
    let text = all_text(&span);
    for value in ["s3cr3t-value", "prod-db", "eu"] {
        assert!(!text.contains(value), "{value} leaked: {text}");
    }
}

#[test]
fn usage_error_ends_the_span_with_exit_code_2() {
    let collector = Collector::start();
    let tel = nospan::init_with_env(Config::new("demo", "1"), collector.env(&[]));
    let parsed = tel.parse_from::<Cli, _, _>(["demo", "deploy", "--nope"]);
    assert!(parsed.is_err());
    drop(tel);

    let spans = collector.spans();
    assert_eq!(spans.len(), 1);
    assert_eq!(int(&spans[0].attributes, "process.exit.code"), Some(2));
}

#[test]
fn record_matches_serves_tools_that_match_themselves() {
    use clap::CommandFactory;
    let collector = Collector::start();
    let tel = nospan::init_with_env(Config::new("demo", "1"), collector.env(&[]));
    let mut cmd = Cli::command().about("the tool's own command");
    let argv = ["demo", "--verbose", "deploy", "--dry-run", "prod-db"];
    let matches = cmd.try_get_matches_from_mut(argv).unwrap();
    tel.record_matches(&cmd, &matches);
    let _ = tel.finish(0);

    let span = collector.spans().pop().unwrap();
    assert_eq!(span.name, "demo deploy");
    let flags = strings(&span.attributes, "nospan.cli.flags").unwrap();
    assert_eq!(flags, vec!["--verbose".to_owned(), "--dry-run".to_owned()]);
    assert!(!all_text(&span).contains("prod-db"));
}
