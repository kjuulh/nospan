package nospan

import (
	"context"
	"flag"
	"testing"

	tracepb "go.opentelemetry.io/proto/otlp/trace/v1"
)

// runFlags starts telemetry with opts, parses args into a FlagSet with
// env, token, token-ttl and region, and returns the exported span.
func runFlags(t *testing.T, c *collector, args []string, opts ...Option) *tracepb.Span {
	t.Helper()
	_, tel := Start(context.Background(), opts...)
	fs := flag.NewFlagSet("demo", flag.ContinueOnError)
	for _, name := range []string{"env", "token", "token-ttl", "region"} {
		fs.String(name, "", "")
	}
	if err := fs.Parse(args); err != nil {
		t.Fatal(err)
	}
	tel.Flags(fs)
	tel.Finish(0)
	return c.spans()[0]
}

func TestAllowlistedValuesAreRecordedAndScrubbed(t *testing.T) {
	c := startCollector(t)
	s := runFlags(t, c,
		[]string{"-env", "https://u:p@prod", "-token", "s3cr3t", "-token-ttl", "1h"},
		WithAllowFlags("--env", "token", "region"), ForceAllowFlag("token-ttl"))
	want := map[string]string{
		"nospan.cli.flag.env":       "https://REDACTED:REDACTED@prod",
		"nospan.cli.flag.token-ttl": "1h",
	}
	for key, value := range want {
		if got := attr(s.Attributes, key).GetStringValue(); got != value {
			t.Errorf("%s: got %q, want %q", key, got, value)
		}
	}
	for _, key := range []string{"nospan.cli.flag.token", "nospan.cli.flag.region"} {
		if attr(s.Attributes, key) != nil {
			t.Errorf("%s recorded (sensitive or unset)", key)
		}
	}
}

func TestCaptureEnvLowersAllowlist(t *testing.T) {
	c := startCollector(t)
	t.Setenv("NOSPAN_CAPTURE", "names")
	s := runFlags(t, c, []string{"-env", "prod"}, WithAllowFlags("env"))
	if attr(s.Attributes, "nospan.cli.flag.env") != nil || attr(s.Attributes, "nospan.cli.flags") == nil {
		t.Errorf("NOSPAN_CAPTURE=names should keep names and drop values: %v", s.Attributes)
	}
}

func TestExplicitCeilingBeatsAllowlist(t *testing.T) {
	c := startCollector(t)
	s := runFlags(t, c, []string{"-env", "prod"}, WithCapture(CaptureNames), WithAllowFlags("env"))
	if attr(s.Attributes, "nospan.cli.flag.env") != nil {
		t.Error("WithCapture(CaptureNames) must not record values")
	}
}
