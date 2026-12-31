package nospan

import (
	"context"
	"fmt"

	"go.opentelemetry.io/otel/attribute"
	"go.opentelemetry.io/otel/codes"
)

// end sets the exit code and status, ends the span and flushes every
// signal within one deadline. fallback is the error.type used
// when none was set.
func (s *state) end(code int, fallback string) {
	s.once.Do(func() {
		s.closeSpan(code, fallback)
		ctx, cancel := context.WithTimeout(context.Background(), s.timeout)
		defer cancel()
		s.pipes.shutdown(ctx)
	})
}

// closeSpan ends the span and returns error.type, empty on success.
func (s *state) closeSpan(code int, fallback string) string {
	s.span.SetAttributes(attribute.Int("process.exit.code", code))
	errorType := ""
	if code != 0 {
		s.mu.Lock()
		errorType = cmpOr(s.errorType, fallback)
		description := cmpOr(s.failure, errorType)
		s.mu.Unlock()
		s.span.SetAttributes(attribute.String("error.type", errorType))
		s.span.SetStatus(codes.Error, description)
	}
	s.span.End()
	return errorType
}

func exitType(code int) string {
	return fmt.Sprintf("exit_%d", code)
}
