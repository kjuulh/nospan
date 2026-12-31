package nospan

import (
	"regexp"
	"strings"
)

var (
	flagName       = regexp.MustCompile(`^[A-Za-z0-9][A-Za-z0-9_.\-]*$`)
	assignmentName = regexp.MustCompile(`^[A-Za-z_][A-Za-z0-9_.\-]*$`)
)

// argFlag is one argument of the form -name, --name, -name=value or
// --name=value, where name is plain.
type argFlag struct {
	raw, dashes, name, value string
	hasValue                 bool
}

func parseFlag(arg string) (argFlag, bool) {
	f := argFlag{raw: arg, dashes: "-"}
	body, ok := strings.CutPrefix(arg, "-")
	if !ok {
		return f, false
	}
	if trimmed, ok := strings.CutPrefix(body, "-"); ok {
		body, f.dashes = trimmed, "--"
	}
	f.name, f.value, f.hasValue = strings.Cut(body, "=")
	return f, flagName.MatchString(f.name)
}

// redact hides the value of a sensitive flag: after "=", or the next
// argument. Other flags keep their name and their value is scrubbed.
func (f argFlag) redact() (string, bool) {
	switch {
	case !sensitiveName(f.name):
		return f.scrubbed(), false
	case f.hasValue:
		return f.dashes + f.name + "=" + redacted, false
	}
	return f.raw, true
}

func (f argFlag) scrubbed() string {
	if f.hasValue {
		return f.dashes + f.name + "=" + redactValue(f.value)
	}
	return redactValue(f.raw)
}

// redactValue hides sensitive NAME=value assignments, then applies the
// value scrubber and the entropy heuristic.
func redactValue(value string) string {
	if name, _, ok := strings.Cut(value, "="); ok && assignmentName.MatchString(name) && sensitiveName(name) {
		return name + "=" + redacted
	}
	return redactEntropy(Scrub(value))
}
