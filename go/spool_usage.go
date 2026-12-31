package nospan

import (
	"io/fs"
	"os"
	"path/filepath"
	"strings"
)

// usageDepth is the deepest level counted: failed/<signal>/<file> is three
// below the root.
const usageDepth = 3

// tally counts regular files and their bytes under root.
type tally struct {
	root  string
	files int
	bytes int64
}

// usage counts every regular file under the spool and its bytes, without
// following symlinks: signal directories, failed/ and leftover .tmp files.
// A missing or unreadable directory counts as empty.
func usage(root string) (files int, bytes int64) {
	t := &tally{root: root}
	_ = filepath.WalkDir(root, t.visit)
	return t.files, t.bytes
}

func (t *tally) visit(path string, entry fs.DirEntry, err error) error {
	switch {
	case err != nil:
		return nil
	case entry.IsDir():
		return t.descend(path)
	}
	t.add(entry)
	return nil
}

func (t *tally) descend(path string) error {
	if depth(t.root, path) >= usageDepth {
		return fs.SkipDir
	}
	return nil
}

func (t *tally) add(entry fs.DirEntry) {
	if !entry.Type().IsRegular() {
		return
	}
	if info, err := entry.Info(); err == nil {
		t.files++
		t.bytes += info.Size()
	}
}

func depth(root, path string) int {
	rel, err := filepath.Rel(root, path)
	if err != nil || rel == "." {
		return 0
	}
	return strings.Count(rel, string(os.PathSeparator)) + 1
}
