//! Shared cases in `spec/`, which the Go library runs too.

#[test]
fn scrubber_matches_shared_vectors() {
    let raw = include_str!("../../../../spec/redaction-vectors.json");
    let spec: serde_json::Value = serde_json::from_str(raw).unwrap();
    for case in spec["cases"].as_array().unwrap() {
        let input = match case["input_parts"].as_array() {
            Some(parts) => parts.iter().map(|p| p.as_str().unwrap()).collect(),
            None => case["input"].as_str().unwrap().to_owned(),
        };
        let expected = case["expected"].as_str().unwrap();
        assert_eq!(nospan::scrub(&input), expected, "case: {}", case["name"]);
    }
}

#[test]
fn normalizes_env_keys_per_spec() {
    let cases = [
        ("traceparent", "TRACEPARENT"),
        ("x-b3-traceid", "X_B3_TRACEID"),
        ("", "_"),
        ("1abc", "_1ABC"),
        ("ünï", "_N_"),
    ];
    for (key, expected) in cases {
        assert_eq!(nospan::normalize_key(key), expected, "{key}");
    }
}

#[test]
fn sensitive_names_match_shared_vectors() {
    let raw = include_str!("../../../../spec/redaction-vectors.json");
    let spec: serde_json::Value = serde_json::from_str(raw).unwrap();
    let names = &spec["sensitive_names"];
    for (key, expected) in [("sensitive", true), ("not_sensitive", false)] {
        for name in names[key].as_array().unwrap() {
            let name = name.as_str().unwrap();
            assert_eq!(nospan::is_sensitive_name(name), expected, "{name}");
        }
    }
}
