package nospan

import (
	"context"
	"net/http"
	"net/http/httptest"
	"path/filepath"
	"testing"
	"time"
)

func TestSpillOnRetryableStatus(t *testing.T) {
	for _, status := range []int{http.StatusTooManyRequests, http.StatusServiceUnavailable} {
		c := startCollector(t)
		c.status = status
		dir := filepath.Join(t.TempDir(), "spool")
		t.Setenv("NOSPAN_SPOOL", dir)
		_, tel := Start(context.Background())
		begin := time.Now()
		tel.Finish(0)
		if elapsed := time.Since(begin); elapsed > time.Second {
			t.Errorf("%d: finish took %v; spill should not retry", status, elapsed)
		}
		if n := len(c.received("/v1/traces")); n != 1 {
			t.Errorf("%d: collector saw %d requests", status, n)
		}
		if reqs := spooled(t, dir, "traces", newTraceRequest); len(reqs) != 1 {
			t.Errorf("%d: spooled %d", status, len(reqs))
		}
	}
}

func TestSpillOnNetworkError(t *testing.T) {
	clearEnv(t)
	srv := httptest.NewServer(http.NotFoundHandler())
	srv.Close() // nothing listens here any more
	dir := filepath.Join(t.TempDir(), "spool")
	t.Setenv("OTEL_EXPORTER_OTLP_ENDPOINT", srv.URL)
	t.Setenv("NOSPAN_SPOOL", dir)
	_, tel := Start(context.Background())
	tel.Finish(1)
	if reqs := spooled(t, dir, "traces", newTraceRequest); len(reqs) != 1 {
		t.Fatalf("spooled %d", len(reqs))
	}
}

func TestNoSpillOnSuccess(t *testing.T) {
	c := startCollector(t)
	dir := filepath.Join(t.TempDir(), "spool")
	t.Setenv("NOSPAN_SPOOL", dir)
	_, tel := Start(context.Background())
	tel.Finish(0)
	if len(c.spans()) != 1 {
		t.Errorf("collector got %d spans", len(c.spans()))
	}
	if reqs := spooled(t, dir, "traces", newTraceRequest); len(reqs) != 0 {
		t.Errorf("spooled %d on success", len(reqs))
	}
}
