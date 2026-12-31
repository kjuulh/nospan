package nospan

import (
	"errors"
	"os"
	"path/filepath"
	"sync/atomic"
)

// Fixed caps for one spool directory, shared by every process writing to
// it. They are not settings.
const (
	spoolMaxBytes = 64 << 20
	spoolMaxFiles = 10_000
)

var errSpoolFull = errors.New("nospan: spool full")

// spool writes OTLP request bodies to <dir>/<signal>/. Nothing touches the
// disk until the first write.
type spool struct {
	dir     string
	dropped atomic.Int64
}

func newSpool(dir string) *spool {
	if dir == "" {
		return nil
	}
	return &spool{dir: dir}
}

// store writes body as one file, or drops and counts it.
func (s *spool) store(sig signal, body []byte) error {
	err := s.write(sig, body)
	if err != nil {
		s.dropped.Add(1)
	}
	return err
}

func (s *spool) write(sig signal, body []byte) error {
	if s.full(len(body)) {
		return errSpoolFull
	}
	dir := filepath.Join(s.dir, sig.name)
	if err := os.MkdirAll(dir, 0o700); err != nil {
		return err
	}
	return writeAtomic(filepath.Join(dir, fileName()), body)
}

// full reports whether n more bytes in one more file would break a cap.
func (s *spool) full(n int) bool {
	files, bytes := usage(s.dir)
	return files+1 > spoolMaxFiles || bytes+int64(n) > spoolMaxBytes
}
