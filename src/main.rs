mod agy;
mod claude;
mod gemini;
mod openai;
mod router;
mod ui;

use crossterm::style::Stylize;

#[tokio::main]
async fn main() {
    'app: loop {
        let provider = inquire::Select::new(
            "Choisie ton IA :",
            vec![
                "Auto (Routeur)",
                "Antigravity",
                "Gemini API",
                "OpenAI",
                "OpenRouter",
                "Ollama",
                "Claude",
            ],
        )
        .prompt()
        .unwrap();
        let env_var = match provider {
            "Gemini API" => Some("gemini_api_key"),
            "OpenAI" => Some("OPENAI_API_KEY"),
            "OpenRouter" => Some("OPENROUTER_API_KEY"),
            "Claude" => Some("ANTHROPIC_API_KEY"),
            _ => None,
        };
        let api_key = if provider == "Auto (Routeur)" {
            std::env::var("gemini_api_key").unwrap_or_default()
        } else {
            match env_var {
                Some(var) => match std::env::var(var) {
                    Ok(key) => key,
                    Err(_) => inquire::Password::new(&format!("Entre ta cle {provider}"))
                        .without_confirmation()
                        .prompt()
                        .unwrap()
                        .trim()
                        .to_string(),
                },
                None => String::new(),
            }
        };
        let base_url = match provider {
            "OpenAI" => "https://api.openai.com/v1",
            "OpenRouter" => "https://openrouter.ai/api/v1",
            "Ollama" => "http://localhost:11434/v1",
            _ => "",
        };
        let client = reqwest::Client::new();
        let mut history: Vec<serde_json::Value> = Vec::new();
        let mut gemini_history: Vec<serde_json::Value> = Vec::new();
        let mut effort = match provider {
            "Antigravity" => "Medium",
            "Auto (Routeur)" => "Auto",
            _ => "Off",
        }
        .to_string();
        let mut model = match provider {
            "Auto (Routeur)" => "auto",
            "Antigravity" => "Gemini 4 Neon",
            "Gemini API" => "gemini-3.5-flash-lite",
            "OpenAI" => "gpt-4o-mini",
            "OpenRouter" => "openrouter/auto",
            "Ollama" => "llama3.2",
            "Claude" => "claude-sonnet-4-5",
            _ => "",
        }
        .to_string();
        const MAX_TOKENS: u64 = 1_048_576;
        let mut stats = ui::TokenStats::default();
        let mut first_turn = true;
        let mut concise = false;

        ui::init_screen();

        loop {
            let input = ui::read_prompt(provider, &model, &effort, &stats, MAX_TOKENS);
            let input = input.as_str();

            if input == "exit" {
                ui::reset_screen();
                break 'app;
            } else if input == "/provider" {
                ui::reset_screen();
                break;
            } else if input == "/clear" {
                history.clear();
                gemini_history.clear();
                stats = ui::TokenStats::default();
                first_turn = true;
                println!("history clear");
                continue;
            } else if let Some(new_model) = input.strip_prefix("/model ") {
                model = new_model.trim().to_string();
                println!("{model}");
                continue;
            } else if input.is_empty() {
                continue;
            } else if input == "/help" {
                println!("/clear, /model <nom>, /help, exit, /compact, /provider");
                continue;
            } else if input == "/compact" {
                compact(
                    provider,
                    &client,
                    base_url,
                    &api_key,
                    &model,
                    &mut history,
                    &mut stats,
                    MAX_TOKENS,
                )
                .await;
                continue;
            } else if input == "/concise" {
                concise = !concise;
                println!("Mode concise : {}", if concise { "ON" } else { "OFF" });
                continue;
            } else if input == "/export" {
                export_chat(&history, "chat.md");
                continue;
            } else if let Some(path) = input.strip_prefix("/export ") {
                export_chat(&history, path.trim());
                continue;
            } else if input == "/model" {
                let available = match provider {
                    "Antigravity" => agy::list_models(),
                    "Gemini API" => gemini::list_models(&client, &api_key).await,
                    "Claude" => claude::list_models(&client, &api_key).await,
                    _ => openai::list_models(&client, base_url, &api_key).await,
                };
                if !available.is_empty() {
                    if let Ok(choice) = inquire::Select::new("model :", available).prompt() {
                        model = choice;
                        println!("model actif : {model}");
                    }
                } else {
                    println!("aucun model trouver");
                }
                effort = ui::select_effort(provider);
                println!("effort actif : {effort}");
                continue;
            }
            let prompt = if concise {
                format!("[Reponds tres court et direct, sans blabla]\n{input}")
            } else {
                input.to_string()
            };
            let active_provider = if provider == "Auto (Routeur)" {
                let route = router::pick_route(input, !api_key.is_empty());
                model = route.model.to_string();
                effort = route.effort.to_string();
                println!(
                    "{}",
                    format!(
                        "⚡ Routeur → {} ({} · {}) [{}]",
                        route.provider, route.model, route.effort, route.reason
                    )
                    .cyan()
                );
                route.provider
            } else {
                provider
            };
            match active_provider {
                "Antigravity" => {
                    let reply =
                        agy::send_prompt(&model, &effort, &prompt, &mut first_turn, &mut stats);
                    if !reply.is_empty() {
                        history.push(serde_json::json!({ "role": "user", "content": input }));
                        history.push(serde_json::json!({ "role": "assistant", "content": reply }));
                    }
                }
                "Gemini API" => {
                    let target_hist = if provider == "Auto (Routeur)" {
                        &mut gemini_history
                    } else {
                        &mut history
                    };
                    gemini::send_prompt(
                        &client,
                        &api_key,
                        &model,
                        &prompt,
                        target_hist,
                        &mut stats,
                        MAX_TOKENS,
                        concise,
                        &effort,
                    )
                    .await;
                }
                "Claude" => {
                    claude::send_prompt(
                        &client,
                        &api_key,
                        &model,
                        &prompt,
                        &mut history,
                        &mut stats,
                        MAX_TOKENS,
                        concise,
                        &effort,
                    )
                    .await;
                }
                _ => {
                    openai::send_prompt(
                        &client,
                        base_url,
                        &api_key,
                        &model,
                        &prompt,
                        &mut history,
                        &mut stats,
                        MAX_TOKENS,
                        concise,
                        &effort,
                    )
                    .await;
                }
            }
            if stats.total >= (MAX_TOKENS * 70) / 100
                && provider != "Antigravity"
                && !history.is_empty()
            {
                println!("compactage auto");
                compact(
                    provider,
                    &client,
                    base_url,
                    &api_key,
                    &model,
                    &mut history,
                    &mut stats,
                    MAX_TOKENS,
                )
                .await;
            }
        }
    }
}
async fn compact(
    provider: &str,
    client: &reqwest::Client,
    base_url: &str,
    api_key: &str,
    model: &str,
    history: &mut Vec<serde_json::Value>,
    stats: &mut ui::TokenStats,
    max_tokens: u64,
) {
    if provider == "Antigravity" || history.is_empty() {
        println!("Rien a compacter");
        return;
    }
    println!("compactage de l'historique...");
    let prompt = "Resumes notre conversation en 5 point cle tres concis en gardant les details techniques importants.";
    match provider {
        "Gemini API" => {
            gemini::send_prompt(
                client, api_key, model, prompt, history, stats, max_tokens, true, "Off",
            )
            .await;
        }
        "Claude" => {
            claude::send_prompt(
                client, api_key, model, prompt, history, stats, max_tokens, true, "Off",
            )
            .await;
        }
        _ => {
            openai::send_prompt(
                client, base_url, api_key, model, prompt, history, stats, max_tokens, true, "Off",
            )
            .await;
        }
    }
    if let Some(last) = history.pop() {
        let summary = last["content"]
            .as_str()
            .or_else(|| last["parts"][0]["text"].as_str())
            .unwrap_or("")
            .to_string();
        history.clear();
        if provider == "Gemini API" {
            history.push(serde_json::json!({"role": "user", "parts": [{ "text": format!("Contexte precedent :\n{summary}")}]}));
            history.push(serde_json::json!({"role": "model", "parts": [{ "text": "Compris."}]}));
        } else {
            history.push(serde_json::json!({"role": "user", "content": format!("Context precedent :\n{summary}")}));
            history.push(serde_json::json!({"role": "user", "content": "Compris."}));
        }
        *stats = ui::TokenStats::default();
        println!("✓ Historique compact");
    }
}
fn format_markdown(history: &[serde_json::Value]) -> String {
    let mut md = String::from("# Conversation φ Phi\n\n");
    for msg in history {
        let role = msg["role"].as_str().unwrap_or("unknown");
        let label = if role == "user" { "Utilisateur" } else { "IA" };
        let text = msg["content"]
            .as_str()
            .or_else(|| msg["parts"][0]["text"].as_str())
            .unwrap_or("");
        md.push_str(&format!("## {label}\n\n{text}\n\n---\n\n"));
    }
    md
}
fn export_chat(history: &[serde_json::Value], path: &str) {
    if history.is_empty() {
        println!("Rien a exporter.");
        return;
    }
    let md = format_markdown(history);
    match std::fs::write(path, md) {
        Ok(_) => println!("✓ Conversation exportee dans {path}"),
        Err(e) => println!("Erreur export : {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_markdown() {
        let hist = vec![
            serde_json::json!({ "role": "user", "content": "Salut" }),
            serde_json::json!({ "role": "model", "parts": [{ "text": "Bonjour !" }] }),
        ];
        let md = format_markdown(&hist);
        assert!(md.contains("## Utilisateur\n\nSalut"));
        assert!(md.contains("## IA\n\nBonjour !"));
    }
}
