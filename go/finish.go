package nospan

import (
	"context"
	"fmt"
	"sync"

	"go.opentelemetry.io/otel/attribute"
	"go.opentelemetry.io/otel/codes"
)

// end sets the exit code and status, ends the span and flushes every
// signal in parallel within one deadline. fallback is the error.type used
// when none was set.
func (s *state) end(code int, fallback string) {
	s.once.Do(func() {
		errorType := s.closeSpan(code, fallback)
		ctx, cancel := context.WithTimeout(context.Background(), s.timeout)
		defer cancel()
		var wg sync.WaitGroup
		if m := s.pipes.meters; m != nil {
			attrs := s.metricAttributes(errorType)
			wg.Go(func() { m.finish(ctx, attrs) })
		}
		s.pipes.shutdown(ctx)
		wg.Wait()
	})
}

// closeSpan ends the span and returns error.type, empty on success.
func (s *state) closeSpan(code int, fallback string) string {
	s.span.SetAttributes(attribute.Int("process.exit.code", code))
	s.span.SetAttributes(s.commandArgs()...)
	errorType := ""
	if code != 0 {
		s.mu.Lock()
		errorType = cmpOr(s.errorType, fallback)
		description := cmpOr(s.failureLocked(), errorType)
		s.mu.Unlock()
		s.span.SetAttributes(attribute.String("error.type", errorType))
		s.span.SetStatus(codes.Error, description)
	}
	s.span.End()
	return errorType
}

// metricAttributes are low-cardinality: no pid or instance id (§3.7).
func (s *state) metricAttributes(errorType string) []attribute.KeyValue {
	attrs := []attribute.KeyValue{attribute.String("process.executable.name", executableName())}
	s.mu.Lock()
	command := s.command
	s.mu.Unlock()
	if command != "" {
		attrs = append(attrs, attribute.String("nospan.cli.command", command))
	}
	if errorType != "" {
		attrs = append(attrs, attribute.String("error.type", errorType))
	}
	return attrs
}

func exitType(code int) string {
	return fmt.Sprintf("exit_%d", code)
}
