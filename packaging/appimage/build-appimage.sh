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
Icon=app-locker-rs
Categories=Utility;Security;
Terminal=false
EOF

if command -v rsvg-convert >/dev/null 2>&1; then
    rsvg-convert -w 256 -h 256 "packaging/appimage/app-locker-rs.svg" -o "${APP_DIR}/app-locker-rs.png"
else
    echo "Error: rsvg-convert not found. Install librsvg2-bin to convert SVG icon to PNG."
    exit 1
fi

if ! command -v appimagetool >/dev/null 2>&1; then
    echo "Error: appimagetool not found in PATH."
    echo "Download it from https://github.com/AppImage/appimagetool/releases"
    exit 1
fi

echo "==> Packaging AppImage..."
ARCH="$(uname -m)" appimagetool "${APP_DIR}" "target/${APP_NAME}-$(uname -m).AppImage"
echo "==> Done: target/${APP_NAME}-$(uname -m).AppImage"
