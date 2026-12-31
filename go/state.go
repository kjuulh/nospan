package nospan

import (
	"context"
	"fmt"
	"strings"
	"sync"
	"time"

	"go.opentelemetry.io/otel/attribute"
	"go.opentelemetry.io/otel/codes"
	sdktrace "go.opentelemetry.io/otel/sdk/trace"
	"go.opentelemetry.io/otel/trace"
)

// state is the live invocation. It ends exactly once.
type state struct {
	span     trace.Span
	provider *sdktrace.TracerProvider
	capture  Capture
	timeout  time.Duration

	mu        sync.Mutex
	failure   string
	errorType string
	once      sync.Once
}

func (s *state) recordInvocation(path, flags []string) {
	if s.capture == CaptureOff || len(path) == 0 {
		return
	}
	command := strings.Join(path, " ")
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

// end sets the exit code and status, ends the span and flushes within the
// deadline. fallback is the error.type used when none was set.
func (s *state) end(code int, fallback string) {
	s.once.Do(func() {
		s.span.SetAttributes(attribute.Int("process.exit.code", code))
		if code != 0 {
			s.mu.Lock()
			errorType := cmpOr(s.errorType, fallback)
			description := cmpOr(s.failure, errorType)
			s.mu.Unlock()
			s.span.SetAttributes(attribute.String("error.type", errorType))
			s.span.SetStatus(codes.Error, description)
		}
		s.span.End()
		ctx, cancel := context.WithTimeout(context.Background(), s.timeout)
		defer cancel()
		_ = s.provider.Shutdown(ctx)
	})
}

func exitType(code int) string {
	return fmt.Sprintf("exit_%d", code)
}

func cmpOr(value, fallback string) string {
	if value != "" {
		return value
	}
	return fallback
}
