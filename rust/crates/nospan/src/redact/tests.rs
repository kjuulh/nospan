use super::{ArgRules, entropy::shannon};

fn text(value: &serde_json::Value) -> String {
    match value.as_array() {
        Some(parts) => parts.iter().map(|p| p.as_str().unwrap()).collect(),
        None => value.as_str().unwrap().to_owned(),
    }
}

fn list(value: &serde_json::Value) -> Vec<String> {
    value
        .as_array()
        .map_or_else(Vec::new, |v| v.iter().map(text).collect())
}

/// The shared cases in `spec/redaction-vectors.json`.
#[test]
fn matches_shared_argv_vectors() {
    let raw = include_str!("../../../../../spec/redaction-vectors.json");
    let spec: serde_json::Value = serde_json::from_str(raw).unwrap();
    let cases = spec["argv"]["cases"].as_array().unwrap();
    assert!(!cases.is_empty());
    for case in cases {
        let rules = ArgRules {
            shorts: list(&case["sensitive_shorts"])
                .iter()
                .flat_map(|s| s.chars())
                .collect(),
        };
        let redacted = rules.redact(&list(&case["args"]));
        assert_eq!(redacted, list(&case["expected"]), "case: {}", case["name"]);
    }
}

#[test]
fn a_sensitive_long_name_still_loses_its_value_with_shorts_set() {
    let rules = ArgRules {
        shorts: ['p'].into(),
    };
    assert_eq!(
        rules.redact(&["--password", "x", "-vp=y"]),
        ["--password", "REDACTED", "-vp=REDACTED"]
    );
}

#[test]
fn shannon_entropy() {
    assert_eq!(shannon("aaaa"), 0.0);
    assert!((shannon("abcd") - 2.0).abs() < 1e-9);
}

fn check(rules: &ArgRules, cases: &[(&[&str], &[&str])]) {
    for (args, expected) in cases {
        assert_eq!(rules.redact(args), *expected, "{args:?}");
    }
}

#[test]
fn edge_cases_without_shorts() {
    check(
        &ArgRules::default(),
        &[
            (&[], &[]),
            (&["-", "--", "---"], &["-", "--", "---"]),
            (&["--token="], &["--token=REDACTED"]),
            (&["--Api.Key", "x"], &["--Api.Key", "REDACTED"]),
            (&["--token", "--token", "x"], &["--token", "REDACTED", "x"]),
            (&["--set=db.password=x"], &["--set=db.password=REDACTED"]),
            (&["--pässword", "x"], &["--pässword", "x"]),
            (&["-p", "x", "--p", "y"], &["-p", "x", "--p", "y"]),
        ],
    );
}

#[test]
fn short_groups_stop_at_the_first_other_character() {
    let rules = ArgRules {
        shorts: ['p'].into(),
    };
    check(
        &rules,
        &[
            (&["-v.p", "x"], &["-v.p", "x"]),
            (&["-pv"], &["-pREDACTED"]),
            (&["--p", "x"], &["--p", "x"]),
            (&["-xp"], &["-xp"]),
        ],
    );
}

#[test]
fn entropy_needs_length_and_mixed_classes() {
    let hex = "73921ddecc5be2a80eaef551ad08d753";
    let lowercase_only = "qwhdkzmxncbvlaksjdhfgpwoeiruty";
    check(
        &ArgRules::default(),
        &[
            (&[&hex[..31]], &[&hex[..31]]),
            (&[hex], &["REDACTED"]),
            (&[lowercase_only], &[lowercase_only]),
        ],
    );
}
