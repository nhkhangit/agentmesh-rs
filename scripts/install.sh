#!/usr/bin/env sh
set -eu
VERSION="${1:-v0.100.0}"
INSTALL_DIR="${INSTALL_DIR:-/usr/local/bin}"
URL="https://github.com/nhkhangit/agentmesh-rs/releases/download/${VERSION}/agentmesh-${VERSION}-linux-x86_64"
curl -fsSL "$URL" -o "${INSTALL_DIR}/agentmesh"
chmod +x "${INSTALL_DIR}/agentmesh"
echo "Installed ${INSTALL_DIR}/agentmesh. Run: agentmesh serve --demo"
