package nospan

import (
	"regexp"
	"strings"
)

// The §2.3 sensitive-name rules, shared with the Rust library
// (spec/redaction-vectors.json, sensitive_names). Broad on purpose: a false
// positive only hides a value.
var sensitiveRules = []*regexp.Regexp{
	// Anywhere in the normalized name.
	regexp.MustCompile(`pass|pwd|secret|token|api_?key|auth|credential|cookie|session|private|bearer|dsn|conn(ection)?_?str|cert(ificate)?_?key|signature`),
	// Short words that would match too much inside other words: sig as a
	// whole _-separated segment, key as the whole name or its end.
	regexp.MustCompile(`(^|_)sig(_|$)|key$`),
}

var nameSeparators = strings.NewReplacer("-", "_", ".", "_")

// sensitiveName reports whether a value under this flag name, attribute key
// or env key must not be recorded.
func sensitiveName(name string) bool {
	normalized := nameSeparators.Replace(strings.ToLower(strings.TrimLeft(name, "-")))
	for _, rule := range sensitiveRules {
		if rule.MatchString(normalized) {
			return true
		}
	}
	return false
}
