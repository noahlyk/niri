# Maintainer: noahlyk <noahlykins@gmail.com>
# noahlyk's niri: upstream releases plus a few patches (see README). Build from this checkout:
#   makepkg-atomic -si        (or: makepkg -si)
pkgname=niri-noahlyk
pkgver=26.04
pkgrel=1
pkgdesc="niri scrollable-tiling Wayland compositor with noahlyk's patches"
arch=('x86_64')
url="https://github.com/noahlyk/niri"
license=('GPL-3.0-or-later')
depends=(cairo glib2 glibc libdisplay-info libgcc libinput libpipewire libxkbcommon mesa
         pango pixman seatd systemd-libs xdg-desktop-portal-impl)
makedepends=(clang git rust)
optdepends=('bash: for niri-session script'
            'xwayland-satellite: for running X11 apps in XWayland'
            'xdg-desktop-portal-gnome: required for screencasting'
            'xdg-desktop-portal-gtk: a suggested XDG desktop portal')
# A separate name, so a system update never swaps the stock niri back in.
provides=(niri wayland-compositor)
conflicts=(niri)
options=('!debug' '!lto')
install=niri-noahlyk.install
source=()
sha256sums=()

# From a git checkout: upstream tag, commits since it and the hash (26.04+4.g1a2b3c4, .dirty).
pkgver() {
    cd "$startdir"
    git rev-parse --git-dir >/dev/null 2>&1 || { echo "$pkgver"; return; }
    local version meta=() described rest count
    if described=$(git describe --tags --long --match 'v[0-9]*' 2>/dev/null); then
        rest="${described%-g*}"
        version="${rest%-*}"
        version="${version#v}"
        count="${rest##*-}"
        (( count > 0 )) && meta+=("$count.g${described##*-g}")
    else
        version="26.04"
        meta+=("g$(git rev-parse --short HEAD)")
    fi
    # Left out: PKGBUILD (makepkg writes the version into it) and the wiki images (Git LFS
    # files that look modified in a build copy, and are not part of the package).
    [ -n "$(git status --porcelain --untracked-files=no -- . ':(exclude)PKGBUILD' ':(exclude)docs/wiki/img')" ] \
        && meta+=(dirty)
    if (( ${#meta[@]} )); then
        local IFS=.
        version+="+${meta[*]}"
    fi
    echo "$version"
}

build() {
    cd "$startdir"
    # "noahlyk" in the version is how scripts tell this build from stock niri.
    export NIRI_BUILD_VERSION_STRING="$pkgver (noahlyk)"
    # Whole-program optimisation: slower to build, tighter hot paths. makepkg.conf's RUSTFLAGS
    # (for example target-cpu=native) apply on top.
    CARGO_PROFILE_RELEASE_LTO=fat CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 \
        cargo build --release --locked
    local shell
    for shell in bash fish zsh; do
        target/release/niri completions "$shell" > "target/$shell-completions"
    done
}

package() {
    cd "$startdir"
    install -Dm755 target/release/niri resources/niri-session -t "$pkgdir/usr/bin/"
    install -Dm644 resources/niri.service resources/niri-shutdown.target -t "$pkgdir/usr/lib/systemd/user/"
    install -Dm644 resources/niri.desktop -t "$pkgdir/usr/share/wayland-sessions/"
    install -Dm644 resources/niri-portals.conf -t "$pkgdir/usr/share/xdg-desktop-portal/"
    install -Dm644 resources/default-config.kdl README.md -t "$pkgdir/usr/share/doc/niri/"
    install -Dm644 target/bash-completions "$pkgdir/usr/share/bash-completion/completions/niri"
    install -Dm644 target/fish-completions "$pkgdir/usr/share/fish/vendor_completions.d/niri.fish"
    install -Dm644 target/zsh-completions "$pkgdir/usr/share/zsh/site-functions/_niri"
    install -Dm644 LICENSE NOTICE -t "$pkgdir/usr/share/licenses/$pkgname/"
}
