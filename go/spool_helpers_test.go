package nospan

import (
	"os"
	"path/filepath"
	"regexp"
	"testing"

	"google.golang.org/protobuf/proto"
)

var spoolName = regexp.MustCompile(`^\d+-\d+-[0-9a-f]{16}\.pb$`)

// useSpool points NOSPAN_SPOOL at a fresh directory, with no endpoint.
func useSpool(t *testing.T) string {
	t.Helper()
	clearEnv(t)
	dir := filepath.Join(t.TempDir(), "spool")
	t.Setenv("NOSPAN_SPOOL", dir)
	return dir
}

// spooled decodes every file in <dir>/<sig> into a new message from mk,
// checking names and modes on the way.
func spooled[M proto.Message](t *testing.T, dir, sig string, mk func() M) []M {
	t.Helper()
	entries, _ := os.ReadDir(filepath.Join(dir, sig))
	var out []M
	for _, entry := range entries {
		if !spoolName.MatchString(entry.Name()) {
			t.Errorf("unexpected spool file %q", entry.Name())
			continue
		}
		info, _ := entry.Info()
		if info.Mode().Perm() != 0o600 {
			t.Errorf("%s mode %v", entry.Name(), info.Mode())
		}
		body, err := os.ReadFile(filepath.Join(dir, sig, entry.Name()))
		if err != nil {
			t.Fatal(err)
		}
		msg := mk()
		if err := proto.Unmarshal(body, msg); err != nil {
			t.Fatalf("%s: %v", entry.Name(), err)
		}
		out = append(out, msg)
	}
	return out
}

func dirMode(t *testing.T, path string) os.FileMode {
	t.Helper()
	info, err := os.Stat(path)
	if err != nil {
		t.Fatal(err)
	}
	return info.Mode().Perm()
}
