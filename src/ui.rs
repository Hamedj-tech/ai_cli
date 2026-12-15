use crossterm::cursor::MoveTo;
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use crossterm::execute;
use crossterm::style::Stylize;
use crossterm::terminal::{self, Clear, ClearType, disable_raw_mode, enable_raw_mode};
use std::io::{self, Write};
#[derive(Default)]
pub struct TokenStats {
    pub input: u64,
    pub output: u64,
    pub total: u64,
}

fn format_tokens(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}k", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

pub fn init_screen() {
    let (_, rows) = terminal::size().unwrap_or((80, 24));
    print!("\x1b[2J\x1b[H");
    println!("\n{}", "╭────────────────────────────╮".cyan());
    println!(
        "{}{}{}",
        "│".cyan(),
        format!("{:^28}", "φ Phi").bold().magenta(),
        "│".cyan()
    );
    println!("{}\n", "╰────────────────────────────╯".cyan());
    print!("\x1b[1;{}r\x1b[6;1H", rows - 4);
    io::stdout().flush().unwrap();
}

pub fn reset_screen() {
    print!("\x1b[r\n");
    print!("\x1b[r\x1b[2J\x1b[H");
    io::stdout().flush().unwrap();
}

pub fn read_prompt(
    provider: &str,
    model: &str,
    effort: &str,
    stats: &TokenStats,
    max_tokens: u64,
) -> String {
    let (cols, rows) = terminal::size().unwrap_or((80, 24));
    let width = cols as usize;
    let bar = "─".repeat(width);
    let pct = (stats.total as f64 / max_tokens as f64) * 100.0;
    let cost = (stats.input as f64 * 0.15 + stats.output as f64 * 0.60) / 1_000_000.0;
    let left = format!(
        "↑{} ↓{} ${cost:.3} {pct:.1}%/{}",
        format_tokens(stats.input),
        format_tokens(stats.output),
        format_tokens(max_tokens),
    );
    let right = if effort != "Off" {
        format!("({provider}) {model} · {effort}")
    } else {
        format!("({provider}) {model}")
    };
    let pad = width.saturating_sub(left.chars().count() + right.chars().count());

    print!("\x1b7");
    execute!(io::stdout(), MoveTo(0, rows - 4)).unwrap();
    print!("{}", bar.as_str().magenta());
    execute!(
        io::stdout(),
        MoveTo(0, rows - 3),
        Clear(ClearType::CurrentLine)
    )
    .unwrap();
    execute!(io::stdout(), MoveTo(0, rows - 2)).unwrap();
    print!("{}", bar.as_str().magenta());
    execute!(
        io::stdout(),
        MoveTo(0, rows - 1),
        Clear(ClearType::CurrentLine)
    )
    .unwrap();
    print!(
        "{}{}{}",
        left.dark_grey(),
        " ".repeat(pad),
        right.dark_grey()
    );

    execute!(io::stdout(), MoveTo(0, rows - 3)).unwrap();
    io::stdout().flush().unwrap();

    let mut input = String::new();
    io::stdin().read_line(&mut input).unwrap();
    let input = input.trim().to_string();

    execute!(
        io::stdout(),
        MoveTo(0, rows - 3),
        Clear(ClearType::CurrentLine)
    )
    .unwrap();
    print!("\x1b8");
    if !input.is_empty() {
        println!("{} {}", "❯".green().bold(), input);
    }
    io::stdout().flush().unwrap();
    input
}

pub fn select_effort(provider: &str) -> String {
    let levels: Vec<&str> = match provider {
        "Antigravity" => vec!["Low", "Medium", "High", "XHigh"],
        "Ollama" => vec!["Off", "On"],
        _ => vec!["Off", "Low", "Medium", "High"],
    };
    let mut idx = if provider == "Antigravity" { 1 } else { 0 };
    enable_raw_mode().unwrap();
    loop {
        let bar: String = (0..levels.len())
            .map(|i| if i == idx { "●" } else { "○" })
            .collect::<Vec<_>>()
            .join("───");
        print!("\rEffort  ◀  {bar}  ▶ [{}]   ", levels[idx]);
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
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_format_tokens() {
        assert_eq!(format_tokens(0), "0");
        assert_eq!(format_tokens(36), "36");
        assert_eq!(format_tokens(1_400), "1.4k");
        assert_eq!(format_tokens(1_048_576), "1.0M");
    }
    #[test]
    fn test_token_stats_default() {
        let stats = TokenStats::default();
        assert_eq!(stats.input, 0);
        assert_eq!(stats.input, 0);
        assert_eq!(stats.input, 0);
    }
}
