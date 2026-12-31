package nospan

import "strings"

// redacted replaces every hidden value.
const redacted = "REDACTED"

// argRules redacts a full argv by the §2.3 rules, for process.command_args
// at CaptureRedacted. shorts are the short flags the CLI framework maps to
// sensitive long names. The cases live in spec/redaction-vectors.json
// (argv), shared with the Rust library.
type argRules struct {
	shorts map[byte]bool
}

func (r argRules) redact(args []string) []string {
	out := make([]string, len(args))
	hideNext := false
	for i, arg := range args {
		if hideNext {
			out[i], hideNext = redacted, false
			continue
		}
		out[i], hideNext = r.arg(arg)
	}
	return out
}

// arg redacts one argument and reports whether the next one is its value.
func (r argRules) arg(arg string) (string, bool) {
	f, ok := parseFlag(arg)
	if !ok {
		return redactValue(arg), false
	}
	if i := r.firstShort(f); i > 0 {
		return attachedShort(arg, i)
	}
	return f.redact()
}

// firstShort is the index in arg of the first sensitive short in a
// single-dash group like -vp or -phunter2, or 0.
func (r argRules) firstShort(f argFlag) int {
	if f.dashes != "-" {
		return 0
	}
	group := f.raw[1:]
	if end := strings.IndexFunc(group, notAlnum); end >= 0 {
		group = group[:end]
	}
	return strings.IndexFunc(group, r.isShort) + 1
}

func (r argRules) isShort(c rune) bool { return c < 128 && r.shorts[byte(c)] }

// attachedShort hides what follows the short at i: the rest of the
// argument, or the next one.
func attachedShort(arg string, i int) (string, bool) {
	rest := arg[i+1:]
	if rest == "" {
		return arg, true
	}
	if rest[0] == '=' {
		return arg[:i+1] + "=" + redacted, false
	}
	return arg[:i+1] + redacted, false
}

func notAlnum(c rune) bool {
	return !strings.ContainsRune("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789", c)
}
