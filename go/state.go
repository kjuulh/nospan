package nospan

import (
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
	timeout time.Duration

	mu        sync.Mutex
	command   string
	failure   string
	errorType string
	once      sync.Once
}

func (s *state) recordInvocation(path, flags []string) {
	if s.capture == CaptureOff || len(path) == 0 {
		return
	}
	command := strings.Join(path, " ")
	s.mu.Lock()
	s.command = command
	s.mu.Unlock()
	s.span.SetName(command)
	s.span.SetAttributes(
		attribute.String("nospan.cli.command", command),
		attribute.StringSlice("nospan.cli.flags", flags),
	)
}

func (s *state) fail(message string) {
	s.mu.Lock()
	defer s.mu.Unlock()
	s.failure = Scrub(message)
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
