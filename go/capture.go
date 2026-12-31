package nospan

import "strings"

// Capture is the most an invocation may record. The tool author sets the
// ceiling in code; NOSPAN_CAPTURE can lower it but never raise it.
type Capture int

const (
	// CaptureOff records only the executable name and the exit code.
	CaptureOff Capture = iota
	// CaptureNames also records the command path and the names of the flags
	// that were set. No values. This is the default.
	CaptureNames
	// CaptureAllowlist also records the values of flags named in
	// WithAllowFlags, passed through Scrub.
	CaptureAllowlist
)

// captureLevels are the NOSPAN_CAPTURE values.
var captureLevels = map[string]Capture{"off": CaptureOff, "names": CaptureNames, "allowlist": CaptureAllowlist}

// loweredBy applies a NOSPAN_CAPTURE value. Unknown values and levels above
// the ceiling keep the ceiling.
func (c Capture) loweredBy(value string) Capture {
	requested, ok := captureLevels[strings.ToLower(strings.TrimSpace(value))]
	if !ok {
		return c
	}
	return min(c, requested)
}
