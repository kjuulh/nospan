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
	"google.golang.org/grpc"
	"google.golang.org/grpc/backoff"
)

// grpcBuilt: this build has the OTLP/gRPC exporters. Build with the
// nospan_nogrpc tag to leave them out.
const grpcBuilt = true

var (
	traceGRPC  = newGRPCOptions(otlptracegrpc.WithTimeout, otlptracegrpc.WithRetry, connectWith(otlptracegrpc.WithDialOption))
	logGRPC    = newGRPCOptions(otlploggrpc.WithTimeout, otlploggrpc.WithRetry, connectWith(otlploggrpc.WithDialOption))
	metricGRPC = newGRPCOptions(otlpmetricgrpc.WithTimeout, otlpmetricgrpc.WithRetry, connectWith(otlpmetricgrpc.WithDialOption))
)

// grpcConnectTimeout: gRPC bounds one connection attempt as a whole, so
// it gets the dial and the TLS budget of the HTTP transport together.
const grpcConnectTimeout = 2 * connectTimeout

// connectWith bounds each gRPC connection attempt (TCP connect, TLS and
// HTTP/2 handshake) by grpcConnectTimeout. gRPC gives an attempt
// max(MinConnectTimeout, backoff delay) and the first delay is BaseDelay,
// so both are set. Connect params rather than a custom dialer, because a
// custom dialer turns off gRPC's HTTPS_PROXY support. An RPC on a failed
// channel fails at once (no wait-for-ready), and retries are off.
func connectWith[O any](dial func(...grpc.DialOption) O) func() O {
	params := grpc.ConnectParams{MinConnectTimeout: grpcConnectTimeout, Backoff: backoff.DefaultConfig}
	params.Backoff.BaseDelay = grpcConnectTimeout
	return func() O { return dial(grpc.WithConnectParams(params)) }
}

func (k sink) grpcTracerProvider(ctx context.Context) (*sdktrace.TracerProvider, error) {
	return build(ctx, k, signalTraces, traceGRPC, otlptracegrpc.New, k.batchSpans)
}

func (k sink) grpcLoggerProvider(ctx context.Context) (*sdklog.LoggerProvider, error) {
	return build(ctx, k, signalLogs, logGRPC, otlploggrpc.New, batchLogs[*otlploggrpc.Exporter](k))
}

func (k sink) grpcMetricExporter(ctx context.Context) (sdkmetric.Exporter, error) {
	return build(ctx, k, signalMetrics, metricGRPC, otlpmetricgrpc.New, asMetricExporter[*otlpmetricgrpc.Exporter])
}
