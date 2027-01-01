package nospan

import (
	"slices"
	"strings"
	"sync"
	"time"

	"go.opentelemetry.io/otel/attribute"
	"go.opentelemetry.io/otel/trace"
)

// state is the live invocation. It ends exactly once.
type state struct {
	span    trace.Span
	pipes   *pipelines
	capture Capture
	allowed map[string]bool
	timeout time.Duration
	errors  *errorCounter
	args    argRules

	mu        sync.Mutex
	command   string
	failure   string // raw; see failureLocked
	errorType string
	once      sync.Once
	// path is the recorded command path (not at CaptureOff, so its words
	// are redacted from the failure message there too); recorded holds the
	// allowlisted flag values being recorded. A failure message may echo
	// both.
	path     []string
	recorded []string
	// argv is os.Args unless a test sets it.
	argv []string
}

func (s *state) recordInvocation(path, flags []string) {
	if s.capture == CaptureOff || len(path) == 0 {
		return
	}
	command := strings.Join(path, " ")
	s.mu.Lock()
	s.command = command
	s.path = slices.Clone(path)
	s.mu.Unlock()
	s.span.SetName(command)
	s.span.SetAttributes(
		attribute.String("nospan.cli.command", command),
		attribute.StringSlice("nospan.cli.flags", flags),
	)
}

// recordFlagValues keeps only allowlisted flags, and only at
// CaptureAllowlist or above.
func (s *state) recordFlagValues(values map[string]string) {
	if s.capture < CaptureAllowlist {
		return
	}
	s.span.SetAttributes(s.allowedValues(values)...)
}

func (s *state) allowedValues(values map[string]string) []attribute.KeyValue {
	var attrs []attribute.KeyValue
	s.mu.Lock()
	defer s.mu.Unlock()
	for name, value := range values {
		if key := flagKey(name); s.allowed[key] {
			attrs = append(attrs, attribute.String("nospan.cli.flag."+key, Scrub(value)))
			s.recorded = append(s.recorded, value)
		}
	}
	return attrs
}

func (s *state) fail(message string) {
	s.mu.Lock()
	defer s.mu.Unlock()
	s.failure = message
}

func (s *state) setErrorType(errorType string) {
	s.mu.Lock()
	defer s.mu.Unlock()
	s.errorType = errorType
}

func cmpOr(value, fallback string) string {
	if value != "" {
		return value
	}
	return fallback
}
