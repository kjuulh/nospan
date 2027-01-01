//! A span processor that scrubs every ended span before the batch processor
//! (and so the exporter, spool and spill) sees it.

use std::{borrow::Cow, mem::take, time::Duration};

use opentelemetry::{Context, trace::Status};
use opentelemetry_sdk::{
    Resource,
    error::OTelSdkResult,
    trace::{Span, SpanData, SpanProcessor},
};

use super::attributes::scrubbed;
use crate::scrub;

/// The scope of spans nospan itself starts. Their attributes already follow
/// the capture rules, which may deliberately keep a sensitive-looking name
/// (`Config::force_allow_flag`), so only their values are scrubbed again.
const OWN_SCOPE: &str = "nospan";

#[derive(Debug)]
pub(super) struct Scrubbing<P>(pub P);

impl<P: SpanProcessor> SpanProcessor for Scrubbing<P> {
    fn on_start(&self, span: &mut Span, cx: &Context) {
        self.0.on_start(span, cx);
    }

    fn on_end(&self, span: SpanData) {
        self.0.on_end(scrub_span(span));
    }

    fn force_flush(&self) -> OTelSdkResult {
        self.0.force_flush()
    }

    fn shutdown_with_timeout(&self, timeout: Duration) -> OTelSdkResult {
        self.0.shutdown_with_timeout(timeout)
    }

    fn shutdown(&self) -> OTelSdkResult {
        self.0.shutdown()
    }

    fn set_resource(&mut self, resource: &Resource) {
        self.0.set_resource(resource);
    }
}

/// Name, attributes, event names and attributes (tracing events inside a
/// span), link attributes and the status description.
pub(super) fn scrub_span(mut span: SpanData) -> SpanData {
    let keys = span.instrumentation_scope.name() != OWN_SCOPE;
    span.name = scrub_text(take(&mut span.name));
    span.attributes = scrubbed(take(&mut span.attributes), keys);
    for event in &mut span.events.events {
        event.name = scrub_text(take(&mut event.name));
        event.attributes = scrubbed(take(&mut event.attributes), keys);
    }
    for link in &mut span.links.links {
        link.attributes = scrubbed(take(&mut link.attributes), keys);
    }
    if let Status::Error { description } = &mut span.status {
        *description = scrub_text(take(description));
    }
    span
}

fn scrub_text(text: Cow<'static, str>) -> Cow<'static, str> {
    Cow::Owned(scrub(&text))
}
