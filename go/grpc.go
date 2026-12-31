//go:build !nospan_nogrpc

package nospan

import (
	"context"

	"go.opentelemetry.io/otel/exporters/otlp/otlplog/otlploggrpc"
	"go.opentelemetry.io/otel/exporters/otlp/otlpmetric/otlpmetricgrpc"
	"go.opentelemetry.io/otel/exporters/otlp/otlptrace/otlptracegrpc"
	sdklog "go.opentelemetry.io/otel/sdk/log"
	sdkmetric "go.opentelemetry.io/otel/sdk/metric"
	sdktrace "go.opentelemetry.io/otel/sdk/trace"
)

// grpcBuilt: this build has the OTLP/gRPC exporters. Build with the
// nospan_nogrpc tag to leave them out.
const grpcBuilt = true

var (
	traceGRPC  = newGRPCOptions(otlptracegrpc.WithTimeout, otlptracegrpc.WithRetry)
	logGRPC    = newGRPCOptions(otlploggrpc.WithTimeout, otlploggrpc.WithRetry)
	metricGRPC = newGRPCOptions(otlpmetricgrpc.WithTimeout, otlpmetricgrpc.WithRetry)
)

func (k sink) grpcTracerProvider(ctx context.Context) (*sdktrace.TracerProvider, error) {
	return build(ctx, k, signalTraces, traceGRPC, otlptracegrpc.New, k.batchSpans)
}

func (k sink) grpcLoggerProvider(ctx context.Context) (*sdklog.LoggerProvider, error) {
	return build(ctx, k, signalLogs, logGRPC, otlploggrpc.New, batchLogs[*otlploggrpc.Exporter](k))
}

func (k sink) grpcMetricExporter(ctx context.Context) (sdkmetric.Exporter, error) {
	return build(ctx, k, signalMetrics, metricGRPC, otlpmetricgrpc.New, asMetricExporter[*otlpmetricgrpc.Exporter])
}
