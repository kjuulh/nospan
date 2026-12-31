package nospan

import (
	"context"

	"go.opentelemetry.io/otel/exporters/otlp/otlplog/otlploghttp"
	"go.opentelemetry.io/otel/exporters/otlp/otlpmetric/otlpmetrichttp"
	"go.opentelemetry.io/otel/exporters/otlp/otlptrace"
	"go.opentelemetry.io/otel/exporters/otlp/otlptrace/otlptracehttp"
	sdklog "go.opentelemetry.io/otel/sdk/log"
	sdkmetric "go.opentelemetry.io/otel/sdk/metric"
	"go.opentelemetry.io/otel/sdk/resource"
	sdktrace "go.opentelemetry.io/otel/sdk/trace"
)

// sink is what every exporter needs: the settings, the shared spool and
// the resource.
type sink struct {
	s     settings
	spool *spool
	res   *resource.Resource
}

// build creates sig's exporter with opts and mk, then wraps it.
func build[O, E, P any](ctx context.Context, k sink, sig signal, opts exporterOptions[O],
	mk func(context.Context, ...O) (E, error), wrap func(E) P,
) (P, error) {
	exporter, err := mk(ctx, opts.build(k.s, k.s.dest(sig), sig, k.spool)...)
	if err != nil {
		var zero P
		return zero, err
	}
	return wrap(exporter), nil
}

func (k sink) tracerProvider(ctx context.Context) (*sdktrace.TracerProvider, error) {
	if !k.s.traces.enabled() {
		return sdktrace.NewTracerProvider(sdktrace.WithResource(k.res)), nil
	}
	if k.s.traces.grpc {
		return k.grpcTracerProvider(ctx)
	}
	return build(ctx, k, signalTraces, traceOptions, otlptracehttp.New, k.batchSpans)
}

func (k sink) loggerProvider(ctx context.Context) (*sdklog.LoggerProvider, error) {
	if !k.s.logs.enabled() {
		return nil, nil
	}
	if k.s.logs.grpc {
		return k.grpcLoggerProvider(ctx)
	}
	return build(ctx, k, signalLogs, logOptions, otlploghttp.New, batchLogs[*otlploghttp.Exporter](k))
}

func (k sink) metricExporter(ctx context.Context) (sdkmetric.Exporter, error) {
	if k.s.metrics.grpc {
		return k.grpcMetricExporter(ctx)
	}
	return build(ctx, k, signalMetrics, metricOptions, otlpmetrichttp.New, asMetricExporter[*otlpmetrichttp.Exporter])
}

func asMetricExporter[E sdkmetric.Exporter](e E) sdkmetric.Exporter { return e }

func (k sink) batchSpans(e *otlptrace.Exporter) *sdktrace.TracerProvider {
	return sdktrace.NewTracerProvider(sdktrace.WithBatcher(e), sdktrace.WithResource(k.res))
}

func batchLogs[E sdklog.Exporter](k sink) func(E) *sdklog.LoggerProvider {
	return func(e E) *sdklog.LoggerProvider {
		processor := sdklog.NewBatchProcessor(e)
		return sdklog.NewLoggerProvider(sdklog.WithProcessor(processor), sdklog.WithResource(k.res))
	}
}
