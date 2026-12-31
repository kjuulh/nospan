package nospan

import (
	"context"
	"log/slog"

	"go.opentelemetry.io/contrib/bridges/otelslog"
)

// Handler returns a slog.Handler that passes every record to next and, when
// logs have a destination, also exports it through OpenTelemetry with the
// trace and span ids from the record's context. Exported attributes and
// messages are scrubbed; next gets the record untouched. OpenTelemetry
// receives the records next accepts (next decides the level). When logs are
// off, Handler returns next itself.
func (t *Telemetry) Handler(next slog.Handler) slog.Handler {
	if t.st == nil || t.st.pipes.logs == nil {
		return next
	}
	bridge := otelslog.NewHandler(scopeName,
		otelslog.WithLoggerProvider(t.st.pipes.logs),
		otelslog.WithVersion(version))
	return fanout{next: next, otel: bridge}
}

// fanout sends each record to the app's handler untouched and a scrubbed
// copy to the bridge. Bridge errors never reach the app.
type fanout struct {
	next, otel slog.Handler
}

func (h fanout) Enabled(ctx context.Context, level slog.Level) bool {
	return h.next.Enabled(ctx, level)
}

func (h fanout) Handle(ctx context.Context, r slog.Record) error {
	err := h.next.Handle(ctx, r.Clone())
	if h.otel.Enabled(ctx, r.Level) {
		_ = h.otel.Handle(ctx, scrubRecord(r))
	}
	return err
}

func (h fanout) WithAttrs(attrs []slog.Attr) slog.Handler {
	return fanout{next: h.next.WithAttrs(attrs), otel: h.otel.WithAttrs(scrubAttrs(attrs))}
}

func (h fanout) WithGroup(name string) slog.Handler {
	if name == "" {
		return h
	}
	return fanout{next: h.next.WithGroup(name), otel: h.otel.WithGroup(name)}
}
