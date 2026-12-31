package nospan

import (
	"os"
	"path/filepath"
	"strconv"
	"testing"
)

func TestSpoolFullByBytesDropsAndCounts(t *testing.T) {
	sp := &spool{dir: t.TempDir()}
	if err := sp.store(signalLogs, []byte("x")); err != nil {
		t.Fatal(err)
	}
	big, err := os.Create(filepath.Join(sp.dir, "logs", "big.pb"))
	if err != nil {
		t.Fatal(err)
	}
	_ = big.Truncate(spoolMaxBytes - 1) // sparse: no real disk use
	_ = big.Close()
	if err := sp.store(signalTraces, []byte("yy")); err != errSpoolFull {
		t.Errorf("got %v, want errSpoolFull", err)
	}
	if sp.dropped.Load() != 1 {
		t.Errorf("dropped %d", sp.dropped.Load())
	}
}

func TestSpoolFullByCountDropsAndCounts(t *testing.T) {
	sp := &spool{dir: t.TempDir()}
	metrics := filepath.Join(sp.dir, "metrics")
	if err := os.MkdirAll(metrics, 0o700); err != nil {
		t.Fatal(err)
	}
	for i := range spoolMaxFiles {
		if err := os.WriteFile(filepath.Join(metrics, strconv.Itoa(i)), nil, 0o600); err != nil {
			t.Fatal(err)
		}
	}
	if err := sp.store(signalTraces, []byte("z")); err != errSpoolFull {
		t.Errorf("got %v, want errSpoolFull", err)
	}
	if entries, _ := os.ReadDir(filepath.Join(sp.dir, "traces")); len(entries) != 0 {
		t.Errorf("wrote %d files past the cap", len(entries))
	}
}

func TestUsageCountsEveryFileButNotSymlinks(t *testing.T) {
	root := t.TempDir()
	_ = os.MkdirAll(filepath.Join(root, "failed", "logs", "deeper"), 0o700)
	_ = os.WriteFile(filepath.Join(root, "failed", "logs", "x.pb"), []byte("12345"), 0o600)
	_ = os.WriteFile(filepath.Join(root, "failed", "logs", "deeper", "y.pb"), []byte("1"), 0o600)
	_ = os.WriteFile(filepath.Join(root, "stray"), []byte("123"), 0o600)
	_ = os.Symlink("/etc/hostname", filepath.Join(root, "link"))
	if files, bytes := usage(root); files != 2 || bytes != 8 {
		t.Errorf("files %d bytes %d", files, bytes)
	}
	if files, _ := usage(filepath.Join(root, "missing")); files != 0 {
		t.Error("missing dir should be empty")
	}
}

func TestWriteAtomicLeavesOnlyTheFinalFile(t *testing.T) {
	sp := &spool{dir: filepath.Join(t.TempDir(), "spool")}
	if err := sp.store(signalTraces, []byte("body")); err != nil {
		t.Fatal(err)
	}
	entries, _ := os.ReadDir(filepath.Join(sp.dir, "traces"))
	if len(entries) != 1 || !spoolName.MatchString(entries[0].Name()) {
		t.Fatalf("entries %v", entries)
	}
	for _, d := range []string{sp.dir, filepath.Join(sp.dir, "traces")} {
		if mode := dirMode(t, d); mode != 0o700 {
			t.Errorf("%s mode %v", d, mode)
		}
	}
}
