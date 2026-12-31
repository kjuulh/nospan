//! The resource every signal carries.

use opentelemetry::KeyValue;
use opentelemetry_sdk::Resource;

use crate::{Config, settings::Lookup};

/// `service.name` from the config unless the environment names the service;
/// `service.version` from the config. The SDK adds `OTEL_RESOURCE_ATTRIBUTES`.
pub(crate) fn build(config: &Config, env: Lookup) -> Resource {
    let named_by_env = env("OTEL_SERVICE_NAME").is_some()
        || env("OTEL_RESOURCE_ATTRIBUTES").is_some_and(|attrs| attrs.contains("service.name="));
    let mut builder = Resource::builder();
    if !named_by_env {
        builder = builder.with_service_name(config.service_name.clone());
    }
    builder
        .with_attribute(KeyValue::new(
            "service.version",
            config.service_version.clone(),
        ))
        .build()
}
