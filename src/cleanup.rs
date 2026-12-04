use crate::config::CleanupConfig;
use regex::Regex;
use reqwest::blocking::Client;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::env;
use std::time::Duration;

pub fn apply_dictionary(text: &str, dictionary: &HashMap<String, String>) -> String {
    if text.is_empty() || dictionary.is_empty() {
        return text.to_string();
    }

    let mut pairs: Vec<(&String, &String)> = dictionary.iter().collect();
    pairs.sort_by_key(|a| std::cmp::Reverse(a.0.len()));

    let mut result = text.to_string();
    for (src, dst) in pairs {
        if src.is_empty() {
            continue;
        }
        let pat = format!(r"(?i)(?<!\w){}(?!\w)", regex::escape(src));
        // Note: Rust `regex` crate does not support lookaround; use word boundaries instead.
        let _ = pat;
        let wb_pat = format!(r"(?i)\b{}\b", regex::escape(src));
        if let Ok(re) = Regex::new(&wb_pat) {
            result = re.replace_all(&result, dst.as_str()).into_owned();
        }
    }
    result
}

pub fn clean_transcript(
    text: &str,
    cfg: &CleanupConfig,
    dictionary: &HashMap<String, String>,
) -> Result<String, String> {
    let stripped = text.trim();
    if stripped.is_empty() {
        return Ok(String::new());
    }

    let cleaned = match cfg.backend.as_str() {
        "none" => stripped.to_string(),
        "ollama" => cleanup_ollama(stripped, cfg)?,
        "openai-api" => cleanup_openai_api(stripped, cfg)?,
        other => {
            return Err(format!(
                "Unknown cleanup backend '{other}'. Expected: none, ollama, openai-api."
            ))
        }
    };

    Ok(apply_dictionary(&cleaned, dictionary))
}

fn cleanup_ollama(text: &str, cfg: &CleanupConfig) -> Result<String, String> {
    let url = format!("{}/api/chat", cfg.ollama_base_url.trim_end_matches('/'));
    let payload = json!({
        "model": cfg.ollama_model,
        "stream": false,
        "messages": [
            { "role": "system", "content": cfg.effective_prompt() },
            { "role": "user", "content": text }
        ]
    });

    let client = Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let resp = client
        .post(&url)
        .json(&payload)
        .send()
        .map_err(|e| format!("Ollama connection error: {e}"))?;

    let status = resp.status();
    let body = resp.text().unwrap_or_default();
    if !status.is_success() {
        return Err(format!("Ollama HTTP {}: {}", status.as_u16(), body));
    }

    let parsed: Value =
        serde_json::from_str(&body).map_err(|e| format!("Invalid JSON from Ollama: {e}"))?;
    let content = parsed
        .pointer("/message/content")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();

    Ok(if content.is_empty() {
        text.to_string()
    } else {
        content.to_string()
    })
}

fn cleanup_openai_api(text: &str, cfg: &CleanupConfig) -> Result<String, String> {
    let api_key = if cfg.api_key_env.is_empty() {
        String::new()
    } else {
        env::var(&cfg.api_key_env).unwrap_or_default()
    };

    let is_local = cfg.api_base_url.contains("127.0.0.1") || cfg.api_base_url.contains("localhost");
    if !cfg.api_key_env.is_empty() && api_key.is_empty() && !is_local {
        return Err(format!(
            "Environment variable '{}' is not set for cleanup API.",
            cfg.api_key_env
        ));
    }

    let url = format!(
        "{}/chat/completions",
        cfg.api_base_url.trim_end_matches('/')
    );
    let payload = json!({
        "model": cfg.api_model,
        "temperature": 0.1,
        "messages": [
            { "role": "system", "content": cfg.effective_prompt() },
            { "role": "user", "content": text }
        ]
    });

    let client = Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let mut req = client.post(&url).json(&payload);
    if !api_key.is_empty() {
        req = req.bearer_auth(api_key);
    }

    let resp = req
        .send()
        .map_err(|e| format!("Cleanup API connection error: {e}"))?;
    let status = resp.status();
    let body = resp.text().unwrap_or_default();
    if !status.is_success() {
        return Err(format!("Cleanup API HTTP {}: {}", status.as_u16(), body));
    }

    let parsed: Value =
        serde_json::from_str(&body).map_err(|e| format!("Invalid JSON from cleanup API: {e}"))?;
    let content = parsed
        .pointer("/choices/0/message/content")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();

    Ok(if content.is_empty() {
        text.to_string()
    } else {
        content.to_string()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_apply_dictionary_case_insensitive_longest_first() {
        let mut dict = HashMap::new();
        dict.insert("tode".to_string(), "Tode".to_string());
        dict.insert("tode voice".to_string(), "Tode Voice".to_string());
        let out = apply_dictionary("Use tode voice on TODE today.", &dict);
        assert_eq!(out, "Use Tode Voice on Tode today.");
    }

    #[test]
    fn test_clean_transcript_none_applies_dictionary() {
        let cfg = CleanupConfig {
            backend: "none".to_string(),
            ..Default::default()
        };
        let mut dict = HashMap::new();
        dict.insert("wispr flow".to_string(), "Tode Voice".to_string());
        let out = clean_transcript("  hello wispr flow  ", &cfg, &dict).unwrap();
        assert_eq!(out, "hello Tode Voice");
    }
}
