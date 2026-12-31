//! The tracer provider: OTLP/HTTP protobuf behind a batch processor.

use std::time::Duration;

use opentelemetry::KeyValue;
use opentelemetry_otlp::{Protocol, SpanExporter, WithExportConfig};
use opentelemetry_sdk::{Resource, trace::SdkTracerProvider};

use crate::{Config, settings::Lookup};

/// Builds the provider, or `None` if the exporter cannot be built (for
/// example an invalid URL). Telemetry problems never fail the tool.
pub(crate) fn build(
    config: &Config,
    traces_url: &str,
    timeout: Duration,
    env: Lookup,
) -> Option<SdkTracerProvider> {
    let exporter = SpanExporter::builder()
        .with_http()
        .with_protocol(Protocol::HttpBinary)
        .with_endpoint(traces_url)
        .with_timeout(timeout)
        .build()
        .ok()?;
    let provider = SdkTracerProvider::builder()
        .with_batch_exporter(exporter)
        .with_resource(resource(config, env))
        .build();
    Some(provider)
}

fn resource(config: &Config, env: Lookup) -> Resource {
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
