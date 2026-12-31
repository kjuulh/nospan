//go:build nospan_nogrpc

package nospan

import (
	"context"
	"errors"

	sdklog "go.opentelemetry.io/otel/sdk/log"
	sdkmetric "go.opentelemetry.io/otel/sdk/metric"
	sdktrace "go.opentelemetry.io/otel/sdk/trace"
)

// grpcBuilt: the nospan_nogrpc tag leaves the OTLP/gRPC exporters out, so
// every signal exports OTLP/HTTP protobuf.
const grpcBuilt = false

var errNoGRPC = errors.New("nospan: built without OTLP/gRPC (nospan_nogrpc)")

func (sink) grpcTracerProvider(context.Context) (*sdktrace.TracerProvider, error) {
	return nil, errNoGRPC
}

func (sink) grpcLoggerProvider(context.Context) (*sdklog.LoggerProvider, error) {
	return nil, errNoGRPC
}

func (sink) grpcMetricExporter(context.Context) (sdkmetric.Exporter, error) {
	return nil, errNoGRPC
}
