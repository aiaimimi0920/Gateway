#!/usr/bin/env bash
# Collect host memory and filesystem headroom while running the unmodified suite.
set -euo pipefail

jobs=${1:?build job count required}
[[ "$jobs" =~ ^[123]$ ]]
samples=$(mktemp "${RUNNER_TEMP:?}/gateway-nextest-jobs-${jobs}.XXXXXXXX")

sample() {
    local mem disk
    mem=$(awk '$1 == "MemAvailable:" { print $2 }' /proc/meminfo)
    disk=$(df -Pk "$GITHUB_WORKSPACE" | awk 'END { print $4 }')
    printf '%s %s\n' "$mem" "$disk" >> "$samples"
}

report() {
    local status=$?
    trap - EXIT
    kill "$sampler" 2>/dev/null || true
    wait "$sampler" 2>/dev/null || true
    sample
    {
        printf '\n### Linux Nextest — %s build jobs\n\n' "$jobs"
        printf -- '- Wall seconds: %s\n- Exit code: %s\n' "$SECONDS" "$status"
        awk 'NR == 1 { mem = $1; disk = $2 }
             $1 < mem { mem = $1 } $2 < disk { disk = $2 }
             END { printf "- Minimum host MemAvailable: %.2f GiB\n- Minimum workspace free disk: %.2f GiB\n", mem / 1048576, disk / 1048576 }' "$samples"
    } | tee -a "${GITHUB_STEP_SUMMARY:?}"
    exit "$status"
}

sample
(while true; do sleep 5; sample; done) &
sampler=$!
trap report EXIT
SECONDS=0
CARGO_BUILD_JOBS="$jobs" /usr/bin/time -v cargo nextest run --locked --workspace --profile ci --no-tests=fail
