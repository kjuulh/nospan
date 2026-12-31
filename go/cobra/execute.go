// Package nospancobra records cobra invocations with nospan.
package nospancobra

import (
	"context"
	"strings"

	"github.com/spf13/cobra"
	"github.com/spf13/pflag"
	"go.kjuulh.io/nospan"
)

// Execute runs root like root.ExecuteContext and records the command that ran
// (its CommandPath) and the names of the flags set on the command line. It
// works whether or not commands define their own persistent hooks.
func Execute(ctx context.Context, root *cobra.Command, tel *nospan.Telemetry) error {
	cmd, err := root.ExecuteContextC(ctx)
	if cmd != nil {
		tel.RecordInvocation(strings.Fields(cmd.CommandPath()), changedFlags(cmd))
	}
	return err
}

func changedFlags(cmd *cobra.Command) []string {
	var flags []string
	cmd.Flags().Visit(func(f *pflag.Flag) {
		flags = append(flags, "--"+f.Name)
	})
	return flags
}
