use crate::ui::TokenStats;
use crossterm::style::Stylize;
use std::io::{self, Write};

pub async fn list_models(client: &reqwest::Client, base_url: &str, api_key: &str) -> Vec<String> {
    let mut req = client.get(format!("{base_url}/models"));
    if !api_key.is_empty() {
        req = req.header("Authorization", format!("Bearer {api_key}"));
    }
    let res = match req.send().await {
        Ok(r) => r,
        Err(e) => {
            println!("erreur connexion : {e}");
            return Vec::new();
        }
    };
    let json: serde_json::Value = res.json().await.unwrap_or_default();
    let mut models: Vec<String> = json["data"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|m| m["id"].as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();
    models.sort();
    models
}
pub async fn send_prompt(
    client: &reqwest::Client,
    base_url: &str,
    api_key: &str,
    model: &str,
    input: &str,
    history: &mut Vec<serde_json::Value>,
    stats: &mut TokenStats,
    max_tokens: u64,
    concise: bool,
    effort: &str,
) {
    history.push(serde_json::json!({"role": "user", "content": input }));
    let body = build_body(base_url, model, history, concise, effort);
    let mut req = client
        .post(format!("{base_url}/chat/completions"))
        .json(&body);
    if !api_key.is_empty() {
        req = req.header("Authorization", format!("Bearer {api_key}"));
    }
    let mut res = match req.send().await {
        Ok(r) => r,
        Err(e) => {
            println!("Erreur connexion : {e}");
            history.pop();
            return;
        }
    };
    if !res.status().is_success() {
        println!("{}", res.text().await.unwrap_or_default());
        history.pop();
        return;
    }
    let mut buffer = String::new();
    let mut full_reply = String::new();
    while let Some(chunk) = res.chunk().await.unwrap() {
        buffer.push_str(&String::from_utf8_lossy(&chunk));
        while let Some(pos) = buffer.find('\n') {
            let line: String = buffer.drain(..=pos).collect();
            if let Some(data) = line.trim().strip_prefix("data: ") {
                if data == "[DONE]" {
                    continue;
                }
                if let Ok(json) = serde_json::from_str::<serde_json::Value>(data) {
                    if let Some(think) = json["choices"][0]["delta"]["reasoning"].as_str() {
                        print!("{}", think.dark_grey());
                        io::stdout().flush().unwrap();
                    }
                    if let Some(part) = json["choices"][0]["delta"]["content"].as_str() {
                        print!("{part}");
                        io::stdout().flush().unwrap();
                        full_reply.push_str(part);
                    }
                    let usage = &json["usage"];
                    if let Some(t) = usage["completion_tokens"].as_u64() {
                        stats.output = t;
                    }
                    if let Some(t) = usage["total_tokens"].as_u64() {
                        stats.total = t;
                    }
                }
            }
        }
    }
    println!();
    if !full_reply.is_empty() {
        history.push(serde_json::json!({"role": "assistant", "content": full_reply}));
        if stats.total > max_tokens && history.len() > 2 {
            history.drain(0..2);
        }
    }
}
fn build_body(
    base_url: &str,
    model: &str,
    history: &[serde_json::Value],
    concise: bool,
    effort: &str,
) -> serde_json::Value {
    let max_out = if concise { 512 } else { 8192 };
    let mut body = serde_json::json!({
        "model": model,
        "messages": history,
        "max_token": max_out,
        "stream": true,
        "stream_option":{
            "include_usage": true
        }
    });
    if base_url.contains("localhost") {
        body["think"] = serde_json::json!(effort == "On");
    } else if effort != "Off" {
        body["reasoning_effort"] = serde_json::json!(effort.to_lowercase());
    }
    body
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_ollama_think() {
        let on = build_body("http://localhost:11434/v1", "llama3.2", &[], false, "On");
        let off = build_body("http://localhost:11434/v1", "llama3.2", &[], false, "Off");
        assert_eq!(on["think"], true);
        assert_eq!(off["think"], false);
    }
    #[test]
    fn test_openai_concise_and_effort() {
        let body = build_body(
            "https://api.openai.com/v1",
            "gpt-4o-mini",
            &[],
            true,
            "High",
        );
        assert_eq!(body["reasoning_effort"], "high");
    }
}
