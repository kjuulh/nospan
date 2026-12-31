//! CI detection (`spec/cicd.md`): `cicd.*` and `vcs.*` attributes for the
//! root span, read only when telemetry is on, every value scrubbed.

mod table;
mod template;

use std::sync::LazyLock;

use opentelemetry::KeyValue;

use crate::{
    scrub,
    settings::{Lookup, get},
};

/// One CI system: detected when `key` holds one of `values`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Provider {
    pub name: String,
    pub key: String,
    pub values: Vec<String>,
    /// Attribute name and its templates, tried in order.
    pub attrs: Vec<(String, Vec<String>)>,
}

static PROVIDERS: LazyLock<Vec<Provider>> = LazyLock::new(|| parse(table::TABLE));

/// The attributes of the CI system running this process; empty outside CI.
pub(crate) fn attributes(env: Lookup) -> Vec<KeyValue> {
    let Some(provider) = PROVIDERS.iter().find(|p| p.detected(env)) else {
        return Vec::new();
    };
    let found = provider.attrs.iter().filter_map(|(key, templates)| {
        let value = templates.iter().find_map(|t| template::expand(t, env))?;
        Some(KeyValue::new(key.clone(), scrub(&value)))
    });
    let name = KeyValue::new("nospan.ci.provider", provider.name.clone());
    std::iter::once(name).chain(found).collect()
}

impl Provider {
    fn detected(&self, env: Lookup) -> bool {
        let value = get(env, &self.key).unwrap_or_default().to_lowercase();
        self.values.contains(&value)
    }
}

/// Reads the compact table (see `table.rs`).
pub(crate) fn parse(table: &str) -> Vec<Provider> {
    let mut providers: Vec<Provider> = Vec::new();
    for line in table.lines() {
        let fields: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
        match (fields.as_slice(), providers.last_mut()) {
            ([kind, name, key, values @ ..], _) if kind == "provider" && !values.is_empty() => {
                providers.push(Provider {
                    name: name.clone(),
                    key: key.clone(),
                    values: values.to_vec(),
                    attrs: Vec::new(),
                });
            }
            ([key, templates @ ..], Some(last)) if !templates.is_empty() => {
                last.attrs.push((key.clone(), templates.to_vec()));
            }
            _ => {}
        }
    }
    providers
}

#[cfg(test)]
mod tests;
