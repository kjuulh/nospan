package nospan

import (
	"io"
	"net/http"
)

// spoolTransport is the http.RoundTripper behind the OTLP exporters when a
// spool is set (spec/spool.md). Without next it writes every request body
// to the spool. With next (an endpoint is set too) it sends the request and
// spools the body only on a network error, 429 or 5xx. A spooled batch is
// answered with 200, so the exporter does not retry and the spool never
// holds a batch twice.
type spoolTransport struct {
	spool  *spool
	signal signal
	next   http.RoundTripper
}

func (t *spoolTransport) RoundTrip(req *http.Request) (*http.Response, error) {
	body, err := readBody(req)
	if err != nil {
		return nil, err
	}
	if t.next == nil {
		return t.store(req, body, http.StatusInsufficientStorage), nil
	}
	return t.spill(req, body)
}

// spill sends the request; a failed send goes to the spool. A full spool
// hands the exporter the original failure.
func (t *spoolTransport) spill(req *http.Request, body []byte) (*http.Response, error) {
	resp, err := t.next.RoundTrip(withBody(req, body))
	if !failed(resp, err) || !t.stored(req, body) {
		return resp, err
	}
	discard(resp)
	return reply(req, http.StatusOK), nil
}

// store answers 200 when body is spooled, else full (507 is not retried).
func (t *spoolTransport) store(req *http.Request, body []byte, full int) *http.Response {
	if t.stored(req, body) {
		return reply(req, http.StatusOK)
	}
	return reply(req, full)
}

func (t *spoolTransport) stored(req *http.Request, body []byte) bool {
	raw, err := decoded(req.Header.Get("Content-Encoding"), body)
	if err != nil {
		t.spool.dropped.Add(1)
		return false
	}
	return t.spool.store(t.signal, raw) == nil
}

// failed is a network error, 429 or 5xx: worth replaying later.
func failed(resp *http.Response, err error) bool {
	return err != nil || resp.StatusCode == http.StatusTooManyRequests || resp.StatusCode >= 500
}

func discard(resp *http.Response) {
	if resp != nil {
		_, _ = io.Copy(io.Discard, resp.Body)
		_ = resp.Body.Close()
	}
}
