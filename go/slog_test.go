package nospan

import (
	"bytes"
	"context"
	"errors"
	"log/slog"
	"strings"
	"testing"

	"go.opentelemetry.io/otel/trace"
	collectorlogs "go.opentelemetry.io/proto/otlp/collector/logs/v1"
	logspb "go.opentelemetry.io/proto/otlp/logs/v1"
)

func newLogsRequest() *collectorlogs.ExportLogsServiceRequest {
	return &collectorlogs.ExportLogsServiceRequest{}
}

func TestHandlerIsNextWhenOff(t *testing.T) {
	clearEnv(t)
	_, tel := Start(context.Background())
	next := slog.NewTextHandler(&bytes.Buffer{}, nil)
	if tel.Handler(next) != slog.Handler(next) {
		t.Error("off: Handler must return next itself")
	}
}

func TestHandlerRespectsLogsExporterNone(t *testing.T) {
	startCollector(t)
	t.Setenv("OTEL_LOGS_EXPORTER", "none")
	_, tel := Start(context.Background())
	defer tel.Finish(0)
	next := slog.NewTextHandler(&bytes.Buffer{}, nil)
	if tel.Handler(next) != slog.Handler(next) {
		t.Error("OTEL_LOGS_EXPORTER=none: Handler must return next itself")
	}
}

func TestHandlerScrubsOnlyTheExportedCopy(t *testing.T) {
	dir := useSpool(t)
	ctx, tel := Start(context.Background())
	var app bytes.Buffer
	logger := slog.New(tel.Handler(slog.NewTextHandler(&app, nil))).With("api_key", "k-123")
	logger.InfoContext(ctx, "fetch https://u:pw@example.com",
		"password", "hunter2",
		slog.Group("req", "url", "https://x/?token=abc", "n", 3),
		"err", errors.New("token=zzz"))
	logger.DebugContext(ctx, "hidden") // below next's level: not exported either
	tel.Finish(0)

	for _, raw := range []string{"hunter2", "k-123", "token=abc", "u:pw@"} {
		if !strings.Contains(app.String(), raw) {
			t.Errorf("app output lost %q: %s", raw, app.String())
		}
	}
	records := logRecords(spooled(t, dir, "logs", newLogsRequest))
	if len(records) != 1 {
		t.Fatalf("got %d records", len(records))
	}
	r := records[0]
	text := r.String()
	for _, secret := range []string{"hunter2", "k-123", "abc", "zzz", "u:pw@"} {
		if strings.Contains(text, secret) {
			t.Errorf("%q exported: %s", secret, text)
		}
	}
	if got := r.Body.GetStringValue(); got != "fetch https://REDACTED:REDACTED@example.com" {
		t.Errorf("body %q", got)
	}
	if got := attr(r.Attributes, "password").GetStringValue(); got != "REDACTED" {
		t.Errorf("password %q", got)
	}
	sc := trace.SpanContextFromContext(ctx)
	if hexID(r.TraceId) != sc.TraceID().String() || hexID(r.SpanId) != sc.SpanID().String() {
		t.Errorf("record ids %s/%s, span %s/%s", hexID(r.TraceId), hexID(r.SpanId), sc.TraceID(), sc.SpanID())
	}
}

func logRecords(reqs []*collectorlogs.ExportLogsServiceRequest) []*logspb.LogRecord {
	var out []*logspb.LogRecord
	for _, req := range reqs {
		for _, rl := range req.ResourceLogs {
			for _, sl := range rl.ScopeLogs {
				out = append(out, sl.LogRecords...)
			}
		}
	}
	return out
}

func TestLogsGetSpanIDsWithTracesOff(t *testing.T) {
	dir := useSpool(t)
	t.Setenv("OTEL_TRACES_EXPORTER", "none")
	ctx, tel := Start(context.Background())
	slog.New(tel.Handler(slog.NewTextHandler(&bytes.Buffer{}, nil))).InfoContext(ctx, "hi")
	tel.Finish(0)
	records := logRecords(spooled(t, dir, "logs", newLogsRequest))
	if len(records) != 1 || len(records[0].SpanId) != 8 {
		t.Fatalf("records %v", records)
	}
	if reqs := spooled(t, dir, "traces", newTraceRequest); len(reqs) != 0 {
		t.Errorf("traces exported with OTEL_TRACES_EXPORTER=none")
	}
}
