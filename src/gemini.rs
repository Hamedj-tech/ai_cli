use crate::ui::TokenStats;
use std::io::{self, Write};

pub async fn list_models(client: &reqwest::Client, api_key: &str) -> Vec<String> {
    let res = client
        .get("https://generativelanguage.googleapis.com/v1beta/models")
        .header("x-goog-api-key", api_key)
        .send()
        .await
        .unwrap();
    let json: serde_json::Value = res.json().await.unwrap();
    let mut available: Vec<String> = Vec::new();
    if let Some(models) = json["models"].as_array() {
        for m in models {
            let can_chat = m["supportedGenerationMethods"]
                .as_array()
                .is_some_and(|methods| methods.iter().any(|v| v == "generateContent"));
            if let Some(raw_name) = m["name"].as_str() {
                if let Some(name) = raw_name.strip_prefix("models/") {
                    if can_chat
                        && name.contains("gemini")
                        && !name.contains("tts")
                        && !name.contains("image")
                        && !name.contains("robotics")
                        && !name.contains("computer-use")
                    {
                        available.push(name.to_string());
                    }
                }
            }
        }
    }
    available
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
    history.push(serde_json::json!({ "role": "user", "parts": [{ "text": input }] }));
    let body = build_body(history, concise, effort);
    let mut res = client
        .post(format!(
            "https://generativelanguage.googleapis.com/v1beta/models/{model}:streamGenerateContent?alt=sse"
        ))
        .header("x-goog-api-key", api_key)
        .json(&body)
        .send()
        .await
        .unwrap();

    if !res.status().is_success() {
        println!("{}", res.text().await.unwrap());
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
                if let Ok(json) = serde_json::from_str::<serde_json::Value>(data) {
                    if let Some(part) =
                        json["candidates"][0]["content"]["parts"][0]["text"].as_str()
                    {
                        print!("{part}");
                        io::stdout().flush().unwrap();
                        full_reply.push_str(part);
                    }
                    let usage = &json["usageMetadata"];
                    if let Some(t) = usage["promptTokenCount"].as_u64() {
                        stats.output = t;
                    }
                    if let Some(t) = usage["totalTokenCount"].as_u64() {
                        stats.total = t;
                    }
                }
            }
        }
    }
    println!();

    if !full_reply.is_empty() {
        history.push(serde_json::json!({ "role": "model", "parts": [{ "text": full_reply }] }));
        if stats.total > max_tokens && history.len() > 2 {
            history.drain(0..2);
        }
    }
}
fn build_body(history: &[serde_json::Value], concise: bool, effort: &str) -> serde_json::Value {
    let max_out = if concise { 512 } else { 8192 };
    let mut gen_config = serde_json::json!({ "maxOutputTokens": max_out});
    if effort != "Off" {
        gen_config["thinkingConfig"] = serde_json::json!({"thinkingLevel": effort.to_uppercase()});
    }
    serde_json::json!({
        "contents": history,
        "generationConfig": gen_config
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_body_concise_off() {
        let body = build_body(&[], true, "Off");
        assert_eq!(body["generationConfig"]["maxOutputTokens"], 512);
        assert!(body["generationConfig"]["thinkingConfig"].is_null());
    }
    #[test]
    fn test_body_thinking_high() {
        let body = build_body(&[], false, "High");
        assert_eq!(body["generationConfig"]["maxOutputTokens"], 8192);
        assert_eq!(
            body["generationConfig"]["thinkingConfig"]["thinkingLevel"],
            "HIGH"
        );
    }
}
