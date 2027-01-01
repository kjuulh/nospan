//go:build !nospan_nogrpc

package nospan

import "testing"

func TestGRPCFinishFastWhenRefused(t *testing.T) {
	clearEnv(t)
	t.Setenv("OTEL_EXPORTER_OTLP_PROTOCOL", "grpc")
	t.Setenv("OTEL_EXPORTER_OTLP_ENDPOINT", "http://"+closedPort(t))
	finishWithin(t)
}

func TestGRPCFinishFastWhenBlackholed(t *testing.T) {
	needBlackhole(t)
	clearEnv(t)
	t.Setenv("OTEL_EXPORTER_OTLP_PROTOCOL", "grpc")
	t.Setenv("OTEL_EXPORTER_OTLP_ENDPOINT", "http://"+blackhole)
	finishWithin(t)
}
