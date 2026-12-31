package nospan

import (
	"bytes"
	"context"
	"errors"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
)

func TestExportErrorsAreCountedNotPrinted(t *testing.T) {
	clearEnv(t)
	srv := httptest.NewServer(http.NotFoundHandler())
	srv.Close()
	t.Setenv("OTEL_EXPORTER_OTLP_ENDPOINT", srv.URL)
	t.Setenv("OTEL_EXPORTER_OTLP_TIMEOUT", "200")
	_, tel := Start(context.Background())
	tel.Finish(0)
	if tel.ExportErrors() == 0 {
		t.Error("unreachable endpoint should count an export error")
	}
	if h := installErrorHandler(envOf(nil)); h.debug != nil {
		t.Error("errors must not print without OTEL_LOG_LEVEL=debug")
	}
}

func TestDebugLevelPrintsScrubbedErrors(t *testing.T) {
	h := installErrorHandler(envOf(map[string]string{"OTEL_LOG_LEVEL": "DEBUG"}))
	if h.debug == nil {
		t.Fatal("OTEL_LOG_LEVEL=debug should print errors")
	}
	var buf bytes.Buffer
	h.debug = &buf
	h.Handle(errors.New("post https://u:pw@collector failed"))
	if got := buf.String(); !strings.Contains(got, "REDACTED:REDACTED@collector") || h.count.Load() != 1 {
		t.Errorf("got %q, count %d", got, h.count.Load())
	}
}

func TestOffTelemetryCountsNothing(t *testing.T) {
	clearEnv(t)
	_, tel := Start(context.Background())
	if tel.ExportErrors() != 0 || tel.Dropped() != 0 {
		t.Error("off telemetry has no errors")
	}
}
