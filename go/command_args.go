package nospan

import (
	"os"

	"go.opentelemetry.io/otel/attribute"
)

// ShortFlags maps short flag names to the long names they stand for
// ({"p": "password"}), so that CaptureRedacted hides "-p hunter2" like
// "--password hunter2". nospancobra.Execute calls it for the command that
// ran. Ignored below CaptureRedacted.
func (t *Telemetry) ShortFlags(aliases map[string]string) {
	if t.st != nil {
		t.st.shortFlags(aliases)
	}
}

func (s *state) shortFlags(aliases map[string]string) {
	if s.capture < CaptureRedacted {
		return
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	if s.args.shorts == nil {
		s.args.shorts = map[byte]bool{}
	}
	for short, long := range aliases {
		if len(short) == 1 && sensitiveName(long) {
			s.args.shorts[short[0]] = true
		}
	}
}

// commandArgs is process.command_args, redacted, at CaptureRedacted only.
func (s *state) commandArgs() []attribute.KeyValue {
	if s.capture < CaptureRedacted {
		return nil
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	return []attribute.KeyValue{attribute.StringSlice("process.command_args", s.args.redact(os.Args))}
}
