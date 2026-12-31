package nospan

import (
	"errors"
	"os"
	"os/exec"
	"path/filepath"
	"testing"

	tracepb "go.opentelemetry.io/proto/otlp/trace/v1"
)

// TestParentRustGoChain runs parent -> Rust demo -> Go demo and expects one
// trace. It needs the Rust demo built: cargo build --example demo (in rust/).
func TestParentRustGoChain(t *testing.T) {
	rustDemo, _ := filepath.Abs("../rust/target/debug/examples/demo")
	if _, err := os.Stat(rustDemo); err != nil {
		t.Skip("Rust demo not built; run `cargo build --example demo` in rust/")
	}
	goDemo := filepath.Join(t.TempDir(), "demo-go")
	if out, err := exec.Command("go", "build", "-o", goDemo, "./examples/demo").CombinedOutput(); err != nil {
		t.Fatalf("build: %v\n%s", err, out)
	}
	c := startCollector(t)
	t.Setenv("TRACEPARENT", parent)

	err := exec.Command(rustDemo, "--verbose", "--", goDemo, "-exit", "4").Run()
	var exit *exec.ExitError
	if !errors.As(err, &exit) || exit.ExitCode() != 4 {
		t.Fatalf("expected exit 4, got %v", err)
	}

	spans := map[string]*tracepb.Span{}
	for _, s := range c.spans() {
		spans[s.Name] = s
	}
	rs, gs := spans["demo-rs"], spans["demo-go"]
	if rs == nil || gs == nil || len(spans) != 2 {
		t.Fatalf("spans: %v", spans)
	}
	for _, s := range []*tracepb.Span{rs, gs} {
		if hexID(s.TraceId) != "0af7651916cd43dd8448eb211c80319c" {
			t.Errorf("%s left the trace: %s", s.Name, hexID(s.TraceId))
		}
		if attr(s.Attributes, "process.exit.code").GetIntValue() != 4 {
			t.Errorf("%s exit code", s.Name)
		}
	}
	if hexID(rs.ParentSpanId) != "b7ad6b7169203331" {
		t.Errorf("rust parent %s", hexID(rs.ParentSpanId))
	}
	if hexID(gs.ParentSpanId) != hexID(rs.SpanId) {
		t.Errorf("go parent %s, rust span %s", hexID(gs.ParentSpanId), hexID(rs.SpanId))
	}
}
