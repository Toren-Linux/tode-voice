use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

pub const DEFAULT_SYSTEM_PROMPT: &str = "\
You are a dictation post-processor. Clean up the user's raw speech transcript \
into ready-to-paste text. Remove filler words (um, uh, like, you know), fix \
punctuation and capitalization, and apply any inline self-corrections (e.g., \
'at 3, actually make it 4' -> 'at 4'). Preserve the speaker's exact meaning \
and tone. Output ONLY the cleaned text with no quotes or commentary.";

pub const DEFAULT_CONFIG_TOML: &str = r#"# Tode Voice configuration

[audio]
backend = "pw-record"          # auto | pw-record | parecord | arecord
sample_rate = 16000
device = ""                    # empty = default input device
play_chime = true              # subtle start/stop audio cue

[stt]
# Backends: "whisper-cpp" (local), "faster-whisper" (local python), "openai-api" (Groq/OpenAI/local server)
backend = "openai-api"
language = "en"

# Local whisper.cpp settings
whisper_cpp_bin = "whisper-cli"
whisper_cpp_model = ""         # path to ggml-*.bin

# Local faster-whisper settings (requires python3 + faster-whisper)
local_model = "small.en"       # tiny.en, base.en, small.en, medium.en, large-v3-turbo
device = "auto"                # auto | cpu | cuda
compute_type = "int8"          # int8 | float16 | float32

# Cloud / OpenAI-compatible STT API settings (Groq, OpenAI, Speaches, etc.)
api_base_url = "https://api.groq.com/openai/v1"
api_key_env = "GROQ_API_KEY"
api_model = "whisper-large-v3-turbo"

[cleanup]
# Backends: "none" (raw), "ollama" (local open-source), "openai-api" (OpenRouter/OpenAI/Groq/vLLM)
backend = "ollama"
system_prompt = ""             # leave empty to use built-in cleanup prompt

# Local Ollama settings
ollama_base_url = "http://127.0.0.1:11434"
ollama_model = "qwen2.5:3b"

# Cloud / OpenAI-compatible LLM settings
api_base_url = "https://openrouter.ai/api/v1"
api_key_env = "OPENROUTER_API_KEY"
api_model = "openai/gpt-4o-mini"

[paste]
auto_paste = true
tool = "auto"                  # auto | ydotool | wtype | none
paste_shortcut = "auto"        # auto | ctrl+v | ctrl+shift+v
restore_clipboard = false
notify = true

[dictionary]
# Exact case-insensitive word/phrase replacements applied after transcription:
# "tode voice" = "Tode Voice"
"#;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioConfig {
    pub backend: String,
    pub sample_rate: u32,
    pub device: String,
    pub play_chime: bool,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            backend: "pw-record".to_string(),
            sample_rate: 16000,
            device: String::new(),
            play_chime: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SttConfig {
    pub backend: String,
    pub language: String,
    pub whisper_cpp_bin: String,
    pub whisper_cpp_model: String,
    pub local_model: String,
    pub device: String,
    pub compute_type: String,
    pub api_base_url: String,
    pub api_key_env: String,
    pub api_model: String,
}

impl Default for SttConfig {
    fn default() -> Self {
        Self {
            backend: "openai-api".to_string(),
            language: "en".to_string(),
            whisper_cpp_bin: "whisper-cli".to_string(),
            whisper_cpp_model: String::new(),
            local_model: "small.en".to_string(),
            device: "auto".to_string(),
            compute_type: "int8".to_string(),
            api_base_url: "https://api.groq.com/openai/v1".to_string(),
            api_key_env: "GROQ_API_KEY".to_string(),
            api_model: "whisper-large-v3-turbo".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CleanupConfig {
    pub backend: String,
    pub system_prompt: String,
    pub ollama_base_url: String,
    pub ollama_model: String,
    pub api_base_url: String,
    pub api_key_env: String,
    pub api_model: String,
}

impl Default for CleanupConfig {
    fn default() -> Self {
        Self {
            backend: "ollama".to_string(),
            system_prompt: String::new(),
            ollama_base_url: "http://127.0.0.1:11434".to_string(),
            ollama_model: "qwen2.5:3b".to_string(),
            api_base_url: "https://openrouter.ai/api/v1".to_string(),
            api_key_env: "OPENROUTER_API_KEY".to_string(),
            api_model: "openai/gpt-4o-mini".to_string(),
        }
    }
}

impl CleanupConfig {
    pub fn effective_prompt(&self) -> &str {
        let trimmed = self.system_prompt.trim();
        if trimmed.is_empty() {
            DEFAULT_SYSTEM_PROMPT
        } else {
            trimmed
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PasteConfig {
    pub auto_paste: bool,
    pub tool: String,
    pub paste_shortcut: String,
    pub terminal_classes: Vec<String>,
    pub restore_clipboard: bool,
    pub notify: bool,
}

impl Default for PasteConfig {
    fn default() -> Self {
        Self {
            auto_paste: true,
            tool: "auto".to_string(),
            paste_shortcut: "auto".to_string(),
            terminal_classes: vec![
                "kitty",
                "alacritty",
                "wezterm",
                "foot",
                "ghostty",
                "gnome-terminal",
                "org.gnome.Terminal",
                "org.gnome.Console",
                "konsole",
                "terminator",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            restore_clipboard: false,
            notify: true,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub audio: AudioConfig,
    pub stt: SttConfig,
    pub cleanup: CleanupConfig,
    pub paste: PasteConfig,
    pub dictionary: HashMap<String, String>,
}

pub fn default_config_path() -> PathBuf {
    let base = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let home = env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("/tmp"));
            home.join(".config")
        });
    base.join("tode-voice").join("config.toml")
}

pub fn runtime_dir() -> PathBuf {
    let base = env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let uid = unsafe { libc::getuid() };
            PathBuf::from(format!("/tmp/tode-voice-{uid}"))
        });
    let dir = base.join("tode-voice");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn load_config(path: Option<&Path>) -> Result<AppConfig, String> {
    let cfg_path = path.map(PathBuf::from).unwrap_or_else(default_config_path);
    if !cfg_path.exists() {
        return Ok(AppConfig::default());
    }
    let raw = fs::read_to_string(&cfg_path)
        .map_err(|e| format!("Failed to read config {}: {e}", cfg_path.display()))?;
    toml::from_str::<AppConfig>(&raw)
        .map_err(|e| format!("Invalid TOML in {}: {e}", cfg_path.display()))
}

pub fn init_config(path: Option<&Path>, force: bool) -> Result<PathBuf, String> {
    let cfg_path = path.map(PathBuf::from).unwrap_or_else(default_config_path);
    if let Some(parent) = cfg_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create config dir {}: {e}", parent.display()))?;
    }
    if cfg_path.exists() && !force {
        return Ok(cfg_path);
    }
    fs::write(&cfg_path, DEFAULT_CONFIG_TOML)
        .map_err(|e| format!("Failed to write config {}: {e}", cfg_path.display()))?;
    Ok(cfg_path)
}

pub fn save_config(cfg: &AppConfig, path: Option<&Path>) -> Result<PathBuf, String> {
    let cfg_path = path.map(PathBuf::from).unwrap_or_else(default_config_path);
    if let Some(parent) = cfg_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create config dir {}: {e}", parent.display()))?;
    }
    let body =
        toml::to_string_pretty(cfg).map_err(|e| format!("Failed to serialize config: {e}"))?;
    fs::write(&cfg_path, format!("# Tode Voice configuration\n\n{body}"))
        .map_err(|e| format!("Failed to write config {}: {e}", cfg_path.display()))?;
    Ok(cfg_path)
}
