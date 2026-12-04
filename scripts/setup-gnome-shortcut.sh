#!/usr/bin/env bash
# Register a GNOME custom shortcut that runs `tode-voice toggle`.
#
# Usage:
#   ./scripts/setup-gnome-shortcut.sh ['<Super>space']
#
# The binding defaults to <Super>space and can be overridden with the first
# argument. Set TODE_VOICE_COMMAND to customise the command that runs.
set -euo pipefail

BINDING="${1:-<Super>space}"
COMMAND="${TODE_VOICE_COMMAND:-tode-voice toggle}"
NAME="Tode Voice"
KEY_PATH="/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/tode-voice/"
MEDIA_KEYS="org.gnome.settings-daemon.plugins.media-keys"
CUSTOM_KEY="$MEDIA_KEYS.custom-keybinding:$KEY_PATH"

if ! command -v gsettings >/dev/null 2>&1; then
    echo "gsettings not found; this script requires a GNOME desktop." >&2
    exit 1
fi

# GNOME launches shortcuts without a login shell, so prefer an absolute path.
if [[ "$COMMAND" == "tode-voice toggle" ]]; then
    if resolved=$(command -v tode-voice); then
        COMMAND="$resolved toggle"
    elif [[ -x "$HOME/.cargo/bin/tode-voice" ]]; then
        COMMAND="$HOME/.cargo/bin/tode-voice toggle"
    elif [[ -x "$HOME/.local/bin/tode-voice" ]]; then
        COMMAND="$HOME/.local/bin/tode-voice toggle"
    else
        echo "warning: tode-voice is not on PATH; install it with 'cargo install --path .'" >&2
    fi
fi

# Add our keybinding path to the list GNOME manages, without disturbing others.
existing=$(gsettings get "$MEDIA_KEYS" custom-keybindings)
if [[ "$existing" == *"$KEY_PATH"* ]]; then
    updated="$existing"
elif [[ "$existing" == "[]" || "$existing" == "@as []" ]]; then
    updated="['$KEY_PATH']"
else
    updated="${existing%]}, '$KEY_PATH']"
fi
gsettings set "$MEDIA_KEYS" custom-keybindings "$updated"

gsettings set "$CUSTOM_KEY" name "$NAME"
gsettings set "$CUSTOM_KEY" command "$COMMAND"
gsettings set "$CUSTOM_KEY" binding "$BINDING"

echo "Bound $BINDING to: $COMMAND"
echo "If the binding is already used by GNOME (e.g. input switching), change it in"
echo "Settings > Keyboard > Keyboard Shortcuts > Custom Shortcuts."
