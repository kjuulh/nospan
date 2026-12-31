package nospan

import (
	"math"
	"testing"
)

func TestShannon(t *testing.T) {
	for text, want := range map[string]float64{"aaaa": 0, "abab": 1, "abcd": 2, "0123456789abcdef": 4} {
		if got := shannon(text); math.Abs(got-want) > 1e-9 {
			t.Errorf("%q: %v, want %v", text, got, want)
		}
	}
}

func TestEntropyNeedsLengthAndMixedClasses(t *testing.T) {
	for _, keep := range []string{
		"Ab3dEf9hXy",                           // short
		"abcdefghijklmnopqrstuvwxyz0123456789", // no uppercase
		"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghij", // no digit
	} {
		if got := redactEntropy(keep); got != keep {
			t.Errorf("%q became %q", keep, got)
		}
	}
	if got := redactEntropy("abcdefghijklmnopqrstuvwxyzABCDEFGHIJ0123456789"); got != redacted {
		t.Errorf("mixed high-entropy run kept: %q", got)
	}
}

func TestParseFlag(t *testing.T) {
	f, ok := parseFlag("--api-key=a=b")
	if !ok || f.dashes != "--" || f.name != "api-key" || f.value != "a=b" || !f.hasValue {
		t.Errorf("got %+v %v", f, ok)
	}
	for _, notFlag := range []string{"-", "--", "plain", "---x", "--=x", "-----BEGIN KEY"} {
		if _, ok := parseFlag(notFlag); ok {
			t.Errorf("%q parsed as a flag", notFlag)
		}
	}
}
