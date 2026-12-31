package nospan

import (
	"math"
	"regexp"
	"strings"
)

// The §2.3 high-entropy heuristic, used only at CaptureRedacted
// (spec/redaction-vectors.json, argv). Random hex of 32+ characters
// measures above 3.1 bits per character and random base64 above 4.1, in
// 99.9% of samples; identifiers, paths and UUIDs stay below or lack the
// mixed character classes.
const (
	hexEntropyBits    = 3.0
	base64EntropyBits = 4.0
)

var (
	hexRun    = regexp.MustCompile(`[0-9A-Fa-f]{32,}`)
	base64Run = regexp.MustCompile(`[A-Za-z0-9+/_\-]{32,}`)
)

// redactEntropy replaces long random-looking runs with REDACTED.
func redactEntropy(text string) string {
	text = hexRun.ReplaceAllStringFunc(text, func(run string) string {
		return redactIf(run, shannon(run) >= hexEntropyBits)
	})
	return base64Run.ReplaceAllStringFunc(text, func(run string) string {
		return redactIf(run, mixedClasses(run) && shannon(run) >= base64EntropyBits)
	})
}

func redactIf(run string, secret bool) string {
	if secret {
		return redacted
	}
	return run
}

// mixedClasses: an uppercase letter, a lowercase letter and a digit.
func mixedClasses(run string) bool {
	return strings.ContainsAny(run, "ABCDEFGHIJKLMNOPQRSTUVWXYZ") &&
		strings.ContainsAny(run, "abcdefghijklmnopqrstuvwxyz") &&
		strings.ContainsAny(run, "0123456789")
}

// shannon is the entropy of text in bits per byte.
func shannon(text string) float64 {
	var counts [256]int
	for i := 0; i < len(text); i++ {
		counts[text[i]]++
	}
	bits := 0.0
	for _, n := range counts {
		if n > 0 {
			p := float64(n) / float64(len(text))
			bits -= p * math.Log2(p)
		}
	}
	return bits
}
