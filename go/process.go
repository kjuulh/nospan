package nospan

import (
	"os"
	"path/filepath"

	"go.opentelemetry.io/otel/attribute"
)

// executableName is the base name of the running executable, falling back
// to argv[0].
func executableName() string {
	if path, err := os.Executable(); err == nil {
		return filepath.Base(path)
	}
	if len(os.Args) > 0 {
		return filepath.Base(os.Args[0])
	}
	return "unknown"
}

// processAttributes never contain argument or environment values.
func processAttributes() []attribute.KeyValue {
	attrs := []attribute.KeyValue{
		attribute.String("process.executable.name", executableName()),
		attribute.Int("process.pid", os.Getpid()),
		attribute.Int("process.parent_pid", os.Getppid()),
		attribute.Int("process.args_count", len(os.Args)),
		attribute.Bool("process.interactive", interactive()),
	}
	if path, err := os.Executable(); err == nil {
		home, _ := os.UserHomeDir()
		attrs = append(attrs, attribute.String("process.executable.path", localPath(path, home)))
	}
	return attrs
}

func interactive() bool {
	info, err := os.Stdin.Stat()
	return err == nil && info.Mode()&os.ModeCharDevice != 0
}
