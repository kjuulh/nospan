package nospancobra

import (
	"context"
	"slices"
	"testing"

	"github.com/spf13/cobra"
	"go.kjuulh.io/nospan"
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
	if got := changedFlags(cmd); !slices.Equal(got, want) {
		t.Errorf("flags %v, want %v", got, want)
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
