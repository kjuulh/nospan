#!/bin/sh
# Extract /otelcol-contrib from the pinned image
# docker.io/otel/opentelemetry-collector-contrib:0.167.0 into a directory.
#
#   collector/fetch-otelcol.sh /tmp/otelcol   # then OTELCOL=/tmp/otelcol/otelcol-contrib
#
# The image is built FROM scratch: it holds the binary, CA certificates and a
# default config, and no shell, so a CI step can't run validate.sh inside it.
# This script pulls the single layer holding the binary from Docker Hub by its
# content digest and checks the sha256, so it gets exactly the pinned bytes.
# Needs curl, sha256sum and tar (all in the Debian images CI uses).
set -eu

out=${1:?usage: fetch-otelcol.sh <dir>}
repo=otel/opentelemetry-collector-contrib
# Image index of 0.167.0: sha256:f563e1c93442c64c14b6922c9ec92ef611b74af509987e17014e685d64f2b8d0
case $(uname -m) in
  x86_64) layer=sha256:e6bd874f73fdf4b0442b9b1cb7902c41021400d2431130e9b4a273640d8d49d6 ;;
  aarch64 | arm64) layer=sha256:00efbffeb04c2b580fb1b900bd25d68dc8172fe7d4f782a9365df4952efac8ee ;;
  *) echo "fetch-otelcol: no pinned layer for $(uname -m)" >&2; exit 1 ;;
esac

token=$(curl -fsS "https://auth.docker.io/token?service=registry.docker.io&scope=repository:$repo:pull" |
  sed -n 's/.*"token":"\([^"]*\)".*/\1/p')
mkdir -p "$out"
blob="$out/layer.tar.gz"
curl -fsSL -H "Authorization: Bearer $token" -o "$blob" \
  "https://registry-1.docker.io/v2/$repo/blobs/$layer"
echo "${layer#sha256:}  $blob" | sha256sum -c -
tar -xzf "$blob" -C "$out" otelcol-contrib
rm -f "$blob"
