#!/usr/bin/env bash
set -euo pipefail

REPO="nazq/aptx"
BINARY="aptx"

# Detect architecture
ARCH="$(uname -m)"
case "$ARCH" in
    x86_64|amd64) ASSET="aptx-amd64" ;;
    *) echo "Error: unsupported architecture: $ARCH" >&2; exit 1 ;;
esac

# Find latest release tag
TAG="$(curl -fsSL "https://api.github.com/repos/${REPO}/releases/latest" \
    | grep '"tag_name"' | cut -d'"' -f4)"

if [ -z "$TAG" ]; then
    echo "Error: could not determine latest release" >&2
    exit 1
fi

VERSION="${TAG#aptx-}"

# Download to temp
DL_DIR="$(mktemp -d)"
trap 'rm -rf "$DL_DIR"' EXIT

URL="https://github.com/${REPO}/releases/download/${TAG}/${ASSET}"
echo "Downloading aptx ${VERSION} for ${ARCH}..."
curl -fsSL -o "${DL_DIR}/${BINARY}" "$URL"
chmod +x "${DL_DIR}/${BINARY}"

# Verify it runs
if ! "${DL_DIR}/${BINARY}" --version >/dev/null 2>&1; then
    echo "Error: downloaded binary failed to execute" >&2
    echo "This is likely a libapt-pkg version mismatch." >&2
    echo "Try building from source instead: cargo install aptx-cli" >&2
    exit 1
fi

# Decide install location based on privileges
if [ "$(id -u)" -eq 0 ]; then
    # Running as root (e.g. curl ... | sudo bash)
    INSTALL_DIR="/usr/local/bin"
    mv "${DL_DIR}/${BINARY}" "${INSTALL_DIR}/${BINARY}"
    echo "Installed aptx ${VERSION} to ${INSTALL_DIR}/${BINARY}"
else
    # Not root — install to ~/.local/bin
    INSTALL_DIR="${HOME}/.local/bin"
    mkdir -p "$INSTALL_DIR"
    mv "${DL_DIR}/${BINARY}" "${INSTALL_DIR}/${BINARY}"
    echo "Installed aptx ${VERSION} to ${INSTALL_DIR}/${BINARY}"
    echo ""
    echo "To run aptx with sudo (needed for install/remove/upgrade):"
    echo "  sudo cp ${INSTALL_DIR}/${BINARY} /usr/local/bin/"
    # Check if ~/.local/bin is in PATH
    case ":${PATH}:" in
        *":${INSTALL_DIR}:"*) ;;
        *) echo ""
           echo "Note: ${INSTALL_DIR} is not in your PATH. Add it with:"
           echo "  export PATH=\"${INSTALL_DIR}:\$PATH\"" ;;
    esac
fi
