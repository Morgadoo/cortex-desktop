#!/usr/bin/env bash
# What the Linux release build needs on its runner, ubuntu-22.04 (release.yml). CI runs it too
# (release-deps.yml), so a package that runner lacks shows on the pull request that names it.
set -euo pipefail

# Speech recognition builds Vulkan code, and Ubuntu 22.04 has no `glslc` package and Vulkan headers
# too old for it. Both come from LunarG's SDK, pinned by version and by the SHA-256 LunarG publishes.
# The Vulkan loader the app links stays Ubuntu's, so the packages ask nothing newer of a system.
# To move to another: https://sdk.lunarg.com/sdk/sha/<version>/linux/vulkansdk-linux-x86_64-<version>.tar.xz.txt
sdk=1.4.313.0
sha256=4e957b66ade85eeaee95932aa7e3b45aea64db373c58a5eaefc8228cc71445c2

sudo=$([ "$(id -u)" = 0 ] || echo sudo)
$sudo apt-get update
$sudo apt-get install -y --no-install-recommends \
  build-essential pkg-config cmake libssl-dev \
  libvulkan-dev libwebkit2gtk-4.1-dev libjavascriptcoregtk-4.1-dev libgtk-3-dev libsoup-3.0-dev \
  libayatana-appindicator3-dev librsvg2-dev libdbus-1-dev libxdo-dev

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
curl -fsSL --retry 3 -o "$work/sdk.tar.xz" "https://sdk.lunarg.com/sdk/download/$sdk/linux/vulkansdk-linux-x86_64-$sdk.tar.xz"
echo "$sha256  $work/sdk.tar.xz" | sha256sum -c -
tar -xJf "$work/sdk.tar.xz" -C "$work" "$sdk/x86_64/bin/glslc" "$sdk/x86_64/include/vulkan" "$sdk/x86_64/include/vk_video"
$sudo install -m 755 "$work/$sdk/x86_64/bin/glslc" /usr/local/bin/glslc
# /usr/local/include is searched before the system's headers.
$sudo cp -r --no-preserve=ownership "$work/$sdk/x86_64/include/vulkan" "$work/$sdk/x86_64/include/vk_video" /usr/local/include/
glslc --version
