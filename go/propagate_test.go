package nospan

import (
	"context"
	"os/exec"
	"runtime"
	"slices"
	"testing"
	"time"
)

func TestInjectMakesChildrenOfTheInvocationSpan(t *testing.T) {
	c := startCollector(t)
	t.Setenv("TRACEPARENT", parent)
	t.Setenv("TRACESTATE", "vendor=1")
	ctx, tel := Start(context.Background())
	cmd := exec.Command("true")
	cmd.Env = []string{"PATH=/bin", "TRACESTATE=stale=1"}
	Inject(ctx, cmd)
	tel.Finish(0)

	root := c.spans()[0]
	want := "TRACEPARENT=00-0af7651916cd43dd8448eb211c80319c-" + hexID(root.SpanId) + "-01"
	if !slices.Contains(cmd.Env, want) {
		t.Errorf("env %v lacks %s", cmd.Env, want)
	}
	if slices.Contains(cmd.Env, "TRACESTATE=stale=1") || !slices.Contains(cmd.Env, "TRACESTATE=vendor=1") {
		t.Errorf("tracestate not replaced: %v", cmd.Env)
	}
	if !slices.Contains(cmd.Env, "PATH=/bin") {
		t.Errorf("other env dropped: %v", cmd.Env)
	}
}

func TestNoDestinationStartsNothing(t *testing.T) {
	clearEnv(t)
	t.Setenv("TRACEPARENT", parent)
	before := runtime.NumGoroutine()
	ctx, tel := Start(context.Background())
	time.Sleep(10 * time.Millisecond)
	if tel.Enabled() || runtime.NumGoroutine() > before {
		t.Fatalf("enabled=%v goroutines %d -> %d", tel.Enabled(), before, runtime.NumGoroutine())
	}
	cmd := exec.Command("true")
	Inject(ctx, cmd)
	if cmd.Env != nil || ChildEnv(ctx) != nil {
		t.Errorf("env changed while off: %v", cmd.Env)
	}
	tel.Finish(0)
}
