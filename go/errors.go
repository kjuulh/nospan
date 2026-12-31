package nospan

import (
	"fmt"
	"io"
	"os"
	"strings"
	"sync/atomic"

	"go.opentelemetry.io/otel"
)

// errorCounter is the OTel global error handler while telemetry is on.
// Export errors must not clutter a CLI's stderr, so they are counted and
// printed (scrubbed) only when OTEL_LOG_LEVEL=debug.
type errorCounter struct {
	count atomic.Int64
	debug io.Writer // nil: count only
}

func (h *errorCounter) Handle(err error) {
	h.count.Add(1)
	if h.debug != nil && err != nil {
		_, _ = fmt.Fprintf(h.debug, "nospan: otel: %s\n", Scrub(err.Error()))
	}
}

// installErrorHandler replaces the SDK's default handler, which prints
// every error to stderr.
func installErrorHandler(env lookupFunc) *errorCounter {
	h := &errorCounter{}
	if strings.EqualFold(get(env, "OTEL_LOG_LEVEL"), "debug") {
		h.debug = os.Stderr
	}
	otel.SetErrorHandler(h)
	return h
}
