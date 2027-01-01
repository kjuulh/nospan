package nospan

import (
	"cmp"
	"slices"
	"strings"
	"unicode/utf8"
)

// The Rust library carries the same rules; the echoed_args and home_dir
// sections of spec/redaction-vectors.json hold the cases both must pass.

// minEchoedChars: shorter values are kept, since they'd mangle messages
// (-n 42, --env dev) and say little.
const minEchoedChars = 4

// statusMessage is the status description recorded from Fail: message
// without the argument values of args (see redactEchoed), with home as ~,
// then scrubbed.
func statusMessage(args, path, allowed []string, home, message string) string {
	return Scrub(replaceHome(redactEchoed(args, path, allowed, message), home))
}

// redactEchoed replaces every value in args (the argv, executable first)
// found in message with REDACTED, except command path words (path) and
// recorded allowlisted values (allowed).
func redactEchoed(args, path, allowed []string, message string) string {
	var values []string
	for _, arg := range args[min(1, len(args)):] {
		if v, ok := argValue(arg); ok && echoable(v, path, allowed) {
			values = append(values, v)
		}
	}
	slices.SortFunc(values, func(a, b string) int {
		return cmp.Or(cmp.Compare(len(b), len(a)), strings.Compare(a, b))
	})
	for _, v := range slices.Compact(values) {
		message = replaceBounded(message, v, "REDACTED", isASCIIAlnum)
	}
	return message
}

// argValue is a positional argument whole, or what follows '=' in a flag.
func argValue(arg string) (string, bool) {
	if !strings.HasPrefix(arg, "-") {
		return arg, true
	}
	_, value, ok := strings.Cut(arg, "=")
	return value, ok
}

func echoable(value string, path, allowed []string) bool {
	return utf8.RuneCountInString(value) >= minEchoedChars &&
		!slices.Contains(path, value) && !slices.Contains(allowed, value)
}

// replaceHome replaces home with ~ where it isn't part of a longer path
// segment. Ignored unless absolute and longer than "/".
func replaceHome(message, home string) string {
	home = strings.TrimRight(home, "/")
	if !strings.HasPrefix(home, "/") {
		return message
	}
	return replaceBounded(message, home, "~", isPathWordByte)
}

// localPath is a filesystem path as nospan records it: this process's home
// directory as ~, then scrubbed, so no user name is left in it.
func localPath(path, home string) string {
	return Scrub(replaceHome(path, home))
}
