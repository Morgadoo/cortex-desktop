#!/bin/sh
# Runs the OpenSpec CLI at the version this repository is set up for, with its usage
# statistics and update check turned off (Cortex has no telemetry; neither do its tools).
# Tasks seed node_modules but cannot reach the npm registry. Only a fresh checkout
# without development dependencies needs the npx fallback.
#
#   scripts/openspec.sh list
#   scripts/openspec.sh validate --all --strict
set -eu
OPENSPEC_VERSION=2.4.1
export OPENSPEC_TELEMETRY=0 DO_NOT_TRACK=1 OPENSPEC_NO_UPDATE_CHECK=1
cli="$(dirname "$0")/../node_modules/.bin/openspec"
if [ -x "$cli" ]; then
    exec "$cli" "$@"
fi
exec npx --yes "@fission-ai/openspec@${OPENSPEC_VERSION}" "$@"
