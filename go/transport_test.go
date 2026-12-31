package nospan

import (
	"bytes"
	"compress/gzip"
	"errors"
	"io"
	"net/http"
	"os"
	"path/filepath"
	"testing"
)

type roundTripFunc func(*http.Request) (*http.Response, error)

func (f roundTripFunc) RoundTrip(r *http.Request) (*http.Response, error) { return f(r) }

// fullSpool is a spool that already holds 64 MiB, in failed/ (sparse file).
func fullSpool(t *testing.T) *spool {
	t.Helper()
	sp := &spool{dir: t.TempDir()}
	failed := filepath.Join(sp.dir, "failed", "traces")
	if err := os.MkdirAll(failed, 0o700); err != nil {
		t.Fatal(err)
	}
	f, err := os.Create(filepath.Join(failed, "old.pb"))
	if err != nil {
		t.Fatal(err)
	}
	_ = f.Truncate(spoolMaxBytes)
	_ = f.Close()
	return sp
}

func post(t *testing.T, rt http.RoundTripper, body []byte, encoding string) *http.Response {
	t.Helper()
	req, _ := http.NewRequest(http.MethodPost, "http://spool.invalid/v1/traces", bytes.NewReader(body))
	if encoding != "" {
		req.Header.Set("Content-Encoding", encoding)
	}
	resp, err := rt.RoundTrip(req)
	if err != nil {
		return &http.Response{StatusCode: -1, Body: io.NopCloser(bytes.NewReader([]byte(err.Error())))}
	}
	return resp
}

func TestFullSpoolOnlyAnswers507(t *testing.T) {
	sp := fullSpool(t)
	resp := post(t, &spoolTransport{spool: sp, signal: signalTraces}, []byte("x"), "")
	if resp.StatusCode != http.StatusInsufficientStorage || sp.dropped.Load() != 1 {
		t.Errorf("status %d dropped %d", resp.StatusCode, sp.dropped.Load())
	}
}

func TestFullSpillReturnsTheOriginalFailure(t *testing.T) {
	sp := fullSpool(t)
	down := roundTripFunc(func(*http.Request) (*http.Response, error) { return nil, errors.New("refused") })
	if resp := post(t, &spoolTransport{spool: sp, signal: signalTraces, next: down}, []byte("x"), ""); resp.StatusCode != -1 {
		t.Errorf("network error became %d", resp.StatusCode)
	}
	busy := roundTripFunc(func(r *http.Request) (*http.Response, error) {
		return reply(r, http.StatusServiceUnavailable), nil
	})
	if resp := post(t, &spoolTransport{spool: sp, signal: signalTraces, next: busy}, []byte("x"), ""); resp.StatusCode != 503 {
		t.Errorf("503 became %d", resp.StatusCode)
	}
	if sp.dropped.Load() != 2 {
		t.Errorf("dropped %d", sp.dropped.Load())
	}
}

func TestSpillKeepsRejectedBatchesOut(t *testing.T) {
	sp := &spool{dir: t.TempDir()}
	bad := roundTripFunc(func(r *http.Request) (*http.Response, error) { return reply(r, http.StatusBadRequest), nil })
	if resp := post(t, &spoolTransport{spool: sp, signal: signalTraces, next: bad}, []byte("x"), ""); resp.StatusCode != 400 {
		t.Errorf("400 became %d", resp.StatusCode)
	}
	if files, _ := usage(sp.dir); files != 0 {
		t.Errorf("spooled %d files for a 4xx", files)
	}
}

func TestSpoolGetsPlainBodyFromGzip(t *testing.T) {
	sp := &spool{dir: t.TempDir()}
	var zipped bytes.Buffer
	w := gzip.NewWriter(&zipped)
	_, _ = w.Write([]byte("plain"))
	_ = w.Close()
	if resp := post(t, &spoolTransport{spool: sp, signal: signalTraces}, zipped.Bytes(), "gzip"); resp.StatusCode != 200 {
		t.Fatalf("status %d", resp.StatusCode)
	}
	entries, _ := os.ReadDir(filepath.Join(sp.dir, "traces"))
	body, _ := os.ReadFile(filepath.Join(sp.dir, "traces", entries[0].Name()))
	if string(body) != "plain" {
		t.Errorf("body %q", body)
	}
}
