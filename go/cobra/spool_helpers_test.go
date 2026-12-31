package nospancobra

import (
	"os"
	"path/filepath"
	"testing"

	collectortrace "go.opentelemetry.io/proto/otlp/collector/trace/v1"
	tracepb "go.opentelemetry.io/proto/otlp/trace/v1"
	"google.golang.org/protobuf/proto"
)

// spooledSpan decodes the single spooled trace file and returns its span.
func spooledSpan(t *testing.T, dir string) *tracepb.Span {
	t.Helper()
	entries, err := os.ReadDir(dir)
	if err != nil || len(entries) != 1 {
		t.Fatalf("spool: %v %v", entries, err)
	}
	body, _ := os.ReadFile(filepath.Join(dir, entries[0].Name()))
	req := &collectortrace.ExportTraceServiceRequest{}
	if err := proto.Unmarshal(body, req); err != nil {
		t.Fatal(err)
	}
	return req.ResourceSpans[0].ScopeSpans[0].Spans[0]
}

// spanAttributes returns the string attributes of the spooled span.
func spanAttributes(t *testing.T, dir string) map[string]string {
	t.Helper()
	out := map[string]string{}
	for _, kv := range spooledSpan(t, dir).Attributes {
		out[kv.Key] = kv.Value.GetStringValue()
	}
	return out
}

// spanStrings returns one string-array attribute of the spooled span.
func spanStrings(t *testing.T, dir, key string) []string {
	t.Helper()
	var out []string
	for _, kv := range spooledSpan(t, dir).Attributes {
		if kv.Key == key {
			for _, v := range kv.Value.GetArrayValue().GetValues() {
				out = append(out, v.GetStringValue())
			}
		}
	}
	return out
}
