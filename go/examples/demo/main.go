// Command demo is a minimal instrumented CLI that exits with -exit.
//
//	OTEL_EXPORTER_OTLP_ENDPOINT=http://127.0.0.1:4318 go run ./examples/demo -exit 3
package main

import (
	"context"
	"flag"
	"os"

	"go.kjuulh.io/nospan"
)

func main() {
	_, tel := nospan.Start(context.Background(), nospan.WithService("demo-go", "0.1.0"))
	defer tel.Recover()
	exit := flag.Int("exit", 0, "exit code")
	flag.Parse()
	tel.Flags(flag.CommandLine)
	os.Exit(tel.Finish(*exit))
}
