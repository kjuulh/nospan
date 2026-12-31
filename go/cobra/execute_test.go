package nospancobra

import (
	"context"
	"os"
	"path/filepath"
	"slices"
	"testing"

	"github.com/spf13/cobra"
	"go.kjuulh.io/nospan"
)

func newRoot(ran *string) *cobra.Command {
	root := &cobra.Command{Use: "demo"}
	root.PersistentFlags().BoolP("verbose", "v", false, "")
	deploy := &cobra.Command{
		Use:  "deploy <target>",
		Args: cobra.ExactArgs(1),
		RunE: func(cmd *cobra.Command, args []string) error {
			*ran = args[0]
			return nil
		},
	}
	deploy.Flags().StringP("token", "t", "", "")
	deploy.Flags().String("region", "eu", "")
	deploy.Flags().Bool("dry-run", false, "")
	root.AddCommand(deploy)
	return root
}

func TestChangedFlagsAreNamesOfSetFlagsOnly(t *testing.T) {
	var ran string
	root := newRoot(&ran)
	root.SetArgs([]string{"deploy", "--token", "s3cr3t", "--verbose", "--dry-run", "prod-db"})
	cmd, err := root.ExecuteC()
	if err != nil || ran != "prod-db" {
		t.Fatalf("err=%v ran=%q", err, ran)
	}
	if got := cmd.CommandPath(); got != "demo deploy" {
		t.Errorf("path %q", got)
	}
	want := []string{"--dry-run", "--token", "--verbose"}
	got, values := changedFlags(cmd)
	if !slices.Equal(got, want) {
		t.Errorf("flags %v, want %v", got, want)
	}
	if values["token"] != "s3cr3t" || values["verbose"] != "true" || len(values) != 3 {
		t.Errorf("values %v", values)
	}
}

func TestShortFlagsIncludeInheritedShorthands(t *testing.T) {
	var ran string
	root := newRoot(&ran)
	root.SetArgs([]string{"deploy", "-t", "s3cr3t", "x"})
	cmd, err := root.ExecuteC()
	if err != nil {
		t.Fatal(err)
	}
	got := shortFlags(cmd)
	if got["t"] != "token" || got["v"] != "verbose" || got["h"] != "help" {
		t.Errorf("short flags %v", got)
	}
}

func TestExecuteWithTelemetryOff(t *testing.T) {
	t.Setenv("OTEL_EXPORTER_OTLP_ENDPOINT", "")
	t.Setenv("OTEL_EXPORTER_OTLP_TRACES_ENDPOINT", "")
	var ran string
	root := newRoot(&ran)
	root.SetArgs([]string{"deploy", "x"})
	ctx, tel := nospan.Start(context.Background())
	if err := Execute(ctx, root, tel); err != nil || ran != "x" {
		t.Fatalf("err=%v ran=%q", err, ran)
	}
	tel.Finish(0)
}

func TestAllowlistedFlagValueReachesTheSpan(t *testing.T) {
	dir := t.TempDir()
	for _, key := range []string{"OTEL_EXPORTER_OTLP_ENDPOINT", "OTEL_EXPORTER_OTLP_TRACES_ENDPOINT", "NOSPAN_CAPTURE"} {
		t.Setenv(key, "")
	}
	t.Setenv("NOSPAN_SPOOL", dir)
	var ran string
	root := newRoot(&ran)
	root.SetArgs([]string{"deploy", "--region", "us", "--token", "s3cr3t", "x"})
	ctx, tel := nospan.Start(context.Background(), nospan.WithAllowFlags("region", "token"))
	if err := Execute(ctx, root, tel); err != nil {
		t.Fatal(err)
	}
	tel.Finish(0)
	attrs := spanAttributes(t, filepath.Join(dir, "traces"))
	if attrs["nospan.cli.flag.region"] != "us" {
		t.Errorf("region: %v", attrs)
	}
	if _, ok := attrs["nospan.cli.flag.token"]; ok {
		t.Error("sensitive flag value recorded")
	}
}

func TestRedactedArgvHidesMappedShortFlags(t *testing.T) {
	dir := t.TempDir()
	for _, key := range []string{"OTEL_EXPORTER_OTLP_ENDPOINT", "OTEL_EXPORTER_OTLP_TRACES_ENDPOINT", "NOSPAN_CAPTURE"} {
		t.Setenv(key, "")
	}
	t.Setenv("NOSPAN_SPOOL", dir)
	args := []string{"deploy", "-t", "s3cr3t", "-v", "x"}
	saved := os.Args
	os.Args = append([]string{"demo"}, args...)
	t.Cleanup(func() { os.Args = saved })
	var ran string
	root := newRoot(&ran)
	root.SetArgs(args)
	ctx, tel := nospan.Start(context.Background(), nospan.WithCapture(nospan.CaptureRedacted))
	if err := Execute(ctx, root, tel); err != nil {
		t.Fatal(err)
	}
	tel.Finish(0)
	got := spanStrings(t, filepath.Join(dir, "traces"), "process.command_args")
	want := []string{"demo", "deploy", "-t", "REDACTED", "-v", "x"}
	if !slices.Equal(got, want) {
		t.Errorf("command args %q, want %q", got, want)
	}
}
