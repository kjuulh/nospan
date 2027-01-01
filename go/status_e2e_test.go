package nospan

import (
	"context"
	"errors"
	"testing"
)

func TestFailRedactsEchoedArgumentValues(t *testing.T) {
	c := startCollector(t)
	_, tel := Start(context.Background(), WithService("demo", "1"))
	tel.st.argv = []string{"demo", "--client-secret-file", "/tmp/nospan-echoed-client-secret", "login"}
	tel.RecordInvocation([]string{"demo", "login"}, []string{"--client-secret-file"})
	tel.Fail(errors.New("login: read /tmp/nospan-echoed-client-secret: No such file or directory"))
	tel.Finish(1)

	spans := c.spans()
	if len(spans) != 1 {
		t.Fatalf("got %d spans", len(spans))
	}
	want := "login: read REDACTED: No such file or directory"
	if got := spans[0].Status.GetMessage(); got != want {
		t.Errorf("status: got %q, want %q", got, want)
	}
}
