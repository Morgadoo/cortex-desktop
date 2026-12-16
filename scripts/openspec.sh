#!/bin/sh
# Runs the OpenSpec CLI at the version this repository is set up for, with its usage
# statistics and update check turned off (Cortex has no telemetry; neither do its tools).
# The CLI is not a dev dependency because its dependency tree brings in packages with
# open security advisories; npx fetches it on first use and caches it.
#
#   scripts/openspec.sh list
#   scripts/openspec.sh validate --all --strict
set -eu
OPENSPEC_VERSION=2.4.1
export OPENSPEC_TELEMETRY=0 DO_NOT_TRACK=1 OPENSPEC_NO_UPDATE_CHECK=1
exec npx --yes "@fission-ai/openspec@${OPENSPEC_VERSION}" "$@"
