#!/bin/sh
# Installs omoi on Linux or macOS and sets up Omoikane in Claude Code.
#   curl -fsSL https://raw.githubusercontent.com/marcmayol/omoikane/master/install.sh | sh
#
# Optional variables:
#   OMOIKANE_INSTALL_DIR   where the binary goes (default ~/.local/bin)
#   OMOIKANE_VERSION       a specific version, e.g. v0.1.0 (default: the latest)
#   OMOIKANE_NO_MODEL=1    don't download the light model (~150 MB; without it, search by words only). The meaning model (~450 MB) is never downloaded here: omoi fetches it by itself once the memory reaches 1,500 memories
#   OMOIKANE_NO_SETUP=1    don't touch Claude Code
#   OMOIKANE_NO_AUTO_UPDATE=1  don't turn on the automatic update (omoi's daily one and the plugin's)
set -eu

repo="marcmayol/omoikane"
dir="${OMOIKANE_INSTALL_DIR:-$HOME/.local/bin}"
if [ -n "${OMOIKANE_VERSION:-}" ]; then
  base="https://github.com/$repo/releases/download/$OMOIKANE_VERSION"
else
  base="https://github.com/$repo/releases/latest/download"
fi

case "$(uname -s)-$(uname -m)" in
  Linux-x86_64) target=x86_64-unknown-linux-gnu ;;
  Linux-aarch64 | Linux-arm64) target=aarch64-unknown-linux-gnu ;;
  Darwin-arm64) target=aarch64-apple-darwin ;;
  Darwin-x86_64) target=x86_64-apple-darwin ;;
  *)
    echo "omoikane: no prebuilt binary for $(uname -s) $(uname -m); build it with: cargo install omoikane" >&2
    exit 1
    ;;
esac

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
package="omoi-$target.tar.gz"
echo "Downloading $package..."
curl -fsSL "$base/$package" -o "$tmp/$package"
curl -fsSL "$base/SHA256SUMS" -o "$tmp/SHA256SUMS"

# The checksum must match before anything is installed.
expected="$(grep " $package\$" "$tmp/SHA256SUMS" | cut -d' ' -f1)"
if command -v sha256sum >/dev/null 2>&1; then
  real="$(sha256sum "$tmp/$package" | cut -d' ' -f1)"
else
  real="$(shasum -a 256 "$tmp/$package" | cut -d' ' -f1)"
fi
if [ -z "$expected" ] || [ "$expected" != "$real" ]; then
  echo "omoikane: the SHA-256 checksum of $package doesn't match; nothing was installed." >&2
  exit 1
fi

# The checksum only proves the download is whole: SHA256SUMS comes from the same place. Its Ed25519
# signature proves it is Omoikane's (the same key `omoi upgrade` checks). It needs OpenSSL 3; with
# LibreSSL (macOS) or no openssl, it says so and goes on with the checksum alone.
if command -v openssl >/dev/null 2>&1 && openssl version 2>/dev/null | grep -q '^OpenSSL [3-9]'; then
  curl -fsSL "$base/SHA256SUMS.sig" -o "$tmp/SHA256SUMS.sig"
  printf -- '-----BEGIN PUBLIC KEY-----\nMCowBQYDK2VwAyEAN58YHBFelYt4PAxtPJ+qmBYzq9702MN8Nh1KsBpqCbk=\n-----END PUBLIC KEY-----\n' > "$tmp/omoikane.pem"
  if ! openssl pkeyutl -verify -pubin -inkey "$tmp/omoikane.pem" -rawin -in "$tmp/SHA256SUMS" -sigfile "$tmp/SHA256SUMS.sig" >/dev/null 2>&1; then
    echo "omoikane: the release signature doesn't match Omoikane's key; nothing was installed." >&2
    exit 1
  fi
else
  echo "omoikane: no OpenSSL 3 here, so the release signature wasn't checked (the SHA-256 checksum was)." >&2
fi

tar -xzf "$tmp/$package" -C "$tmp"
mkdir -p "$dir"
mv "$tmp/omoi" "$dir/omoi"
chmod +x "$dir/omoi"
echo "Installed: $dir/omoi ($("$dir/omoi" --version))"
case ":$PATH:" in
  *":$dir:"*) ;;
  *)
    # macOS uses zsh by default, which doesn't read ~/.profile.
    case "$(uname -s)" in Darwin) rc="~/.zshrc" ;; *) rc="~/.profile" ;; esac
    echo "Note: $dir is not on your PATH. Add it (for example in $rc): export PATH=\"$dir:\$PATH\""
    echo "      Claude Code's plugin doesn't need it: it finds or installs its own copy." ;;
esac

if [ -z "${OMOIKANE_NO_MODEL:-}" ]; then
  "$dir/omoi" model install || echo "omoikane: couldn't install the model; try again with: omoi model install" >&2
fi
if [ -z "${OMOIKANE_NO_SETUP:-}" ]; then
  if [ -n "${OMOIKANE_NO_AUTO_UPDATE:-}" ]; then auto_update_flag="--no-auto-update"; else auto_update_flag=""; fi
  "$dir/omoi" setup claude --yes $auto_update_flag || echo "omoikane: Claude Code isn't set up yet; once you have it, run: omoi setup claude" >&2
fi
