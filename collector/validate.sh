#!/bin/sh
# Validate every documented config combination with `otelcol-contrib validate`.
#
#   OTELCOL=/path/to/otelcol-contrib collector/validate.sh
#
# Defaults to `otelcol-contrib` on PATH. The configs target v0.167.0. The
# script downloads nothing; CI must provide the binary.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
bin=${OTELCOL:-otelcol-contrib}
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT

# Placeholder environment: validation needs non-empty endpoints but never
# connects, so these are not real upstreams or credentials.
export UPSTREAM_A_ENDPOINT=http://127.0.0.1:1
export UPSTREAM_B_ENDPOINT=http://127.0.0.1:2
export UPSTREAM_A_AUTHORIZATION=placeholder
export UPSTREAM_B_AUTHORIZATION=placeholder
export FORWARDER_STATE_DIR="$scratch/forwarder"
export INGEST_STATE_DIR="$scratch/ingest"
export FORWARDER_ARCHIVE_DIR="$scratch/archive"

"$bin" --version
failed=0
unset_vars=""

check() { # expect(ok|fail) files...
  expect=$1
  shift
  args=""
  for f in "$@"; do args="$args --config $here/$f"; done
  # shellcheck disable=SC2086 # word splitting of $args is intended
  unsets=""
  for v in $unset_vars; do unsets="$unsets -u $v"; done
  # shellcheck disable=SC2086
  if env $unsets "$bin" validate $args >"$scratch/out" 2>&1; then got=ok; else got=fail; fi
  if [ "$got" = "$expect" ]; then
    echo "ok   ($expect) $*"
  else
    echo "FAIL (want $expect, got $got) $*"
    cat "$scratch/out"
    failed=1
  fi
}

check ok forwarder.yaml
check ok forwarder.yaml redaction.yaml
check ok forwarder.yaml spanmetrics.yaml
check ok forwarder.yaml archive.yaml
check ok forwarder.yaml redaction.yaml spanmetrics.yaml archive.yaml
check ok forwarder.yaml redaction.yaml ingest.yaml
check ok forwarder.yaml redaction.yaml ingest.yaml spanmetrics.yaml archive.yaml
check ok forwarder.yaml upstream-a-auth.yaml
check ok forwarder.yaml upstream-b.yaml
check ok forwarder.yaml upstream-a-auth.yaml upstream-b.yaml
check ok forwarder.yaml upstream-a-auth.yaml upstream-b.yaml redaction.yaml spanmetrics.yaml archive.yaml
check ok forwarder.yaml upstream-a-auth.yaml upstream-b.yaml redaction.yaml ingest.yaml spanmetrics.yaml archive.yaml
# One upstream, no auth: only UPSTREAM_A_ENDPOINT is set.
unset_vars="UPSTREAM_B_ENDPOINT UPSTREAM_A_AUTHORIZATION UPSTREAM_B_AUTHORIZATION"
check ok forwarder.yaml
check ok forwarder.yaml redaction.yaml ingest.yaml
check ok forwarder.yaml redaction.yaml ingest.yaml spanmetrics.yaml archive.yaml
# upstream-b.yaml without UPSTREAM_B_ENDPOINT must fail.
check fail forwarder.yaml upstream-b.yaml
unset_vars=""
# ingest.yaml must refuse to run without redaction.
check fail forwarder.yaml ingest.yaml

exit "$failed"
