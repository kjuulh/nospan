use std::collections::HashMap;

use opentelemetry::{
    Key,
    logs::{AnyValue, LogRecord, Logger, LoggerProvider},
};
use opentelemetry_sdk::logs::SdkLoggerProvider;

use super::{ScrubbedProvider, value};

fn text(value: &AnyValue) -> String {
    match value {
        AnyValue::String(s) => s.to_string(),
        other => format!("{other:?}"),
    }
}

#[test]
fn sensitive_keys_are_redacted_and_values_scrubbed() {
    let provider = ScrubbedProvider(SdkLoggerProvider::builder().build());
    let mut record = provider.logger("t").create_log_record();
    record.add_attribute("api_token", "plain");
    record.add_attribute("url", "https://u:p@example.com/x");
    record.add_attribute("count", 3);
    record.add_attributes([("password", "x")]);
    record.set_body(AnyValue::from("failed with password=hunter2"));

    let attrs: HashMap<String, String> = record
        .0
        .attributes_iter()
        .map(|(k, v)| (k.to_string(), text(v)))
        .collect();
    assert_eq!(attrs["api_token"], "REDACTED");
    assert_eq!(attrs["password"], "REDACTED");
    assert_eq!(attrs["url"], "https://REDACTED:REDACTED@example.com/x");
    assert_eq!(attrs["count"], "Int(3)");
    assert_eq!(
        text(record.0.body().unwrap()),
        "failed with password=REDACTED"
    );
}

#[test]
fn nested_values_are_scrubbed() {
    let map = HashMap::from([
        (Key::new("secret"), AnyValue::from("s")),
        (Key::new("note"), AnyValue::from("token=abc")),
    ]);
    let list = AnyValue::ListAny(Box::new(vec![AnyValue::Map(Box::new(map))]));
    let AnyValue::ListAny(items) = value::for_key("items", list) else {
        panic!("list expected");
    };
    let AnyValue::Map(map) = &items[0] else {
        panic!("map expected");
    };
    assert_eq!(text(&map[&Key::new("secret")]), "REDACTED");
    assert_eq!(text(&map[&Key::new("note")]), "token=REDACTED");
}
