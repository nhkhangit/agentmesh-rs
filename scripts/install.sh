#!/usr/bin/env sh
set -eu

OS="$(uname -s)"
ARCH="$(uname -m)"
if [ "$OS" != "Linux" ] || { [ "$ARCH" != "x86_64" ] && [ "$ARCH" != "amd64" ]; }; then
  echo "Prebuilt binary targets Linux x86_64 (detected ${OS}/${ARCH})."
  echo "On macOS / ARM64, build directly from source with Cargo:"
  echo "  git clone https://github.com/nhkhangit/agentmesh-rs && cd agentmesh-rs"
  echo "  cargo run --release --bin agentmesh -- serve --port 8090 --demo --open"
  exit 1
fi

VERSION="${1:-latest}"
INSTALL_DIR="${INSTALL_DIR:-/usr/local/bin}"

if [ "$VERSION" = "latest" ]; then
  BASE="https://github.com/nhkhangit/agentmesh-rs/releases/latest/download"
else
  BASE="https://github.com/nhkhangit/agentmesh-rs/releases/download/${VERSION}"
fi

URL="${BASE}/agentmesh-linux-x86_64"

if [ ! -w "$INSTALL_DIR" ] 2>/dev/null; then
  INSTALL_DIR="${HOME}/.local/bin"
  mkdir -p "$INSTALL_DIR"
fi

DEST="${INSTALL_DIR}/agentmesh"
echo "Downloading AgentMesh-RS (${VERSION}) from ${URL} ..."
curl -fsSL "$URL" -o "$DEST"
chmod +x "$DEST"

echo ""
echo "Installed: ${DEST}"
echo "Quickstart:"
echo "  ${DEST} serve --port 8090 --demo"
echo "  ${DEST} mcp-stdio --profile cto-admin"
