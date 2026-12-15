use crate::ui::TokenStats;
use std::io::{self, Write};

pub async fn list_models(client: &reqwest::Client, api_key: &str) -> Vec<String> {
    let res = match client
        .get("https://api.anthropic.com/v1/models")
        .header("x-api-key", api_key)
        .header("anthropic-version", "2023-06-01")
        .send()
        .await
    {
        Ok(r) => r,
        Err(e) => {
            println!("Erreur connection : {e}");
            return Vec::new();
        }
    };
    let json: serde_json::Value = res.json().await.unwrap_or_default();
    json["data"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|m| m["id"].as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

pub async fn send_prompt(
    client: &reqwest::Client,
    api_key: &str,
    model: &str,
    input: &str,
    history: &mut Vec<serde_json::Value>,
    stats: &mut TokenStats,
    max_tokens: u64,
    concise: bool,
    effort: &str,
) {
    history.push(serde_json::json!({"role": "user", "content": input}));
    let body = build_body(model, history, concise, effort);
    let mut res = match client
        .post("https://api.anthropic.com/v1/messages")
        .header("x-api-key", api_key)
        .header("anthropic-version", "2023-06-01")
        .json(&body)
        .send()
        .await
    {
        Ok(r) => r,
        Err(e) => {
            println!("erreur connecxion : {e}");
            history.pop();
            return;
        }
    };
    let mut buffer = String::new();
    let mut full_reply = String::new();
    while let Some(chunk) = res.chunk().await.unwrap() {
        buffer.push_str(&String::from_utf8_lossy(&chunk));
        while let Some(pos) = buffer.find('\n') {
            let line: String = buffer.drain(..=pos).collect();
            if let Some(data) = line.trim().strip_prefix("data: ") {
                if let Ok(json) = serde_json::from_str::<serde_json::Value>(data) {
                    match json["type"].as_str() {
                        Some("message_start") => {
                            if let Some(t) = json["message"]["usage"]["input_tokens"].as_u64() {
                                stats.input = t;
                            }
                        }
                        Some("content_block_delta") => {
                            if let Some(part) = json["delta"]["text"].as_str() {
                                print!("{part}");
                                io::stdout().flush().unwrap();
                                full_reply.push_str(part);
                            }
                        }
                        Some("message_delta") => {
                            if let Some(t) = json["usage"]["output_tokens"].as_u64() {
                                stats.output = t;
                                stats.total = stats.input + stats.output;
                            }
                        }
                        _ => {}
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
    model: &str,
    history: &[serde_json::Value],
    concise: bool,
    effort: &str,
) -> serde_json::Value {
    let max_out = if concise { 512 } else { 8192 };
    let mut body = serde_json::json!({
        "model": model,
        "max_tokens": max_out,
        "messages": history,
        "stream": true
    });
    if effort != "Off" {
        let budget: u64 = match effort {
            "Low" => 1024,
            "High" => 8192,
            _ => 4096,
        };
        body["thinking"] = serde_json::json!({
            "type": "enabled",
            "budget_tokens": budget
        });
        body["max_tokens"] = serde_json::json!(budget + max_out);
    }
    body
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_claude_concise_off() {
        let body = build_body("claude-sonnet-4-5", &[], true, "Off");
        assert_eq!(body["max_tokens"], 512);
        assert!(body["thinking"].is_null());
    }

    #[test]
    fn test_claude_thinking_high() {
        let body = build_body("claude-sonnet-4-5", &[], false, "High");
        assert_eq!(body["thinking"]["budget_tokens"], 8192);
        assert_eq!(body["max_tokens"], 16384);
    }
}
