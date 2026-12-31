package nospan

import (
	"fmt"
	"log/slog"
)

// scrubRecord copies r for OpenTelemetry: attributes with sensitive key
// names become REDACTED, and every text value, plus the message, goes
// through Scrub.
func scrubRecord(r slog.Record) slog.Record {
	out := slog.NewRecord(r.Time, r.Level, Scrub(r.Message), r.PC)
	r.Attrs(func(a slog.Attr) bool {
		out.AddAttrs(scrubAttr(a))
		return true
	})
	return out
}

func scrubAttrs(attrs []slog.Attr) []slog.Attr {
	out := make([]slog.Attr, len(attrs))
	for i, a := range attrs {
		out[i] = scrubAttr(a)
	}
	return out
}

// scrubAttr redacts values under sensitive key names and scrubs the rest.
func scrubAttr(a slog.Attr) slog.Attr {
	if sensitiveName(a.Key) {
		return slog.String(a.Key, "REDACTED")
	}
	return slog.Attr{Key: a.Key, Value: scrubValue(a.Value.Resolve())}
}

func scrubValue(v slog.Value) slog.Value {
	switch v.Kind() {
	case slog.KindString:
		return slog.StringValue(Scrub(v.String()))
	case slog.KindGroup:
		return slog.GroupValue(scrubAttrs(v.Group())...)
	}
	return scrubOther(v)
}

// scrubOther keeps numbers, booleans, times and durations. Arbitrary values
// (errors, structs, maps, slices) are formatted to text and scrubbed, since
// their fields could hold anything.
func scrubOther(v slog.Value) slog.Value {
	if v.Kind() == slog.KindAny {
		return slog.StringValue(Scrub(fmt.Sprint(v.Any())))
	}
	return v
}
