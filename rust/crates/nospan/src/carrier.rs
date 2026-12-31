//! Environment variables as context carriers, per the OpenTelemetry
//! env-carrier spec. opentelemetry-rust has no carrier yet (issue #3285);
//! this one goes once it lands upstream.

use std::collections::HashMap;

use opentelemetry::{
    Context,
    propagation::{Extractor, Injector, TextMapCompositePropagator, TextMapPropagator},
};
use opentelemetry_sdk::propagation::{BaggagePropagator, TraceContextPropagator};

use crate::settings::Lookup;

/// Normalizes a propagator key to an environment variable name: uppercase
/// ASCII, every other character becomes `_`, a leading digit gets a `_`
/// prefix, and the empty key becomes `_`.
pub fn normalize_key(key: &str) -> String {
    let mut name: String = key
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect();
    if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit()) {
        name.insert(0, '_');
    }
    name
}

/// W3C trace context and baggage.
pub(crate) fn propagator() -> TextMapCompositePropagator {
    TextMapCompositePropagator::new(vec![
        Box::new(TraceContextPropagator::new()),
        Box::new(BaggagePropagator::new()),
    ])
}

/// Reads the context the parent process passed in.
pub(crate) fn extract(env: Lookup) -> Context {
    let propagator = propagator();
    let snapshot = Snapshot(
        propagator
            .fields()
            .map(normalize_key)
            .filter_map(|name| env(&name).map(|value| (name, value)))
            .collect(),
    );
    propagator.extract(&snapshot)
}

/// Environment variables for a child process carrying `cx`.
pub(crate) fn inject(cx: &Context) -> Vec<(String, String)> {
    let mut pairs = Pairs::default();
    propagator().inject_context(cx, &mut pairs);
    pairs.0
}

struct Snapshot(HashMap<String, String>);

impl Extractor for Snapshot {
    fn get(&self, key: &str) -> Option<&str> {
        self.0.get(&normalize_key(key)).map(String::as_str)
    }

    fn keys(&self) -> Vec<&str> {
        self.0.keys().map(String::as_str).collect()
    }
}

#[derive(Default)]
struct Pairs(Vec<(String, String)>);

impl Injector for Pairs {
    fn set(&mut self, key: &str, value: String) {
        self.0.push((normalize_key(key), value));
    }
}
