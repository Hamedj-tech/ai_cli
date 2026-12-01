mod agy;
mod claude;
mod gemini;
mod openai;
mod ui;

#[tokio::main]
async fn main() {
    let provider = inquire::Select::new("Choisie ton IA :", vec!["Antigravity", "Gemini API", "OpenAI", "OpenRouter", "Ollama", "Claude"])
        .prompt()
        .unwrap();
    let env_var = match provider {
        "gemini API" => Some("gemini_api_key"),
        "OpenAI" => Some("OPENAI_API_KEY"),
        "OpenRouter" => Some("OPENROUTEUR_API_KEY"),
        "Claude" => Some("ANTHROPIC_API_KEY"),
        => None.
    };
    let api_key = match env_var{
        Some(var) => match std::env::var(var){
            Ok(key) => key,
            Err(_) =>
            inquire::Password::new(&format!("Entre ta cle {provider}"))
            .without_confirmation()
            .prompt()
            .unwrap()
            .trim()
            .to_string(),
        },
        None => String::new(),
    };
    let base_url match provider{
        "OpenAI" => "https//api.openai.com/v1",
        "OpenRouteur" => "https://openrouteur.ai/api/v1",
        "Ollama" => "https://localhost:11434/v1",
        _=> "",
    };
    let client = reqwest::Client::new();
    let mut history:
    Vec<serde_json::Value> = Vec::new();
    let mut effort =
    String::from("Mdeium");
    let mut model = match provider {
        "Antigravity" => "Gemini 4 Neon",
        "Gemini API" => "gemini-3.5-flash-lite",
        "OpenAI" => "gpt-40-mini",
        "OpenRouteur" => "openrouteur/auto",
        "Ollama" => "llama3.2",
        "Claude" => "claude-sonnet-5-5",
        _=> "",
    }
    .to_string();
    const MAX_TOKENS: u64 = 1_048_576;
    let mut stats = ui::TokenStats::default();
    let mut first_turn = true;

    ui::init_screen();

    loop {
        let input = ui::read_prompt(provider, &model, &effort, &stats, MAX_TOKENS);
        let input = input.as_str();

        if input == "exit" {
            ui::reset_screen();
            break;
        } else if input == "/clear" {
            history.clear();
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
            println!("/clear, /model <nom>, /help, exit");
            continue;
        } else if input == "/model" {
            if provider == "Antigravity" {
                let agy_models = agy::list_models();
                if let Ok(choice) = inquire::Select::new("model :", agy_models).prompt() {
                    model = choice;
                    println!("model actif : {model}");
                }
                effort = ui::select_effort();
                println!("effort actif: {effort}");
                continue;
            }
            let available = gemini::list_models(&client, &gemini_api_key).await;
            if let Ok(choice) = inquire::Select::new("model :", available).prompt() {
                model = choice;
                println!("model actif : {model}");
            }
            continue;
        }

        if provider == "Antigravity" {
            agy::send_prompt(&model, &effort, input, &mut first_turn, &mut stats);
        } else {
            gemini::send_prompt(
                &client,
                &gemini_api_key,
                &model,
                input,
                &mut history,
                &mut stats,
                MAX_TOKENS,
            )
            .await;
        }
    }
}
