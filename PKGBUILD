pkgname=hyprland-camera
pkgver=0.1.2
pkgrel=1
pkgdesc='A small Tauri webcam app for Linux'
arch=('x86_64')
url='https://github.com/wrestle-R/hyprland-camera'
depends=('dbus' 'gst-plugins-base' 'gst-plugins-good' 'webkit2gtk-4.1' 'xdg-utils')
makedepends=('pkgconf' 'rust')
options=('!debug')

build() {
  # Build from the checkout containing this recipe. Embed the frontend so
  # the installed binary can run from any directory.
  cargo build --release --locked --features tauri/custom-protocol \
    --manifest-path "$startdir/src-tauri/Cargo.toml" \
    --target-dir "$srcdir/target"
}

package() {
  install -Dm755 "$srcdir/target/release/hyprland-camera" \
    "$pkgdir/usr/bin/hyprland-camera"
  install -Dm644 "$startdir/data/local.hyprland.camera.desktop" \
    "$pkgdir/usr/share/applications/local.hyprland.camera.desktop"
  install -Dm644 "$startdir/src-tauri/icons/icon.png" \
    "$pkgdir/usr/share/icons/hicolor/256x256/apps/local.hyprland.camera.png"
}
