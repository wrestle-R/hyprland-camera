#!/usr/bin/env bash
set -euo pipefail

output_dir=$(realpath "$1")
mkdir -p "$output_dir"
version=$(jq -er .version src-tauri/tauri.conf.json)
plugin_dir=$(pkg-config --variable=pluginsdir gstreamer-1.0)
staged_plugins=$(mktemp -d)
trap 'rm -rf "$staged_plugins"' EXIT

# linuxdeploy bundles every plugin in this directory. Stage the plugins
# Camera uses so runner preinstalls do not become runtime dependencies.
for plugin in app coreelements jpeg playback typefindfunctions video4linux2; do
  cp "$plugin_dir/libgst$plugin.so" "$staged_plugins/"
done
# GStreamer 1.20 uses videoconvert. Newer versions ship videoconvertscale.
cp "$plugin_dir"/libgstvideoconvert*.so "$staged_plugins/"

GSTREAMER_PLUGINS_DIR="$staged_plugins" npx --yes --package @tauri-apps/cli@2.13.0 \
  tauri build --ci --bundles appimage -- --locked
install -m755 "src-tauri/target/release/bundle/appimage/Camera_${version}_amd64.AppImage" \
  "$output_dir/hyprland-camera-${version}-x86_64.AppImage"
