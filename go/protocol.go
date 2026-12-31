package nospan

import "strings"

// grpcProtocol reports whether sig's direct export uses OTLP/gRPC:
// OTEL_EXPORTER_OTLP_<SIGNAL>_PROTOCOL, else OTEL_EXPORTER_OTLP_PROTOCOL.
// Anything but grpc means OTLP/HTTP protobuf, and so does a build with the
// nospan_nogrpc tag.
func grpcProtocol(env lookupFunc, sig signal) bool {
	protocol := first(env, "OTEL_EXPORTER_OTLP_"+sig.upper+"_PROTOCOL", "OTEL_EXPORTER_OTLP_PROTOCOL")
	return grpcBuilt && strings.EqualFold(protocol, "grpc")
}
