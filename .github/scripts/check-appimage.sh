#!/usr/bin/env bash
set -euo pipefail

appimage=$(realpath "$1")
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
cd "$scratch"
"$appimage" --appimage-extract > /dev/null
appdir="$scratch/squashfs-root"

# Check discovery with the bundled scanner and plugins, using a fresh cache.
(
  export LD_LIBRARY_PATH="$appdir/usr/lib"
  export GST_PLUGIN_SYSTEM_PATH_1_0="$appdir/usr/lib/gstreamer-1.0"
  export GST_PLUGIN_PATH_1_0=
  export GST_PLUGIN_SCANNER_1_0="$appdir/usr/lib/gstreamer1.0/gstreamer-1.0/gst-plugin-scanner"
  export GST_REGISTRY="$scratch/registry.bin"
  test -f "$LD_LIBRARY_PATH/libgstreamer-1.0.so.0"
  test -x "$GST_PLUGIN_SCANNER_1_0"
  for element in v4l2src decodebin videoconvert jpegenc jpegdec appsink; do
    gst-inspect-1.0 "$element" > /dev/null
  done
)

# Use AppRun so the environment matches a desktop launch without needing FUSE.
export GDK_BACKEND=x11 WEBKIT_DISABLE_DMABUF_RENDERER=1
timeout 30s xvfb-run -a bash -euc '
  "$1" > camera.log 2>&1 &
  app_pid=$!
  trap "kill $app_pid 2>/dev/null || true; wait $app_pid 2>/dev/null || true" EXIT
  for attempt in {1..40}; do
    kill -0 "$app_pid" 2>/dev/null || break
    if xdotool search --onlyvisible --name "^Camera$" > /dev/null 2>&1; then
      echo "Camera opened from the AppImage."
      exit 0
    fi
    sleep .4
  done
  cat camera.log
  exit 1
' bash "$appdir/AppRun"
