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
#   OMOIKANE_INSECURE_SKIP_SIGNATURE=1  install even when the release signature can't be checked (no
#                          OpenSSL 3 and no Node here). Not recommended: only the unsigned checksum is left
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

# SHA256SUMS comes from the same place as the package, so first its Ed25519 signature has to prove it is
# Omoikane's (the same key `omoi upgrade` checks); then the package's checksum is read from that same
# file. It is checked with OpenSSL 3 or, without it (macOS ships LibreSSL), with Node. With neither,
# nothing is installed unless OMOIKANE_INSECURE_SKIP_SIGNATURE=1 says so explicitly.
key_b64="MCowBQYDK2VwAyEAN58YHBFelYt4PAxtPJ+qmBYzq9702MN8Nh1KsBpqCbk="
openssl=""
for c in openssl /opt/homebrew/opt/openssl@3/bin/openssl /usr/local/opt/openssl@3/bin/openssl; do
  if command -v "$c" >/dev/null 2>&1 && "$c" version 2>/dev/null | grep -q '^OpenSSL [3-9]'; then
    openssl="$c"
    break
  fi
done
verified=""
if [ -n "$openssl" ] || command -v node >/dev/null 2>&1; then
  if ! curl -fsSL "$base/SHA256SUMS.sig" -o "$tmp/SHA256SUMS.sig"; then
    echo "omoikane: the release has no signature (SHA256SUMS.sig); nothing was installed." >&2
    exit 1
  fi
  if [ -n "$openssl" ]; then
    printf -- '-----BEGIN PUBLIC KEY-----\n%s\n-----END PUBLIC KEY-----\n' "$key_b64" > "$tmp/omoikane.pem"
    "$openssl" pkeyutl -verify -pubin -inkey "$tmp/omoikane.pem" -rawin -in "$tmp/SHA256SUMS" -sigfile "$tmp/SHA256SUMS.sig" >/dev/null 2>&1 && verified=1
  else
    node -e 'const c=require("crypto"),f=require("fs");const k=c.createPublicKey({key:Buffer.from(process.argv[1],"base64"),format:"der",type:"spki"});process.exit(c.verify(null,f.readFileSync(process.argv[2]),k,f.readFileSync(process.argv[3]))?0:1)' \
      "$key_b64" "$tmp/SHA256SUMS" "$tmp/SHA256SUMS.sig" >/dev/null 2>&1 && verified=1
  fi
  if [ -z "$verified" ]; then
    echo "omoikane: the release signature doesn't match Omoikane's key; nothing was installed." >&2
    exit 1
  fi
elif [ "${OMOIKANE_INSECURE_SKIP_SIGNATURE:-}" = "1" ]; then
  echo "omoikane: WARNING: OMOIKANE_INSECURE_SKIP_SIGNATURE=1: the release signature was NOT checked; only the SHA-256 from an unsigned SHA256SUMS protects this install." >&2
else
  echo "omoikane: can't check the release signature here: it needs OpenSSL 3 or Node, and neither was found. Nothing was installed." >&2
  echo "          Install one of them (macOS: brew install openssl@3) and run this again, or build it with: cargo install omoikane" >&2
  echo "          To install without the signature check anyway, at your own risk: OMOIKANE_INSECURE_SKIP_SIGNATURE=1" >&2
  exit 1
fi

# The checksum, from the SHA256SUMS whose signature was just checked.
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
