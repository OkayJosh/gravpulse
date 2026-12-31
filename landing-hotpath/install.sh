#!/bin/sh
set -eu

REPO="${HOTPATH_RELEASE_REPO:-OkayJosh/hotpath-releases}"
INSTALL_DIR="${HOTPATH_INSTALL_DIR:-$HOME/.local/bin}"

OS="$(uname -s)"
ARCH="$(uname -m)"

case "$OS" in
  Linux)  OS_TAG="linux" ;;
  Darwin) OS_TAG="macos" ;;
  *)
    echo "Unsupported OS: $OS (download Windows binary from https://github.com/$REPO/releases/latest)" >&2
    exit 1
    ;;
esac

case "$ARCH" in
  x86_64|amd64)  ARCH_TAG="x86_64" ;;
  arm64|aarch64) ARCH_TAG="aarch64" ;;
  *)
    echo "Unsupported architecture: $ARCH" >&2
    exit 1
    ;;
esac

ASSET="hotpath-${OS_TAG}-${ARCH_TAG}"
URL="https://github.com/${REPO}/releases/latest/download/${ASSET}"

mkdir -p "$INSTALL_DIR"
TMP="${INSTALL_DIR}/hotpath.tmp.$$"

echo "Downloading ${ASSET} from ${REPO}..."
curl -fsSL "$URL" -o "$TMP"
chmod +x "$TMP"
mv -f "$TMP" "${INSTALL_DIR}/hotpath"

echo "Installed hotpath to ${INSTALL_DIR}/hotpath"
case ":${PATH}:" in
  *":${INSTALL_DIR}:"*) ;;
  *) echo "Add to PATH: export PATH=\"${INSTALL_DIR}:\$PATH\"" ;;
esac

"${INSTALL_DIR}/hotpath" --version
echo "Next: hotpath init && hotpath report --card"
