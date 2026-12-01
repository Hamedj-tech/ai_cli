use crate::ui::TokenStats;
use crossterm::style::Stylize;
use std::io::{self, BufRead, BufReader, Write};
use std::process::{Command, Stdio};

pub fn list_models() -> Vec<String> {
    println!("Chargement des modeles...");
    let out = Command::new("agy").arg("models").output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    let mut models: Vec<String> = stdout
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
    models.sort();
    models.dedup();
    models
}

pub fn send_prompt(
    model: &str,
    effort: &str,
    input: &str,
    first_turn: &mut bool,
    stats: &mut TokenStats,
) {
    let mut cmd = Command::new("agy");
    cmd.arg("--model").arg(format!("{model} ({effort})"));
    cmd.arg("--output-format").arg("stream-json");
    if !*first_turn {
        cmd.arg("-c");
    }
    cmd.arg("-p").arg(input);
    cmd.stdout(Stdio::piped()).stderr(Stdio::inherit());

    print!("reflexion...");
    io::stdout().flush().unwrap();
    let mut first_chunk = true;
    let mut last_step: i64 = -1;

    let mut child = cmd.spawn().unwrap();
    let stdout = child.stdout.take().unwrap();
    let reader = BufReader::new(stdout);

    for line in reader.lines().flatten() {
        if let Ok(json) = serde_json::from_str::<serde_json::Value>(&line) {
            if json["event"] == "step_update" {
                let step = &json["step_update"];
                let step_type = step["step_type"].as_str().unwrap_or("");
                let step_index = step["step_index"].as_i64().unwrap_or(-1);
                if step_type != "user_input"
                    && step_type != "agent_response"
                    && step_index != last_step
                {
                    if first_chunk {
                        print!("\r     \r");
                        first_chunk = false;
                    }
                    let tool = step["tool_name"].as_str().unwrap_or(step_type);
                    println!("{}", format!(" ⚙ {tool}...").dark_grey());
                    last_step = step_index;
                }
                if let Some(delta) = step["text_delta"].as_str() {
                    if first_chunk {
                        print!("\r  \r");
                        first_chunk = false;
                    }
                    print!("{delta}");
                    io::stdout().flush().unwrap();
                }
            } else if json["event"] == "result" {
                let usage = &json["result"]["usage"];
                if let Some(t) = usage["input_tokens"].as_u64() {
                    stats.input = t;
                }
                if let Some(t) = usage["output_tokens"].as_u64() {
                    stats.output = t;
                }
                if let Some(t) = usage["total_tokens"].as_u64() {
                    stats.total = t;
                }
            }
        }
    }
    println!();
    if child.wait().unwrap().success() {
        *first_turn = false;
    }
}
