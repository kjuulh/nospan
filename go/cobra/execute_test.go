package nospancobra

import (
	"context"
	"os"
	"path/filepath"
	"slices"
	"testing"

	"github.com/spf13/cobra"
	"go.kjuulh.io/nospan"
	collectortrace "go.opentelemetry.io/proto/otlp/collector/trace/v1"
	"google.golang.org/protobuf/proto"
)

func newRoot(ran *string) *cobra.Command {
	root := &cobra.Command{Use: "demo"}
	root.PersistentFlags().Bool("verbose", false, "")
	deploy := &cobra.Command{
		Use:  "deploy <target>",
		Args: cobra.ExactArgs(1),
		RunE: func(cmd *cobra.Command, args []string) error {
			*ran = args[0]
			return nil
		},
	}
	deploy.Flags().String("token", "", "")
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

// spanAttributes decodes the single spooled trace file and returns the
// string attributes of its span.
func spanAttributes(t *testing.T, dir string) map[string]string {
	t.Helper()
	entries, err := os.ReadDir(dir)
	if err != nil || len(entries) != 1 {
		t.Fatalf("spool: %v %v", entries, err)
	}
	body, _ := os.ReadFile(filepath.Join(dir, entries[0].Name()))
	req := &collectortrace.ExportTraceServiceRequest{}
	if err := proto.Unmarshal(body, req); err != nil {
		t.Fatal(err)
	}
	out := map[string]string{}
	for _, kv := range req.ResourceSpans[0].ScopeSpans[0].Spans[0].Attributes {
		out[kv.Key] = kv.Value.GetStringValue()
	}
	return out
}
