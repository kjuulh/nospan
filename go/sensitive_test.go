package nospan

import (
	"encoding/json"
	"os"
	"testing"
)

// TestSensitiveNameVectors runs the cases shared with the Rust library.
func TestSensitiveNameVectors(t *testing.T) {
	raw, err := os.ReadFile("../spec/redaction-vectors.json")
	if err != nil {
		t.Fatal(err)
	}
	var spec struct {
		SensitiveNames struct {
			Sensitive    []string `json:"sensitive"`
			NotSensitive []string `json:"not_sensitive"`
		} `json:"sensitive_names"`
	}
	if err := json.Unmarshal(raw, &spec); err != nil {
		t.Fatal(err)
	}
	if len(spec.SensitiveNames.Sensitive) == 0 {
		t.Fatal("no sensitive_names cases")
	}
	for _, name := range spec.SensitiveNames.Sensitive {
		if !sensitiveName(name) {
			t.Errorf("%q should be sensitive", name)
		}
	}
	for _, name := range spec.SensitiveNames.NotSensitive {
		if sensitiveName(name) {
			t.Errorf("%q should not be sensitive", name)
		}
	}
}
