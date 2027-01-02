#!/usr/bin/env bash
# Check what whisper-rs-sys actually passed to CMake, including cached builds.
set -eu
shopt -s globstar nullglob
# The nested Vulkan shader generator is a build tool, not the bundled CPU engine.
caches=("$1"/build/whisper-rs-sys*/**/out/build/CMakeCache.txt)
if (( ! ${#caches[@]} )); then
    echo "Missing whisper-rs-sys CMake cache under $1" >&2
    exit 1
fi
for cache in "${caches[@]}"; do
    for option in NATIVE SSE42 AVX AVX2 BMI2 FMA F16C AVX512; do
        if ! grep -qx "GGML_$option:BOOL=OFF" "$cache"; then
            echo "Expected GGML_$option=OFF in $cache" >&2
            exit 1
        fi
    done
done
