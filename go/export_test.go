package nospan

import (
	"context"
	"errors"
	"flag"
	"slices"
	"strings"
	"testing"

	tracepb "go.opentelemetry.io/proto/otlp/trace/v1"
)

func TestInvocationSpanJoinsTheParentTrace(t *testing.T) {
	c := startCollector(t)
	t.Setenv("TRACEPARENT", parent)
	_, tel := Start(context.Background(), WithService("demo", "1.2.3"))
	if !tel.Enabled() {
		t.Fatal("expected telemetry to be enabled")
	}
	tel.RecordInvocation([]string{"demo", "deploy"}, []string{"--dry-run"})
	tel.Fail(errors.New("upload failed: token=abc123"))
	if got := tel.Finish(3); got != 3 {
		t.Fatalf("Finish returned %d", got)
	}

	spans := c.spans()
	if len(spans) != 1 {
		t.Fatalf("got %d spans", len(spans))
	}
	s := spans[0]
	checks := map[string][2]string{
		"trace id":   {hexID(s.TraceId), "0af7651916cd43dd8448eb211c80319c"},
		"parent id":  {hexID(s.ParentSpanId), "b7ad6b7169203331"},
		"name":       {s.Name, "demo deploy"},
		"error.type": {attr(s.Attributes, "error.type").GetStringValue(), "exit_3"},
		"command":    {attr(s.Attributes, "nospan.cli.command").GetStringValue(), "demo deploy"},
		"status":     {s.Status.GetMessage(), "upload failed: token=REDACTED"},
		"service":    {c.resourceAttr("service.name"), "demo"},
		"version":    {c.resourceAttr("service.version"), "1.2.3"},
	}
	for name, pair := range checks {
		if pair[0] != pair[1] {
			t.Errorf("%s: got %q, want %q", name, pair[0], pair[1])
		}
	}
	if code := attr(s.Attributes, "process.exit.code").GetIntValue(); code != 3 {
		t.Errorf("exit code %d", code)
	}
	if s.Status.GetCode() != tracepb.Status_STATUS_CODE_ERROR {
		t.Errorf("status %v", s.Status.GetCode())
	}
	if flags := strs(attr(s.Attributes, "nospan.cli.flags")); !slices.Equal(flags, []string{"--dry-run"}) {
		t.Errorf("flags %v", flags)
	}
}

func TestSuccessLeavesStatusUnset(t *testing.T) {
	c := startCollector(t)
	_, tel := Start(context.Background())
	tel.Finish(0)
	s := c.spans()[0]
	if len(s.ParentSpanId) != 0 || attr(s.Attributes, "error.type") != nil {
		t.Errorf("unexpected parent or error.type: %v", s)
	}
	if s.Status.GetCode() != tracepb.Status_STATUS_CODE_UNSET {
		t.Errorf("status %v", s.Status.GetCode())
	}
}

func TestStdlibFlagsRecordNamesOnly(t *testing.T) {
	c := startCollector(t)
	_, tel := Start(context.Background())
	fs := flag.NewFlagSet("/usr/bin/demo", flag.ContinueOnError)
	fs.String("token", "", "")
	fs.Bool("v", false, "")
	_ = fs.Parse([]string{"-token", "s3cr3t-value", "-v", "prod-db"})
	tel.Flags(fs)
	tel.Finish(0)
	s := c.spans()[0]
	if flags := strs(attr(s.Attributes, "nospan.cli.flags")); !slices.Equal(flags, []string{"-token", "-v"}) {
		t.Errorf("flags %v", flags)
	}
	text := s.String()
	for _, value := range []string{"s3cr3t-value", "prod-db"} {
		if strings.Contains(text, value) {
			t.Errorf("%s leaked", value)
		}
	}
}

func TestCaptureOffFromEnv(t *testing.T) {
	c := startCollector(t)
	t.Setenv("NOSPAN_CAPTURE", "off")
	_, tel := Start(context.Background())
	tel.RecordInvocation([]string{"demo", "deploy"}, nil)
	tel.Finish(1)
	s := c.spans()[0]
	if s.Name == "demo deploy" || attr(s.Attributes, "nospan.cli.command") != nil {
		t.Errorf("command path recorded with capture off: %v", s)
	}
}
