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
)

// loweredBy applies a NOSPAN_CAPTURE value. Unknown values and levels above
// the ceiling keep the ceiling.
func (c Capture) loweredBy(value string) Capture {
	var requested Capture
	switch strings.ToLower(strings.TrimSpace(value)) {
	case "off":
		requested = CaptureOff
	case "names":
		requested = CaptureNames
	default:
		return c
	}
	return min(c, requested)
}
