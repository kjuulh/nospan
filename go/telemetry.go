package nospan

import (
	"flag"
	"path/filepath"
)

// Telemetry is one invocation. Call Finish before os.Exit; os.Exit skips
// deferred calls. All methods are no-ops when telemetry is off.
type Telemetry struct {
	st *state
}

// RecordInvocation records the command path ([]string{"tool", "deploy"})
// and the names of the flags that were set ([]string{"--dry-run"}). Never
// pass values.
func (t *Telemetry) RecordInvocation(path, flags []string) {
	if t.st != nil {
		t.st.recordInvocation(path, flags)
	}
}

// RecordFlagValues offers the values of set flags, keyed by flag name.
// Only flags named in WithAllowFlags or ForceAllowFlag are kept, and only
// at CaptureAllowlist; everything else is discarded unread.
func (t *Telemetry) RecordFlagValues(values map[string]string) {
	if t.st != nil {
		t.st.recordFlagValues(values)
	}
}

// Flags records the flags set on a standard library FlagSet, after Parse:
// their names, and the values of allowlisted ones.
func (t *Telemetry) Flags(fs *flag.FlagSet) {
	var flags []string
	values := map[string]string{}
	fs.Visit(func(f *flag.Flag) {
		flags = append(flags, "-"+f.Name)
		values[f.Name] = f.Value.String()
	})
	t.RecordInvocation([]string{filepath.Base(fs.Name())}, flags)
	t.RecordFlagValues(values)
}

// Fail records why the invocation failed. At Finish, this process's
// argument values (4+ characters, not subcommands or recorded allowlisted
// values) become REDACTED, the home directory becomes ~, and the message
// is scrubbed of secrets.
func (t *Telemetry) Fail(err error) {
	if t.st != nil && err != nil {
		t.st.fail(err.Error())
	}
}

// SetErrorType sets a low-cardinality error.type (default exit_<code>).
func (t *Telemetry) SetErrorType(errorType string) {
	if t.st != nil {
		t.st.setErrorType(errorType)
	}
}

// Finish ends the span with code, flushes within the deadline and returns
// code, for os.Exit(tel.Finish(code)).
func (t *Telemetry) Finish(code int) int {
	if t.st != nil {
		t.st.end(code, exitType(code))
	}
	return code
}

// Recover, deferred in main, records a panic (exit code 2, error.type
// panic), flushes and re-panics.
func (t *Telemetry) Recover() {
	r := recover()
	if r == nil {
		return
	}
	if t.st != nil {
		t.st.end(2, "panic")
	}
	panic(r)
}
