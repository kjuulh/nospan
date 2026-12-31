package nospan

import (
	"encoding/hex"
	"io"
	"net/http"
	"net/http/httptest"
	"sync"
	"testing"

	collectortrace "go.opentelemetry.io/proto/otlp/collector/trace/v1"
	commonpb "go.opentelemetry.io/proto/otlp/common/v1"
	tracepb "go.opentelemetry.io/proto/otlp/trace/v1"
	"google.golang.org/protobuf/proto"
)

const parent = "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01"

// collector is a fake OTLP/HTTP endpoint that keeps every trace export.
type collector struct {
	mu       sync.Mutex
	requests []*collectortrace.ExportTraceServiceRequest
}

// startCollector points OTEL_EXPORTER_OTLP_ENDPOINT at a fake collector and
// clears other settings for the duration of the test.
func startCollector(t *testing.T) *collector {
	t.Helper()
	c := &collector{}
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		body, _ := io.ReadAll(r.Body)
		req := &collectortrace.ExportTraceServiceRequest{}
		if err := proto.Unmarshal(body, req); err != nil {
			t.Errorf("decode: %v", err)
		}
		c.mu.Lock()
		c.requests = append(c.requests, req)
		c.mu.Unlock()
		w.Header().Set("Content-Type", "application/x-protobuf")
	}))
	t.Cleanup(srv.Close)
	clearEnv(t)
	t.Setenv("OTEL_EXPORTER_OTLP_ENDPOINT", srv.URL)
	return c
}

func clearEnv(t *testing.T) {
	for _, key := range []string{
		"OTEL_EXPORTER_OTLP_ENDPOINT", "OTEL_EXPORTER_OTLP_TRACES_ENDPOINT", "OTEL_SDK_DISABLED",
		"OTEL_TRACES_EXPORTER", "TRACEPARENT", "TRACESTATE", "BAGGAGE", "NOSPAN_CAPTURE",
	} {
		t.Setenv(key, "")
	}
}

func (c *collector) spans() []*tracepb.Span {
	c.mu.Lock()
	defer c.mu.Unlock()
	var spans []*tracepb.Span
	for _, req := range c.requests {
		for _, rs := range req.ResourceSpans {
			for _, ss := range rs.ScopeSpans {
				spans = append(spans, ss.Spans...)
			}
		}
	}
	return spans
}

func (c *collector) resourceAttr(key string) string {
	c.mu.Lock()
	defer c.mu.Unlock()
	return attr(c.requests[0].ResourceSpans[0].Resource.Attributes, key).GetStringValue()
}

func attr(attrs []*commonpb.KeyValue, key string) *commonpb.AnyValue {
	for _, kv := range attrs {
		if kv.Key == key {
			return kv.Value
		}
	}
	return nil
}

func strs(v *commonpb.AnyValue) []string {
	var out []string
	for _, item := range v.GetArrayValue().GetValues() {
		out = append(out, item.GetStringValue())
	}
	return out
}

func hexID(b []byte) string { return hex.EncodeToString(b) }
