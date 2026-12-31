//! The one place that turns a signal's wire into its exporter.

/// Builds `$builder`'s exporter for `$signal` over its wire, or returns
/// `None` from the caller when the signal has no destination. Extra
/// builder calls (`with_temporality(…)`) follow as `.call(args)`.
macro_rules! otlp_exporter {
    ($inputs:expr, $signal:expr, $builder:expr $(, .$call:ident($($arg:expr),*))*) => {
        match $inputs.wire($signal)? {
            $crate::pipeline::otlp::Wire::Http(wire) => {
                wire.configure($builder.with_http()$(.$call($($arg),*))*).build()
            }
            #[cfg(feature = "grpc")]
            $crate::pipeline::otlp::Wire::Grpc(wire) => {
                let _runtime = wire.runtime.enter();
                wire.configure($builder.with_tonic()$(.$call($($arg),*))*).build()
            }
        }
    };
}
pub(crate) use otlp_exporter;
