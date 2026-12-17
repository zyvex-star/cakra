#!/bin/sh
# Cakra installer (Linux, macOS, Termux)
#   curl -fsSL https://raw.githubusercontent.com/zyvex-star/cakra/main/install.sh | sh
# Opsi lewat environment variable:
#   CAKRA_VERSION=0.1.0       versi tertentu (default: terbaru)
#   CAKRA_INSTALL_DIR=...     folder tujuan (default: ~/.local/bin)
#   CAKRA_REPO=owner/repo     repo GitHub (default: zyvex-star/cakra)
#   CAKRA_DOWNLOAD_BASE=URL   mirror/uji lokal (berisi arsip + SHA256SUMS)
set -eu

REPO="${CAKRA_REPO:-zyvex-star/cakra}"
VERSION="${CAKRA_VERSION:-latest}"
INSTALL_DIR="${CAKRA_INSTALL_DIR:-$HOME/.local/bin}"

say() { printf '%s\n' "$*"; }
err() { printf 'error: %s\n' "$*" >&2; exit 1; }
have() { command -v "$1" >/dev/null 2>&1; }

os="$(uname -s)"
arch="$(uname -m)"
case "$os" in
  Linux)
    case "$arch" in
      x86_64 | amd64) target="x86_64-unknown-linux-musl" ;;
      aarch64 | arm64) target="aarch64-unknown-linux-musl" ;;
      *) err "arsitektur Linux '$arch' belum didukung" ;;
    esac
    ;;
  Darwin)
    case "$arch" in
      x86_64) target="x86_64-apple-darwin" ;;
      arm64 | aarch64) target="aarch64-apple-darwin" ;;
      *) err "arsitektur macOS '$arch' belum didukung" ;;
    esac
    ;;
  MINGW* | MSYS* | CYGWIN*)
    err "di Windows pakai PowerShell:  irm https://raw.githubusercontent.com/$REPO/main/install.ps1 | iex"
    ;;
  *) err "OS '$os' belum didukung" ;;
esac

if [ -n "${CAKRA_DOWNLOAD_BASE:-}" ]; then
  base="$CAKRA_DOWNLOAD_BASE"
elif [ "$VERSION" = "latest" ]; then
  base="https://github.com/$REPO/releases/latest/download"
else
  base="https://github.com/$REPO/releases/download/v${VERSION#v}"
fi

asset="cakra-$target.tar.gz"

download() { # url dest
  if have curl; then
    curl -fsSL "$1" -o "$2"
  elif have wget; then
    wget -q "$1" -O "$2"
  else
    err "butuh curl atau wget"
  fi
}

tmp="$(mktemp -d 2>/dev/null || mktemp -d -t cakra)"
trap 'rm -rf "$tmp"' EXIT INT TERM

# Unduh + verifikasi + ekstrak binary siap pakai. Return 1 bila aset tidak ada.
fetch_prebuilt() {
  say "› mengunduh $asset ($VERSION)"
  download "$base/$asset" "$tmp/$asset" || return 1

  if download "$base/SHA256SUMS" "$tmp/SHA256SUMS" 2>/dev/null; then
    want="$(grep " $asset\$" "$tmp/SHA256SUMS" | awk '{print $1}' | head -n 1)"
    [ -n "$want" ] || err "checksum untuk $asset tidak ada di SHA256SUMS"
    if have sha256sum; then
      got="$(sha256sum "$tmp/$asset" | awk '{print $1}')"
    elif have shasum; then
      got="$(shasum -a 256 "$tmp/$asset" | awk '{print $1}')"
    else
      got=""
      say "! sha256sum/shasum tidak ada, verifikasi dilewati"
    fi
    if [ -n "$got" ] && [ "$got" != "$want" ]; then
      err "checksum tidak cocok (diharapkan $want, didapat $got)"
    fi
    if [ -n "$got" ]; then say "✓ checksum cocok"; fi
  else
    say "! SHA256SUMS tidak tersedia, verifikasi dilewati"
  fi

  tar -xzf "$tmp/$asset" -C "$tmp"
  [ -f "$tmp/cakra" ] || err "arsip tidak berisi binary 'cakra'"
}

# Cadangan: bangun dari source (butuh Rust/cargo). Hasil: $tmp/cakra
build_from_source() {
  have cargo || return 1
  say "! binary siap pakai untuk $target tidak ada di rilis; membangun dari source (beberapa menit)…"
  if [ "$VERSION" = "latest" ]; then ref=""; else ref="--tag v${VERSION#v}"; fi
  # shellcheck disable=SC2086
  cargo install --locked --git "https://github.com/$REPO" $ref --root "$tmp/cargo" cakra || return 1
  cp "$tmp/cargo/bin/cakra" "$tmp/cakra"
}

if ! fetch_prebuilt; then
  build_from_source || err "gagal mengunduh $base/$asset
  Cek versi/koneksi, atau lihat rilis: https://github.com/$REPO/releases
  Alternatif:  npm install -g cakra-cli   |   pipx install cakra-cli   |   pasang Rust lalu jalankan installer ini lagi"
fi

mkdir -p "$INSTALL_DIR"
if have install; then
  install -m 755 "$tmp/cakra" "$INSTALL_DIR/cakra"
else
  cp "$tmp/cakra" "$INSTALL_DIR/cakra" && chmod 755 "$INSTALL_DIR/cakra"
fi
say "✓ terpasang: $INSTALL_DIR/cakra"

# peringatan PATH
case ":$PATH:" in
  *":$INSTALL_DIR:"*) ;;
  *)
    say ""
    say "! $INSTALL_DIR belum ada di PATH. Tambahkan:"
    say "    echo 'export PATH=\"$INSTALL_DIR:\$PATH\"' >> ~/.bashrc   # atau ~/.zshrc"
    ;;
esac

# cek Python (dibutuhkan agent)
py=""
for c in python3 python; do
  if have "$c" && "$c" -c 'import sys; sys.exit(0 if sys.version_info >= (3, 9) else 1)' 2>/dev/null; then
    py="$c"
    break
  fi
done
if [ -z "$py" ]; then
  say ""
  say "! Python 3.9+ tidak ditemukan (dibutuhkan Cakra). Pasang:"
  say "    macOS:   brew install python"
  say "    Debian:  sudo apt install python3"
  say "    Termux:  pkg install python git"
fi

say ""
say "Selesai. Jalankan:  cakra        (cek instalasi: cakra doctor)"
