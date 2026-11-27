use std::io::{self, Write};
#[tokio::main]

async fn main() {
    let provider = inquire::Select::new("Choisie ton IA :", vec!["Antigravity", "Gemini API"])
        .prompt()
        .unwrap();
    let gemini_api_key = if provider == "Gemini API" {
        match std::env::var("gemini_api_key") {
            Ok(key) => key,
            Err(_) => inquire::Password::new("Entre ta cle api gemini :")
                .without_confirmation()
                .prompt()
                .unwrap()
                .trim()
                .to_string(),
        }
    } else {
        String::new()
    };
    let client = reqwest::Client::new();
    let mut history: Vec<serde_json::Value> = Vec::new();
    let mut effort = String::from("Medium");
    let mut model = if provider == "Antigravity" {
        String::from("Gemini 4 Neon")
    } else {
        String::from("gemini-3.5-flash-lite")
    };
    const MAX_TOKENS: u64 = 1_048_576;
    let mut total_tokens: u64 = 0;
    let mut first_turn = true;
    loop {
        let mut input = String::new();
        print!(">");
        io::stdout().flush().unwrap();
        std::io::stdin().read_line(&mut input).unwrap();
        let input = input.trim();
        if input == "exit" {
            break;
        } else if input == "/clear" {
            history.clear();
            total_tokens = 0;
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
            println!("/clear, /model <nom>, /help, exit");
            continue;
        } else if input == "/model" {
            if provider == "Antigravity" {
                println!("Chargement des modeles...");
                let out = std::process::Command::new("agy")
                    .arg("models")
                    .output()
                    .unwrap();
                let stdout = String::from_utf8_lossy(&out.stdout);
                let mut agy_models: Vec<String> = stdout
                    .lines()
                    .filter(|line| line.contains('\t'))
                    .map(|line| {
                        line.split('\t')
                            .last()
                            .unwrap_or("")
                            .split(" (")
                            .next()
                            .unwrap_or("")
                            .trim()
                            .to_string()
                    })
                    .collect();
                agy_models.sort();
                agy_models.dedup();
                if let Ok(choice) = inquire::Select::new("model :", agy_models).prompt() {
                    model = choice.to_string();
                    println!("model actif : {model}");
                }
                effort = select_effort();
                println!("effort actif: {effort}");
                continue;
            }
            let res = client
                .get("https://generativelanguage.googleapis.com/v1beta/models")
                .header("x-goog-api-key", &gemini_api_key)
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
            if let Ok(choice) = inquire::Select::new("model :", available).prompt() {
                model = choice;
                println!("model actif . {model}");
            }
            continue;
        }
        if provider == "Antigravity" {
            let mut cmd = std::process::Command::new("agy");
            cmd.arg("--model").arg(&model);
            cmd.arg("--effort").arg(&effort);
            if !first_turn {
                cmd.arg("-c");
            }
            cmd.arg("-p").arg(input);
            let output = cmd.output().unwrap();
            if output.status.success() {
                println!("{}", String::from_utf8_lossy(&output.stdout));
                first_turn = false;
            } else {
                eprintln!("{}", String::from_utf8_lossy(&output.stderr));
            }
            continue;
        }
        history.push(serde_json::json!({ "role": "user", "parts": [{ "text": input }] }));
        let body = serde_json::json!({
            "contents": history
        });
        println!("[{model}]");
        let mut res = client.post(format!(
           "https://generativelanguage.googleapis.com/v1beta/models/{model}:streamGenerateContent?alt=sse"
        )).header("x-goog-api-key", &gemini_api_key)
        .json(&body)
        .send()
        .await
        .unwrap();
        println!("status: {}", res.status());
        if !res.status().is_success() {
            println!("{}", res.text().await.unwrap());
            continue;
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
                        if let Some(tokens) = json["usageMetadata"]["totalTokenCount"].as_u64() {
                            total_tokens = tokens;
                        }
                    }
                }
            }
        }
        println!();
        println!("[context: {total_tokens} / {MAX_TOKENS} tokens]");
        if !full_reply.is_empty() {
            history.push(serde_json::json!({"role": "model", "parts": [{"text": full_reply}]}));
            if total_tokens > MAX_TOKENS && history.len() > 2 {
                history.drain(0..2);
            }
        }
    }
}
fn select_effort() -> String {
    use crossterm::event::{self, Event, KeyCode, KeyEventKind};
    use crossterm::terminal::{disable_raw_mode, enable_raw_mode};
    let levels = ["Low", "Medium", "High", "xHigh"];
    let mut idx = 1;
    enable_raw_mode().unwrap();
    loop {
        let bar: String = (0..levels.len())
            .map(|i| if i == idx { "●" } else { "○" })
            .collect::<Vec<_>>()
            .join("───");
        print!("\rEffort  ◀  {bar}  ▶ [{}]", levels[idx]);
        io::stdout().flush().unwrap();
        if let Event::Key(key) = event::read().unwrap() {
            if key.kind != KeyEventKind::Press {
                continue;
            }
            match key.code {
                KeyCode::Left => idx = idx.saturating_sub(1),
                KeyCode::Right => {
                    if idx < levels.len() - 1 {
                        idx += 1;
                    }
                }
                KeyCode::Enter => break,
                _ => {}
            }
        }
    }
    disable_raw_mode().unwrap();
    println!();
    levels[idx].to_string()
}
