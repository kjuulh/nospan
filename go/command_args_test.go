package nospan

import (
	"context"
	"os"
	"slices"
	"testing"
)

// runArgs pretends the process was started with argv and NOSPAN_CAPTURE
// set to capture, then runs one invocation with opts and returns
// process.command_args.
func runArgs(t *testing.T, argv []string, aliases map[string]string, capture string, opts ...Option) []string {
	t.Helper()
	c := startCollector(t)
	t.Setenv("NOSPAN_CAPTURE", capture)
	saved := os.Args
	os.Args = argv
	t.Cleanup(func() { os.Args = saved })
	_, tel := Start(context.Background(), opts...)
	tel.ShortFlags(aliases)
	tel.Finish(0)
	return strs(attr(c.spans()[0].Attributes, "process.command_args"))
}

func TestRedactedRecordsTheRedactedArgv(t *testing.T) {
	got := runArgs(t, []string{"tool", "-p", "hunter2", "--token=x", "--env", "prod"},
		map[string]string{"p": "password", "e": "env"}, "", WithCapture(CaptureRedacted))
	want := []string{"tool", "-p", "REDACTED", "--token=REDACTED", "--env", "prod"}
	if !slices.Equal(got, want) {
		t.Errorf("got %q, want %q", got, want)
	}
}

func TestCommandArgsNeedTheRedactedCeiling(t *testing.T) {
	if got := runArgs(t, []string{"tool", "prod"}, nil, "", WithAllowFlags("env")); got != nil {
		t.Errorf("allowlist ceiling recorded argv %q", got)
	}
	if got := runArgs(t, []string{"tool", "prod"}, nil, "redacted"); got != nil {
		t.Errorf("NOSPAN_CAPTURE raised the ceiling: %q", got)
	}
}

func TestCaptureEnvLowersRedacted(t *testing.T) {
	if got := runArgs(t, []string{"tool", "prod"}, nil, "names", WithCapture(CaptureRedacted)); got != nil {
		t.Errorf("NOSPAN_CAPTURE=names kept argv %q", got)
	}
}

func TestOnlySensitiveSingleLetterShortsCount(t *testing.T) {
	s := &state{capture: CaptureAllowlist}
	s.shortFlags(map[string]string{"p": "password"})
	if s.args.shorts != nil {
		t.Error("short flags kept below CaptureRedacted")
	}
	s.capture = CaptureRedacted
	s.shortFlags(map[string]string{"p": "password", "e": "env", "tk": "token"})
	if !s.args.shorts['p'] || len(s.args.shorts) != 1 {
		t.Errorf("shorts %v", s.args.shorts)
	}
}
