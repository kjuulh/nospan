package nospan

import (
	"crypto/rand"
	"encoding/hex"
	"errors"
	"fmt"
	"os"
	"time"
)

// fileName is <unix_nanos>-<pid>-<rand>.pb. crypto/rand.Read never fails.
func fileName() string {
	var b [8]byte
	_, _ = rand.Read(b[:])
	return fmt.Sprintf("%d-%d-%s.pb", time.Now().UnixNano(), os.Getpid(), hex.EncodeToString(b[:]))
}

// writeAtomic writes path+".tmp" create-exclusive with mode 0600 and
// renames it into place, so readers never see a partial file. A .tmp this
// call created is removed on failure.
func writeAtomic(path string, body []byte) error {
	tmp := path + ".tmp"
	f, err := os.OpenFile(tmp, os.O_WRONLY|os.O_CREATE|os.O_EXCL, 0o600)
	if err != nil {
		return err
	}
	if err := complete(f, tmp, path, body); err != nil {
		_ = os.Remove(tmp)
		return err
	}
	return nil
}

func complete(f *os.File, tmp, path string, body []byte) error {
	_, err := f.Write(body)
	if err = errors.Join(err, f.Close()); err != nil {
		return err
	}
	return os.Rename(tmp, path)
}
