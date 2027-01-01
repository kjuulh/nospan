package nospan

import (
	"context"
	"errors"
	"net"
	"path/filepath"
	"testing"
	"time"
)

// exitBudget is what an unreachable collector may add to Finish in a test:
// connectTimeout plus generous slack for a loaded CI machine.
const exitBudget = 500 * time.Millisecond

// blackhole is a non-routable address whose SYNs go unanswered.
const blackhole = "10.255.255.1:4318"

// closedPort returns a loopback address nothing listens on.
func closedPort(t *testing.T) string {
	t.Helper()
	l, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	addr := l.Addr().String()
	_ = l.Close()
	return addr
}

// needBlackhole skips when the environment has no route to blackhole, so
// a dial fails at once instead of hanging.
func needBlackhole(t *testing.T) {
	t.Helper()
	conn, err := net.DialTimeout("tcp", blackhole, 50*time.Millisecond)
	if err == nil {
		_ = conn.Close()
		t.Skip("blackhole address answered")
	}
	var nerr net.Error
	if !errors.As(err, &nerr) || !nerr.Timeout() {
		t.Skipf("no route to %s: %v", blackhole, err)
	}
}

// finishWithin runs one Start/Finish against the current env and fails if
// Finish takes longer than exitBudget.
func finishWithin(t *testing.T) {
	t.Helper()
	_, tel := Start(context.Background())
	begin := time.Now()
	tel.Finish(0)
	elapsed := time.Since(begin)
	t.Logf("finish took %v", elapsed)
	if elapsed > exitBudget {
		t.Errorf("finish took %v", elapsed)
	}
}

func TestFinishFastWhenRefused(t *testing.T) {
	clearEnv(t)
	t.Setenv("OTEL_EXPORTER_OTLP_ENDPOINT", "http://"+closedPort(t))
	finishWithin(t)
}

func TestFinishFastWhenBlackholed(t *testing.T) {
	needBlackhole(t)
	clearEnv(t)
	t.Setenv("OTEL_EXPORTER_OTLP_ENDPOINT", "http://"+blackhole)
	finishWithin(t)
}

func TestRefusedSpillsQuickly(t *testing.T) {
	clearEnv(t)
	dir := filepath.Join(t.TempDir(), "spool")
	t.Setenv("OTEL_EXPORTER_OTLP_ENDPOINT", "http://"+closedPort(t))
	t.Setenv("NOSPAN_SPOOL", dir)
	finishWithin(t)
	if reqs := spooled(t, dir, "traces", newTraceRequest); len(reqs) != 1 {
		t.Errorf("spooled %d", len(reqs))
	}
}

func TestBlackholedSpillsQuickly(t *testing.T) {
	needBlackhole(t)
	clearEnv(t)
	dir := filepath.Join(t.TempDir(), "spool")
	t.Setenv("OTEL_EXPORTER_OTLP_ENDPOINT", "http://"+blackhole)
	t.Setenv("NOSPAN_SPOOL", dir)
	finishWithin(t)
	if reqs := spooled(t, dir, "traces", newTraceRequest); len(reqs) != 1 {
		t.Errorf("spooled %d", len(reqs))
	}
}
