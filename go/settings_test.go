package nospan

import (
	"encoding/json"
	"os"
	"strings"
	"testing"
	"time"

	"go.opentelemetry.io/contrib/propagators/envcar"
)

func envOf(pairs map[string]string) lookupFunc {
	return func(key string) (string, bool) {
		v, ok := pairs[key]
		return v, ok
	}
}

func TestResolve(t *testing.T) {
	cases := map[string]struct {
		env  map[string]string
		want string
	}{
		"empty is off":          {map[string]string{}, ""},
		"traceparent alone off": {map[string]string{"TRACEPARENT": parent}, ""},
		"generic gets path":     {map[string]string{"OTEL_EXPORTER_OTLP_ENDPOINT": "http://a:4318/"}, "http://a:4318/v1/traces"},
		"signal as is": {map[string]string{
			"OTEL_EXPORTER_OTLP_ENDPOINT": "http://a:4318", "OTEL_EXPORTER_OTLP_TRACES_ENDPOINT": "http://b/custom",
		}, "http://b/custom"},
		"sdk disabled": {map[string]string{"OTEL_EXPORTER_OTLP_ENDPOINT": "http://a", "OTEL_SDK_DISABLED": "TRUE"}, ""},
		"none":         {map[string]string{"OTEL_EXPORTER_OTLP_ENDPOINT": "http://a", "OTEL_TRACES_EXPORTER": "none"}, ""},
		"console":      {map[string]string{"OTEL_EXPORTER_OTLP_ENDPOINT": "http://a", "OTEL_TRACES_EXPORTER": "console"}, ""},
	}
	for name, tc := range cases {
		if got := resolve(envOf(tc.env)).traces.url; got != tc.want {
			t.Errorf("%s: got %q, want %q", name, got, tc.want)
		}
	}
}

func TestFlushTimeout(t *testing.T) {
	s := resolve(envOf(map[string]string{"OTEL_EXPORTER_OTLP_TIMEOUT": "500", "OTEL_EXPORTER_OTLP_TRACES_TIMEOUT": "250"}))
	if s.flushTimeout != 250*time.Millisecond {
		t.Errorf("got %v", s.flushTimeout)
	}
	if s := resolve(envOf(map[string]string{"OTEL_EXPORTER_OTLP_TIMEOUT": "0"})); s.flushTimeout != defaultFlush {
		t.Errorf("zero: got %v", s.flushTimeout)
	}
}

func TestCaptureIsLoweredNeverRaised(t *testing.T) {
	if CaptureNames.loweredBy("off") != CaptureOff || CaptureOff.loweredBy("names") != CaptureOff ||
		CaptureNames.loweredBy("redacted") != CaptureNames || CaptureNames.loweredBy("") != CaptureNames {
		t.Error("capture lowering broken")
	}
}

// TestScrubVectors runs the cases shared with the Rust library.
func TestScrubVectors(t *testing.T) {
	raw, err := os.ReadFile("../spec/redaction-vectors.json")
	if err != nil {
		t.Fatal(err)
	}
	var spec struct {
		Cases []struct {
			Name, Input, Expected string
			InputParts            []string `json:"input_parts"`
		}
	}
	if err := json.Unmarshal(raw, &spec); err != nil {
		t.Fatal(err)
	}
	for _, tc := range spec.Cases {
		input := tc.Input
		if tc.InputParts != nil {
			input = strings.Join(tc.InputParts, "")
		}
		if got := Scrub(input); got != tc.Expected {
			t.Errorf("%s: got %q, want %q", tc.Name, got, tc.Expected)
		}
	}
}

func TestEnvKeyNormalizationMatchesRust(t *testing.T) {
	for key, want := range map[string]string{"traceparent": "TRACEPARENT", "x-b3-traceid": "X_B3_TRACEID", "": "_", "1abc": "_1ABC"} {
		if got := envcar.NormalizeKey(key); got != want {
			t.Errorf("%q: got %q, want %q", key, got, want)
		}
	}
}
