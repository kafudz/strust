# Maintainer: kafudz
pkgname=strust
pkgver=0.2.0
pkgrel=1
# Pinned source commit (bump together with pkgver/pkgrel on release).
_commit=ef36c384b834194704fca4a0cd444a6125d2ad04
pkgdesc='Small, memory-safe terminal emulator in Rust, ported from suckless st'
arch=('x86_64' 'aarch64')
url='https://github.com/kafudz/strust'
license=('MIT')
conflicts=('st-rs')
replaces=('st-rs')
depends=('gcc-libs' 'glibc' 'libxkbcommon' 'wayland' 'libx11' 'libxcb' 'ttf-dejavu')
makedepends=('cargo' 'git' 'ncurses')
optdepends=('ttf-jetbrains-mono-nerd: default primary font (JetBrainsMono Nerd Font Mono)'
            'fontconfig: resolve font names given to -f'
            'noto-fonts-emoji: color emoji glyph coverage'
            'noto-fonts-cjk: full Pan-CJK fallback glyph coverage (about 299 MiB installed)'
            'adobe-source-han-sans-cn-fonts: Simplified Chinese fallback glyphs'
            'adobe-source-han-sans-jp-fonts: Japanese fallback glyphs'
            'adobe-source-han-sans-kr-fonts: Korean fallback glyphs'
            'adobe-source-han-sans-tw-fonts: Traditional Chinese (Taiwan) fallback glyphs'
            'adobe-source-han-sans-hk-fonts: Traditional Chinese (Hong Kong) fallback glyphs'
            'wqy-microhei: compact Chinese outline fallback')
source=("$pkgname::git+$url.git#commit=$_commit")
# VCS sources cannot carry a sha256sums entry; integrity comes from the
# pinned _commit above (bump it together with pkgver/pkgrel on release).
sha256sums=('SKIP')

prepare() {
  cd "$pkgname"
  export RUSTUP_TOOLCHAIN=stable
  cargo fetch --target "$(rustc -vV | sed -n 's/host: //p')"
}

build() {
  cd "$pkgname"
  export RUSTUP_TOOLCHAIN=stable
  export CARGO_TARGET_DIR=target
  cargo build --frozen --release
}

check() {
  cd "$pkgname"
  export RUSTUP_TOOLCHAIN=stable
  export CARGO_TARGET_DIR=target
  cargo test --frozen --release
}

package() {
  cd "$pkgname"
  install -Dm755 "target/release/strust" "$pkgdir/usr/bin/strust"

  # terminfo entries (strust, strust-256color)
  install -dm755 "$pkgdir/usr/share/terminfo"
  tic -sx -o "$pkgdir/usr/share/terminfo" strust.info

  install -Dm644 LICENSE "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
  install -Dm644 README.md "$pkgdir/usr/share/doc/$pkgname/README.md"

  # Desktop entry and icon so application launchers detect strust.
  install -Dm644 strust.desktop "$pkgdir/usr/share/applications/strust.desktop"
  install -Dm644 icons/strust.svg "$pkgdir/usr/share/icons/hicolor/scalable/apps/strust.svg"
}
