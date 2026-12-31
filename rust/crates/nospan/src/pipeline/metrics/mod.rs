//! Opt-in SDK metrics (design §3.7): one duration and one count per
//! invocation, exported once at `finish` with delta temporality.

mod instruments;
mod reader;

use std::time::Instant;

use opentelemetry::{
    KeyValue,
    metrics::{Counter, Histogram},
};
use opentelemetry_otlp::MetricExporter;
use opentelemetry_sdk::metrics::{SdkMeterProvider, Temporality};

use super::otlp::{Inputs, otlp_exporter};
use crate::{process, signal::Signal};

pub(crate) struct Metrics {
    pub provider: SdkMeterProvider,
    duration: Histogram<f64>,
    invocations: Counter<u64>,
    started: Instant,
}

impl Metrics {
    /// `None` when metrics have no destination or the exporter cannot be built.
    pub fn build(inputs: &Inputs) -> Option<Self> {
        let builder = MetricExporter::builder();
        let delta = Temporality::Delta;
        let exporter =
            otlp_exporter!(inputs, Signal::Metrics, builder, .with_temporality(delta)).ok()?;
        let provider = SdkMeterProvider::builder()
            .with_resource(inputs.resource.clone())
            .with_reader(reader::FinishReader::new(exporter))
            .build();
        let (duration, invocations) = instruments::create(&provider);
        Some(Self {
            provider,
            duration,
            invocations,
            started: Instant::now(),
        })
    }

    /// Records this invocation. No per-process attributes (pid, instance),
    /// so every invocation of a command lands in the same series.
    pub fn record(&self, command: Option<&str>, error_type: Option<&str>) {
        let mut attributes = vec![KeyValue::new(
            "process.executable.name",
            process::executable_name(),
        )];
        if let Some(command) = command {
            attributes.push(KeyValue::new("nospan.cli.command", command.to_owned()));
        }
        if let Some(error_type) = error_type {
            attributes.push(KeyValue::new("error.type", error_type.to_owned()));
        }
        let elapsed = self.started.elapsed().as_secs_f64();
        self.duration.record(elapsed, &attributes);
        self.invocations.add(1, &attributes);
    }
}
