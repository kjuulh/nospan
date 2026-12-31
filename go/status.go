package nospan

// Enabled reports whether any telemetry is being exported or spooled.
func (t *Telemetry) Enabled() bool {
	return t.st != nil
}

// Dropped is the number of export batches lost because the spool was full
// (64 MiB or 10,000 files) or could not be written.
func (t *Telemetry) Dropped() int64 {
	if t.st == nil || t.st.pipes.spool == nil {
		return 0
	}
	return t.st.pipes.spool.dropped.Load()
}

// ExportErrors is the number of errors the OpenTelemetry SDK reported
// while telemetry was on: failed exports, a full spool, an unreachable
// endpoint. They are not printed unless OTEL_LOG_LEVEL=debug.
func (t *Telemetry) ExportErrors() int64 {
	if t.st == nil {
		return 0
	}
	return t.st.errors.count.Load()
}
