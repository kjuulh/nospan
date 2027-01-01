//! The shared `echoed_args` and `home_dir` cases in `spec/redaction-vectors.json`.

use serde_json::Value;

use super::{
    echo::redact_echoed,
    home::{local_path_in, replace_home},
    status::status_message,
};

fn spec(section: &str) -> Vec<Value> {
    let raw = include_str!("../../../../../spec/redaction-vectors.json");
    let spec: Value = serde_json::from_str(raw).unwrap();
    let cases = spec[section]["cases"].as_array().unwrap().clone();
    assert!(!cases.is_empty(), "{section}");
    cases
}

fn text(value: &Value) -> String {
    match value.as_array() {
        Some(parts) => parts.iter().map(|p| p.as_str().unwrap()).collect(),
        None => value.as_str().unwrap().to_owned(),
    }
}

fn list(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map_or_else(Vec::new, |v| v.iter().map(text).collect())
}

#[test]
fn matches_shared_echoed_args_vectors() {
    for case in spec("echoed_args") {
        let got = redact_echoed(
            &list(&case["args"]),
            &list(&case["path"]),
            &list(&case["allowed"]),
            &text(&case["message"]),
        );
        assert_eq!(got, text(&case["expected"]), "case: {}", case["name"]);
    }
}

#[test]
fn matches_shared_home_dir_vectors() {
    for case in spec("home_dir") {
        let got = replace_home(&text(&case["message"]), &text(&case["home"]));
        assert_eq!(got, text(&case["expected"]), "case: {}", case["name"]);
    }
}

#[test]
fn status_message_runs_every_step_in_order() {
    let args = ["tool", "/home/alice/key.pem", "--password=hunter2"].map(String::from);
    let message = "read /home/alice/key.pem in /home/alice and /home/bob: password=hunter2";
    let got = status_message(&args, &[], &[], Some("/home/alice"), message);
    assert_eq!(got, "read REDACTED in ~ and /home/USER: password=REDACTED");
    let got = status_message(&args, &[], &[], None, "in /home/alice");
    assert_eq!(got, "in /home/USER");
}

#[test]
fn local_paths_keep_no_user_name() {
    let got = local_path_in("/home/alice/.cargo/bin/rz", "/home/alice");
    assert_eq!(got, "~/.cargo/bin/rz");
    let got = local_path_in("/home/bob/bin/rz", "/home/alice");
    assert_eq!(got, "/home/USER/bin/rz");
    assert_eq!(local_path_in("/usr/bin/rz", ""), "/usr/bin/rz");
}
