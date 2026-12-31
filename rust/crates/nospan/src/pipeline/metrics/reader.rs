//! A manual reader that collects and exports exactly once, when the meter
//! provider shuts down at `finish`.

use std::{sync::Weak, time::Duration};

use opentelemetry_otlp::MetricExporter;
use opentelemetry_sdk::{
    error::OTelSdkResult,
    metrics::{
        InstrumentKind, ManualReader, Pipeline, Temporality, data::ResourceMetrics,
        exporter::PushMetricExporter, reader::MetricReader,
    },
};

use crate::block::block_on;

#[derive(Debug)]
pub(crate) struct FinishReader {
    reader: ManualReader,
    exporter: MetricExporter,
}

impl FinishReader {
    pub fn new(exporter: MetricExporter) -> Self {
        let reader = ManualReader::builder()
            .with_temporality(Temporality::Delta)
            .build();
        Self { reader, exporter }
    }

    fn export(&self) -> OTelSdkResult {
        let mut metrics = ResourceMetrics::default();
        self.reader.collect(&mut metrics)?;
        block_on(self.exporter.export(&metrics))
    }
}

impl MetricReader for FinishReader {
    fn register_pipeline(&self, pipeline: Weak<Pipeline>) {
        self.reader.register_pipeline(pipeline);
    }

    fn collect(&self, metrics: &mut ResourceMetrics) -> OTelSdkResult {
        self.reader.collect(metrics)
    }

    fn force_flush(&self) -> OTelSdkResult {
        self.export()
    }

    fn shutdown_with_timeout(&self, timeout: Duration) -> OTelSdkResult {
        let exported = self.export();
        let _ = self.reader.shutdown_with_timeout(timeout);
        let _ = self.exporter.shutdown_with_timeout(timeout);
        exported
    }

    fn temporality(&self, _kind: InstrumentKind) -> Temporality {
        Temporality::Delta
    }
}
