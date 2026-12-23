# Maintainer: WMDE <https://wmde.fun>
#
# Builds our own Lin-WMDE/wmde-calc (branch wmde). No upstream: written here and never merged
# from anywhere.
#
# Arithmetic is libqalculate's, linked in through a C++ bridge (src/engine/).
pkgname=wmde-calc
pkgver=0.1.0
pkgrel=1
pkgdesc="WMDE calculator - arithmetic, percentages, memory and history"
arch=('x86_64')
url="https://wmde.fun"
license=('GPL-3.0-only')
# runtime: wayland client (libcosmic winit/wayland). Vulkan is reached through dlopen,
# so makepkg cannot see it in ldd - the loader and a driver come from wmde-desktop.
# noto-fonts: the toolkit embeds no fonts, the interface is drawn with Noto Sans.
depends=('glibc' 'gcc-libs' 'noto-fonts' 'wayland' 'libqalculate')
optdepends=('wmde-icons-base: WMDE icon theme')
makedepends=('rust' 'cargo' 'just' 'git' 'wayland' 'clang' 'lld' 'pkgconf' 'gcc')
# makepkg's LTO flags make GCC emit objects lld cannot read, and the bridge would not link.
options=('!lto')
source=("$pkgname::git+https://github.com/Lin-WMDE/wmde-calc.git#branch=wmde")
sha256sums=('SKIP')

pkgver() {
  cd "$srcdir/$pkgname"
  # WMDE version: <COSMIC major.minor>.<WMDE release>.<commits since the nearest tag>.g<short>.
  local desc
  desc=$(git describe --long --tags --match 'pre-*' --abbrev=7 2>/dev/null || true)
  if [ -n "$desc" ]; then
    printf '1.12.4.%s.g%s' "$(printf '%s' "$desc" | sed -E 's/.*-([0-9]+)-g[0-9a-f]+$/\1/')" "$(git rev-parse --short=7 HEAD)"
  else
    printf '1.12.4.%s.g%s' "$(git rev-list --count HEAD)" "$(git rev-parse --short=7 HEAD)"
  fi
}

build() {
  cd "$srcdir/$pkgname"
  # x86-64-v3 (AVX2/BMI2) baseline for the WMDE repo; runs on Haswell+ (and the VM).
  export RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }-C target-cpu=x86-64-v3"
  just build-release
}

check() {
  cd "$srcdir/$pkgname"
  # The arithmetic and what every key does need no display.
  just test
}

package() {
  cd "$srcdir/$pkgname"
  # installs /usr/bin/wmde-calc, the desktop entry and its hicolor icon.
  just rootdir="$pkgdir" prefix=/usr install
  install -Dm644 LICENSE "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
}
