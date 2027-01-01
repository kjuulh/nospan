package nospan

import (
	"net/http"
	"slices"
	"testing"
	"time"
)

// fakeOption is an option builder whose option is its name.
func fakeOption(name string) func(time.Duration) string {
	return func(time.Duration) string { return name }
}

func TestOptionsWithoutEndpointLeaveItToTheEnv(t *testing.T) {
	retry := func(retryConfig) string { return "retry" }
	s := settings{flushTimeout: time.Second, env: envOf(nil)}
	connect := func() string { return "connect" }
	got := newGRPCOptions(fakeOption("timeout"), retry, connect).build(s, dest{url: "http://a"}, signalTraces, nil)
	if !slices.Equal(got, []string{"timeout", "retry", "connect"}) {
		t.Errorf("gRPC options %v", got)
	}
	endpoint := func(url string) string { return "endpoint " + url }
	client := func(*http.Client) string { return "client" }
	got = newOptions(endpoint, fakeOption("timeout"), client, retry).build(s, dest{url: "http://a"}, signalTraces, nil)
	if !slices.Equal(got, []string{"timeout", "retry", "endpoint http://a", "client"}) {
		t.Errorf("HTTP options %v", got)
	}
}
