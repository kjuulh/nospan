use std::collections::HashMap;

use regex::Regex;

use super::{PROVIDERS, Provider, attributes};

/// `spec/cicd.md` read into the shape of the table.
fn spec_providers() -> Vec<Provider> {
    let raw = include_str!("../../../../../spec/cicd.md");
    let cell = Regex::new(r"`([^`]*)`").unwrap();
    let row = Regex::new(r"^\| ([^|]+) \| ([^|]+) \|( ([^|]+) \|)?$").unwrap();
    let cells = |text: Option<&str>| -> Vec<String> {
        let found = cell.captures_iter(text.unwrap_or_default());
        found.map(|c| c[1].to_owned()).collect()
    };
    let (mut providers, mut titles, mut section) = (Vec::new(), HashMap::new(), "");
    for line in raw.lines().map(str::trim) {
        if let Some(title) = line.strip_prefix("## ") {
            section = title;
            continue;
        }
        let Some(m) = row.captures(line) else {
            continue;
        };
        let (first, second) = (m[1].trim(), cells(Some(&m[2])));
        let detect = cells(m.get(4).map(|g| g.as_str()));
        if second.is_empty() {
            continue;
        }
        if section == "Detection" && detect.len() > 1 {
            titles.insert(first.to_owned(), providers.len());
            providers.push(Provider {
                name: second[0].clone(),
                key: detect[0].clone(),
                values: detect[1..].to_vec(),
                attrs: Vec::new(),
            });
        } else if let Some(&i) = titles.get(section) {
            let key = cells(Some(first)).remove(0);
            providers[i].attrs.push((key, second));
        }
    }
    providers
}

#[test]
fn table_matches_the_spec() {
    let spec = spec_providers();
    assert_eq!(spec.len(), 5);
    assert_eq!(*PROVIDERS, spec);
}

fn found(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    let env: HashMap<String, String> = pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    let attrs = attributes(&|key| env.get(key).cloned());
    attrs
        .into_iter()
        .map(|kv| (kv.key.to_string(), kv.value.as_str().into_owned()))
        .collect()
}

#[test]
fn github_actions_mapping() {
    let got = found(&[
        ("GITHUB_ACTIONS", "true"),
        ("GITHUB_WORKFLOW", "CI"),
        ("GITHUB_RUN_ID", "42"),
        ("GITHUB_SERVER_URL", "https://github.com"),
        ("GITHUB_REPOSITORY", "o/r"),
        ("GITHUB_REF_NAME", "7/merge"),
        ("GITHUB_HEAD_REF", "feature"),
        ("GITHUB_TOKEN", "secret"),
    ]);
    let want = [
        ("nospan.ci.provider", "github_actions"),
        ("cicd.pipeline.name", "CI"),
        ("cicd.pipeline.run.id", "42"),
        (
            "cicd.pipeline.run.url.full",
            "https://github.com/o/r/actions/runs/42",
        ),
        ("vcs.provider.name", "github"),
        ("vcs.repository.url.full", "https://github.com/o/r"),
        ("vcs.ref.head.name", "feature"),
    ];
    let want: HashMap<String, String> = want
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    assert_eq!(got, want);
}

#[test]
fn template_fallback_and_scrubbing() {
    let got = found(&[
        ("GITLAB_CI", " TRUE "),
        ("CI_PROJECT_PATH", "g/p"),
        ("CI_COMMIT_REF_NAME", "main"),
        ("CI_PROJECT_URL", "https://u:pw@gitlab.example.com/g/p"),
        (
            "CI_REPOSITORY_URL",
            "https://gitlab-ci-token:x@gitlab.example.com/g/p.git",
        ),
    ]);
    assert_eq!(got["cicd.pipeline.name"], "g/p");
    assert_eq!(got["vcs.ref.head.name"], "main");
    let url = "https://REDACTED:REDACTED@gitlab.example.com/g/p";
    assert_eq!(got["vcs.repository.url.full"], url);
    assert!(!format!("{got:?}").contains("gitlab-ci-token"));
}

#[test]
fn detection_order() {
    for (ci, want) in [
        ("woodpecker", "woodpecker"),
        ("true", "generic"),
        ("1", "generic"),
    ] {
        let got = found(&[("CI", ci)]);
        assert_eq!(
            got.get("nospan.ci.provider").map(String::as_str),
            Some(want)
        );
    }
    assert_eq!(
        found(&[("CI", "true")]).len(),
        1,
        "generic sets only the provider"
    );
    for ci in ["false", ""] {
        assert!(found(&[("CI", ci)]).is_empty(), "CI={ci:?}");
    }
    let both = found(&[
        ("CI", "true"),
        ("BUILDKITE", "true"),
        ("BUILDKITE_JOB_ID", "j"),
    ]);
    assert_eq!(both["nospan.ci.provider"], "buildkite");
    assert_eq!(both["cicd.pipeline.task.run.id"], "j");
}
