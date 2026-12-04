#!/usr/bin/env bash
# One-line installer for Tode Voice (downloads latest GitHub release or builds from local checkout).
set -euo pipefail

REPO="Toren-Linux/tode-voice"
BIN_DIR="${HOME}/.local/bin"
APP_DIR="${HOME}/.local/share/applications"
SYSTEMD_DIR="${HOME}/.config/systemd/user"
TARBALL_URL="https://github.com/${REPO}/releases/latest/download/tode-voice-linux-x86_64.tar.gz"

mkdir -p "$BIN_DIR" "$APP_DIR" "$SYSTEMD_DIR"

if [[ -f "Cargo.toml" && -d "src" ]]; then
    echo "Local source detected — building release binary with cargo..."
    cargo build --release
    install -m 755 target/release/tode-voice "$BIN_DIR/tode-voice"
    install -m 644 desktop/tode-voice.desktop "$APP_DIR/tode-voice.desktop"
    install -m 644 systemd/tode-voice.service "$SYSTEMD_DIR/tode-voice.service"
else
    tmp_dir=$(mktemp -d)
    trap 'rm -rf "$tmp_dir"' EXIT
    echo "Downloading latest Tode Voice release..."
    curl -fsSL "$TARBALL_URL" -o "$tmp_dir/tode-voice.tar.gz"
    tar -xzf "$tmp_dir/tode-voice.tar.gz" -C "$tmp_dir"
    install -m 755 "$tmp_dir/tode-voice/tode-voice" "$BIN_DIR/tode-voice"
    install -m 644 "$tmp_dir/tode-voice/desktop/tode-voice.desktop" "$APP_DIR/tode-voice.desktop"
    install -m 644 "$tmp_dir/tode-voice/systemd/tode-voice.service" "$SYSTEMD_DIR/tode-voice.service"
fi

if command -v systemctl >/dev/null 2>&1; then
    systemctl --user daemon-reload || true
fi

echo "Installed tode-voice to $BIN_DIR/tode-voice"
echo "Desktop launcher installed to $APP_DIR/tode-voice.desktop"
echo "Run 'tode-voice setup' (or launch 'Tode Voice' from your app menu) to configure."
