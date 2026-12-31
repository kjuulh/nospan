package nospan

import (
	"encoding/json"
	"os"
	"slices"
	"strings"
	"testing"
)

type argvCase struct {
	Name     string
	Shorts   []string          `json:"sensitive_shorts"`
	Args     []json.RawMessage `json:"args"`
	Expected []string
}

// args joins array elements, which split token-shaped fixtures.
func (c argvCase) args(t *testing.T) []string {
	t.Helper()
	var out []string
	for _, raw := range c.Args {
		var parts []string
		if err := json.Unmarshal(raw, &parts); err != nil {
			parts = []string{""}
			if err := json.Unmarshal(raw, &parts[0]); err != nil {
				t.Fatalf("%s: %v", c.Name, err)
			}
		}
		out = append(out, strings.Join(parts, ""))
	}
	return out
}

// TestArgvVectors runs the argv cases shared with the Rust library.
func TestArgvVectors(t *testing.T) {
	raw, err := os.ReadFile("../spec/redaction-vectors.json")
	if err != nil {
		t.Fatal(err)
	}
	var spec struct {
		Argv struct{ Cases []argvCase }
	}
	if err := json.Unmarshal(raw, &spec); err != nil {
		t.Fatal(err)
	}
	if len(spec.Argv.Cases) == 0 {
		t.Fatal("no argv cases")
	}
	for _, tc := range spec.Argv.Cases {
		rules := argRules{shorts: map[byte]bool{}}
		for _, s := range tc.Shorts {
			rules.shorts[s[0]] = true
		}
		if got := rules.redact(tc.args(t)); !slices.Equal(got, tc.Expected) {
			t.Errorf("%s:\n got %q\nwant %q", tc.Name, got, tc.Expected)
		}
	}
}
