#!/usr/bin/env bash
set -euo pipefail

APP_NAME="app-locker-rs"
APP_DIR="target/AppDir"

echo "==> Building release binary..."
cargo build --release

echo "==> Preparing AppDir at ${APP_DIR}..."
rm -rf "${APP_DIR}"
mkdir -p "${APP_DIR}/usr/bin"
cp "target/release/${APP_NAME}" "${APP_DIR}/usr/bin/${APP_NAME}"

cat > "${APP_DIR}/AppRun" << 'EOF'
#!/usr/bin/env bash
HERE="$(dirname "$(readlink -f "${0}")")"
exec "${HERE}/usr/bin/app-locker-rs" "$@"
EOF
chmod +x "${APP_DIR}/AppRun"

cat > "${APP_DIR}/${APP_NAME}.desktop" << 'EOF'
[Desktop Entry]
Type=Application
Name=App Locker
Comment=Isolated, encrypted application launcher
Exec=app-locker-rs
Icon=security-high
Categories=Utility;Security;
Terminal=false
EOF

# Create a minimal placeholder icon if none is provided
if [ ! -f "${APP_DIR}/security-high.png" ]; then
    # 1x1 transparent PNG fallback; replace with a real 256x256 icon for releases
    printf '\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x06\x00\x00\x00\x1f\x15c4\x00\x00\x00\nIDATx\x9cc\x00\x01\x00\x00\x05\x00\x01\r\n-\xb4\x00\x00\x00\x00IEND\xaeB`\x82' > "${APP_DIR}/security-high.png"
fi

if ! command -v appimagetool >/dev/null 2>&1; then
    echo "Error: appimagetool not found in PATH."
    echo "Download it from https://github.com/AppImage/appimagetool/releases"
    exit 1
fi

echo "==> Packaging AppImage..."
ARCH="$(uname -m)" appimagetool "${APP_DIR}" "target/${APP_NAME}-$(uname -m).AppImage"
echo "==> Done: target/${APP_NAME}-$(uname -m).AppImage"
