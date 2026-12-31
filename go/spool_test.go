package nospan

import (
	"context"
	"os"
	"path/filepath"
	"testing"

	collectortrace "go.opentelemetry.io/proto/otlp/collector/trace/v1"
)

func newTraceRequest() *collectortrace.ExportTraceServiceRequest {
	return &collectortrace.ExportTraceServiceRequest{}
}

func TestSpoolOnlyWritesOneRequestPerFile(t *testing.T) {
	dir := useSpool(t)
	t.Setenv("TRACEPARENT", parent)
	_, tel := Start(context.Background(), WithService("demo", "1.0.0"))
	if !tel.Enabled() {
		t.Fatal("spool alone should enable telemetry")
	}
	tel.Finish(0)
	reqs := spooled(t, dir, "traces", newTraceRequest)
	if len(reqs) != 1 {
		t.Fatalf("got %d trace files", len(reqs))
	}
	span := reqs[0].ResourceSpans[0].ScopeSpans[0].Spans[0]
	if hexID(span.TraceId) != "0af7651916cd43dd8448eb211c80319c" {
		t.Errorf("trace id %s", hexID(span.TraceId))
	}
	for _, d := range []string{dir, filepath.Join(dir, "traces")} {
		if mode := dirMode(t, d); mode != 0o700 {
			t.Errorf("%s mode %v", d, mode)
		}
	}
	if tel.Dropped() != 0 {
		t.Errorf("dropped %d", tel.Dropped())
	}
}

func TestSpoolUndoesGzip(t *testing.T) {
	dir := useSpool(t)
	t.Setenv("OTEL_EXPORTER_OTLP_COMPRESSION", "gzip")
	_, tel := Start(context.Background())
	tel.Finish(0)
	if reqs := spooled(t, dir, "traces", newTraceRequest); len(reqs) != 1 {
		t.Fatalf("got %d trace files", len(reqs))
	}
}

func TestSpoolDisabledCreatesNothing(t *testing.T) {
	dir := useSpool(t)
	t.Setenv("OTEL_SDK_DISABLED", "true")
	_, tel := Start(context.Background())
	tel.Finish(0)
	if _, err := os.Stat(dir); !os.IsNotExist(err) {
		t.Errorf("spool created while disabled: %v", err)
	}
}
