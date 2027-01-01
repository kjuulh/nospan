package nospan

import (
	"encoding/json"
	"os"
	"strings"
	"testing"
)

// joinParts decodes spec strings where an element may be an array of
// strings, joined with no separator (it splits token-shaped fixtures).
func joinParts(t *testing.T, name string, raws []json.RawMessage) []string {
	t.Helper()
	var out []string
	for _, raw := range raws {
		var parts []string
		if err := json.Unmarshal(raw, &parts); err != nil {
			parts = []string{""}
			if err := json.Unmarshal(raw, &parts[0]); err != nil {
				t.Fatalf("%s: %v", name, err)
			}
		}
		out = append(out, strings.Join(parts, ""))
	}
	return out
}

type statusSpec struct {
	EchoedArgs struct {
		Cases []struct {
			Name, Message, Expected string
			Args, Path, Allowed     []json.RawMessage
		}
	} `json:"echoed_args"`
	HomeDir struct {
		Cases []struct{ Name, Home, Message, Expected string }
	} `json:"home_dir"`
	LocalPath struct {
		Cases []struct{ Name, Home, Path, Expected string }
	} `json:"local_path"`
}

func loadStatusSpec(t *testing.T) statusSpec {
	t.Helper()
	raw, err := os.ReadFile("../spec/redaction-vectors.json")
	if err != nil {
		t.Fatal(err)
	}
	var spec statusSpec
	if err := json.Unmarshal(raw, &spec); err != nil {
		t.Fatal(err)
	}
	if len(spec.EchoedArgs.Cases) == 0 || len(spec.HomeDir.Cases) == 0 {
		t.Fatal("no echoed_args or home_dir cases")
	}
	return spec
}

// TestEchoedArgsVectors runs the echoed_args cases shared with Rust.
func TestEchoedArgsVectors(t *testing.T) {
	for _, tc := range loadStatusSpec(t).EchoedArgs.Cases {
		args := joinParts(t, tc.Name, tc.Args)
		path := joinParts(t, tc.Name, tc.Path)
		allowed := joinParts(t, tc.Name, tc.Allowed)
		if got := redactEchoed(args, path, allowed, tc.Message); got != tc.Expected {
			t.Errorf("%s: got %q, want %q", tc.Name, got, tc.Expected)
		}
	}
}

// TestHomeDirVectors runs the home_dir cases shared with Rust.
func TestHomeDirVectors(t *testing.T) {
	for _, tc := range loadStatusSpec(t).HomeDir.Cases {
		if got := replaceHome(tc.Message, tc.Home); got != tc.Expected {
			t.Errorf("%s: got %q, want %q", tc.Name, got, tc.Expected)
		}
	}
}

func TestStatusMessageRunsEveryStepInOrder(t *testing.T) {
	args := []string{"tool", "/home/alice/key.pem", "--password=hunter2"}
	message := "read /home/alice/key.pem in /home/alice and /home/bob: password=hunter2"
	want := "read REDACTED in ~ and /home/USER: password=REDACTED"
	if got := statusMessage(args, nil, nil, "/home/alice", message); got != want {
		t.Errorf("got %q, want %q", got, want)
	}
	if got := statusMessage(args, nil, nil, "", "in /home/alice"); got != "in /home/USER" {
		t.Errorf("no home: got %q", got)
	}
}

// TestLocalPathVectors runs the local_path cases shared with Rust.
func TestLocalPathVectors(t *testing.T) {
	cases := loadStatusSpec(t).LocalPath.Cases
	if len(cases) == 0 {
		t.Fatal("no local_path cases")
	}
	for _, tc := range cases {
		if got := localPath(tc.Path, tc.Home); got != tc.Expected {
			t.Errorf("%s: got %q, want %q", tc.Name, got, tc.Expected)
		}
	}
}
