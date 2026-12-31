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
// (its CommandPath) and the names of the flags set on the command line.
// Short flags and their long names go to the telemetry too, so the
// redacted capture level hides -p hunter2 when --password is sensitive.
// Values are offered to the telemetry, which keeps only those of flags named
// in nospan.WithAllowFlags. It works whether or not commands define their
// own persistent hooks.
func Execute(ctx context.Context, root *cobra.Command, tel *nospan.Telemetry) error {
	cmd, err := root.ExecuteContextC(ctx)
	if cmd != nil {
		names, values := changedFlags(cmd)
		tel.RecordInvocation(strings.Fields(cmd.CommandPath()), names)
		tel.RecordFlagValues(values)
		tel.ShortFlags(shortFlags(cmd))
	}
	return err
}

func changedFlags(cmd *cobra.Command) ([]string, map[string]string) {
	var names []string
	values := map[string]string{}
	cmd.Flags().Visit(func(f *pflag.Flag) {
		names = append(names, "--"+f.Name)
		values[f.Name] = f.Value.String()
	})
	return names, values
}

// shortFlags maps each shorthand of the command's flags, inherited ones
// included, to its long name.
func shortFlags(cmd *cobra.Command) map[string]string {
	aliases := map[string]string{}
	cmd.Flags().VisitAll(func(f *pflag.Flag) {
		if f.Shorthand != "" {
			aliases[f.Shorthand] = f.Name
		}
	})
	return aliases
}
