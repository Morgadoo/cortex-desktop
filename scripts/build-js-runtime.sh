#!/usr/bin/env bash
#
# Builds the interpreter that runs the tools Cortex's assistant writes (a WebAssembly component
# with the Boa JavaScript engine) and copies it to src-tauri/crates/cortex-sandbox/wasm/js-runtime.wasm,
# which the app embeds. Run it after changing the js-runtime crate or wasm/wit/ next to it.
#
# The same sources give the same bytes on any computer: the compiler is named here, not taken from
# the computer, and the messages of a failure name no folder of it. Needs, with rustup:
#   rustup toolchain install 1.99.0 --profile minimal --target wasm32-wasip2

set -euo pipefail

RUST=1.99.0
root=$(cd "$(dirname "$0")/.." && pwd)
wasm="$root/src-tauri/crates/cortex-sandbox/wasm"
crate="$wasm/js-runtime"

rustc=$(rustup which --toolchain "$RUST" rustc)
commit=$("$rustc" -vV | sed -n 's/^commit-hash: //p')
# The standard library's sources, when they are installed, take the name they have without them.
folders=(
  "$root=/cortex"
  "${CARGO_HOME:-$HOME/.cargo}=/cargo"
  "$("$rustc" --print sysroot)/lib/rustlib/src/rust=/rustc/$commit"
)
# Cargo takes this in place of any RUSTFLAGS of the computer. Its separator is a byte that no path has.
flags=$(printf -- '--remap-path-prefix=%s\x1f' "${folders[@]}")
export CARGO_ENCODED_RUSTFLAGS=${flags%$'\x1f'} RUSTUP_TOOLCHAIN=$RUST

cargo build --locked --release --target wasm32-wasip2 --target-dir "$crate/target" --manifest-path "$crate/Cargo.toml"
cp "$crate/target/wasm32-wasip2/release/js_runtime.wasm" "$wasm/js-runtime.wasm"
sha256sum "$wasm/js-runtime.wasm"
python3 -B "$root/scripts/test_private_paths.py"
