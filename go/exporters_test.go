package nospan

import (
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
	s := settings{flushTimeout: time.Second}
	got := newGRPCOptions(fakeOption("timeout"), retry).build(s, dest{url: "http://a"}, signalTraces, nil)
	if !slices.Equal(got, []string{"timeout", "retry"}) {
		t.Errorf("gRPC options %v", got)
	}
	endpoint := func(url string) string { return "endpoint " + url }
	http := newOptions(endpoint, fakeOption("timeout"), nil, retry).build(s, dest{url: "http://a"}, signalTraces, nil)
	if !slices.Equal(http, []string{"timeout", "retry", "endpoint http://a"}) {
		t.Errorf("HTTP options %v", http)
	}
}
