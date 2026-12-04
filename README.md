# Tode Voice

Wispr Flow–style voice dictation for Linux Wayland written in **Rust**, supporting both **local open-source models** (`whisper.cpp`, `faster-whisper`, `ollama`) and **cloud / OpenAI-compatible APIs** (Groq, OpenAI, OpenRouter, vLLM, etc.).

## Quick Start

```bash
cd ~/code/asura/tode-voice
cargo install --path .
tode-voice init-config
tode-voice doctor
```

Bind `tode-voice toggle` to a GNOME custom shortcut (default `Super+Space`):

```bash
./scripts/setup-gnome-shortcut.sh              # <Super>space
./scripts/setup-gnome-shortcut.sh '<Super>F9'  # custom binding
```

- Press once to start recording (`pw-record`, with optional start chime).
- Press again to transcribe, clean up with your configured LLM, copy via `wl-copy`, and auto-paste (`ydotool` / `wtype`, with `Ctrl+Shift+V` auto-detection for terminals on Hyprland).

## Hold-to-Talk Systemd User Service

Grant input-device access for `evdev`:

```bash
sudo usermod -aG input "$USER"   # log out and back in afterwards
```

Install the provided user unit and start it:

```bash
mkdir -p ~/.config/systemd/user
cp systemd/tode-voice.service ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user enable --now tode-voice.service
```

The daemon listens for `KEY_RIGHTALT`. Edit `ExecStart` in the unit to change the key, then run `systemctl --user daemon-reload && systemctl --user restart tode-voice.service`.

If clipboard or notifications stop working from the service, import your session environment and restart it:

```bash
systemctl --user import-environment WAYLAND_DISPLAY XDG_RUNTIME_DIR
systemctl --user restart tode-voice.service
```

## Optional Extras

- **Local open-source STT (`whisper.cpp`):** install `whisper-cli` and set `backend = "whisper-cpp"` + `whisper_cpp_model` in `~/.config/tode-voice/config.toml`.
- **Local open-source STT (`faster-whisper`):** `pip install faster-whisper` and set `backend = "faster-whisper"`.
- **Auto-paste on GNOME Wayland:** install `ydotool` (`sudo apt install ydotool`) and ensure `ydotoold` is running. Without it, `tode-voice` still copies the cleaned transcript to your Wayland clipboard (`wl-copy`).

## Documentation

- [Configuration Reference](docs/configuration.md) — all TOML options plus local, cloud, and hybrid examples.
- [Architecture & Troubleshooting](docs/architecture.md) — pipeline overview, module map, and common fixes.
