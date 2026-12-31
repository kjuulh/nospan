use opentelemetry::Value;

use super::Allowlist;

/// The shared cases in `spec/redaction-vectors.json`.
#[test]
fn matches_shared_vectors() {
    let raw = include_str!("../../../../../spec/redaction-vectors.json");
    let spec: serde_json::Value = serde_json::from_str(raw).unwrap();
    for case in spec["allowlist"]["cases"].as_array().unwrap() {
        let flag = case["flag"].as_str().unwrap();
        let mut list = Allowlist::default();
        if case["allowlisted"].as_bool().unwrap() {
            list.allow(flag, case["force"].as_bool().unwrap_or(false));
        }
        let value = case["value"].as_str().unwrap().to_owned();
        let recorded = list.attribute(flag, &[value]).map(|kv| match kv.value {
            Value::String(s) => s.to_string(),
            other => panic!("unexpected {other:?}"),
        });
        assert_eq!(
            recorded.as_deref(),
            case["expected"].as_str(),
            "case: {}",
            case["name"]
        );
    }
}

#[test]
fn several_values_become_an_array_and_dashes_are_ignored() {
    let mut list = Allowlist::default();
    list.allow("--tag", false);
    let kv = list.attribute("tag", &["a".into(), "b".into()]).unwrap();
    assert_eq!(kv.key.as_str(), "nospan.cli.flag.tag");
    assert!(matches!(kv.value, Value::Array(_)));
    assert!(list.attribute("tag", &[]).is_none());
}
