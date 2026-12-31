//go:build !nospan_nogrpc

package nospan

import (
	"context"
	"net"
	"sync"
	"testing"

	collectortrace "go.opentelemetry.io/proto/otlp/collector/trace/v1"
	"google.golang.org/grpc"
)

// grpcCollector is an OTLP/gRPC trace receiver on a loopback port.
type grpcCollector struct {
	collectortrace.UnimplementedTraceServiceServer
	mu    sync.Mutex
	spans int
}

func (c *grpcCollector) Export(_ context.Context, req *collectortrace.ExportTraceServiceRequest) (*collectortrace.ExportTraceServiceResponse, error) {
	c.mu.Lock()
	defer c.mu.Unlock()
	for _, rs := range req.ResourceSpans {
		for _, ss := range rs.ScopeSpans {
			c.spans += len(ss.Spans)
		}
	}
	return &collectortrace.ExportTraceServiceResponse{}, nil
}

func startGRPCCollector(t *testing.T) (*grpcCollector, string) {
	t.Helper()
	lis, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	c := &grpcCollector{}
	srv := grpc.NewServer()
	collectortrace.RegisterTraceServiceServer(srv, c)
	go func() { _ = srv.Serve(lis) }()
	t.Cleanup(srv.Stop)
	return c, "http://" + lis.Addr().String()
}

func TestGRPCProtocolExportsOverGRPC(t *testing.T) {
	clearEnv(t)
	c, endpoint := startGRPCCollector(t)
	t.Setenv("OTEL_EXPORTER_OTLP_ENDPOINT", endpoint)
	t.Setenv("OTEL_EXPORTER_OTLP_PROTOCOL", "grpc")
	_, tel := Start(context.Background())
	tel.Finish(0)
	c.mu.Lock()
	defer c.mu.Unlock()
	if c.spans != 1 || tel.ExportErrors() != 0 {
		t.Errorf("gRPC collector got %d spans, %d errors", c.spans, tel.ExportErrors())
	}
}

func TestProtocolPerSignal(t *testing.T) {
	s := resolve(envOf(map[string]string{
		"OTEL_EXPORTER_OTLP_ENDPOINT": "http://a", "NOSPAN_SPOOL": "/s",
		"OTEL_EXPORTER_OTLP_PROTOCOL": "grpc", "OTEL_EXPORTER_OTLP_LOGS_PROTOCOL": "http/protobuf",
	}))
	if !s.traces.grpc || s.logs.grpc || !s.metrics.grpc {
		t.Errorf("traces %+v logs %+v metrics %+v", s.traces, s.logs, s.metrics)
	}
	spoolOnly := resolve(envOf(map[string]string{"NOSPAN_SPOOL": "/s", "OTEL_EXPORTER_OTLP_PROTOCOL": "grpc"}))
	if spoolOnly.traces.grpc {
		t.Error("spool-only must write OTLP/HTTP bodies")
	}
}
