//! CI detection (`spec/cicd.md`) on the root span.

mod support;

use nospan::Config;
use support::{Collector, string};

#[test]
fn root_span_carries_ci_attributes() {
    let collector = Collector::start();
    let env = collector.env(&[
        ("CI", "woodpecker"),
        ("CI_STEP_NAME", "rust"),
        ("CI_REPO_URL", "https://u:pw@forge.example.com/o/r"),
    ]);
    let tel = nospan::init_with_env(Config::new("demo", "1"), env);
    let _ = tel.finish(0);

    let span = collector.spans().pop().unwrap();
    let attr = |key| string(&span.attributes, key);
    assert_eq!(attr("nospan.ci.provider").as_deref(), Some("woodpecker"));
    assert_eq!(attr("cicd.pipeline.task.name").as_deref(), Some("rust"));
    let url = "https://REDACTED:REDACTED@forge.example.com/o/r";
    assert_eq!(attr("vcs.repository.url.full").as_deref(), Some(url));
}

#[test]
fn no_ci_no_attributes() {
    let collector = Collector::start();
    let tel = nospan::init_with_env(Config::new("demo", "1"), collector.env(&[]));
    let _ = tel.finish(0);
    let span = collector.spans().pop().unwrap();
    assert_eq!(string(&span.attributes, "nospan.ci.provider"), None);
}
