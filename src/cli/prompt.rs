use std::io::IsTerminal;

use dialoguer::{theme::ColorfulTheme, Input, Select};

fn theme() -> ColorfulTheme {
    ColorfulTheme::default()
}

fn require_tty(label: &str) {
    if !std::io::stdin().is_terminal() {
        eprintln!(
            "error: no terminal — pass --{} via CLI flag (interactive prompts require a TTY)",
            label.to_lowercase().replace(' ', "-")
        );
        std::process::exit(1);
    }
}

/// Return `provided` if Some, otherwise prompt interactively.
pub fn string_or(label: &str, provided: Option<String>) -> String {
    match provided {
        Some(val) if !val.is_empty() => val,
        _ => {
            require_tty(label);
            Input::with_theme(&theme())
                .with_prompt(label)
                .interact_text()
                .expect("failed to read input")
        }
    }
}

/// Return `provided` if Some and non-empty, otherwise prompt for a list.
/// Interactive: one item per line, empty line to finish.
pub fn list_or(label: &str, provided: Option<Vec<String>>) -> Vec<String> {
    match provided {
        Some(val) if !val.is_empty() => val,
        _ => {
            require_tty(label);
            println!("{label} (one per line, empty line to finish):");
            let mut items = Vec::new();
            loop {
                let item: String = Input::with_theme(&theme())
                    .with_prompt(format!("  {}", items.len() + 1))
                    .allow_empty(true)
                    .interact_text()
                    .expect("failed to read input");
                if item.is_empty() {
                    break;
                }
                items.push(item);
            }
            items
        }
    }
}

/// Select from a list of options. Returns the selected index.
pub fn select(label: &str, options: &[&str]) -> usize {
    require_tty(label);
    Select::with_theme(&theme())
        .with_prompt(label)
        .items(options)
        .default(0)
        .interact()
        .expect("failed to read selection")
}

/// Generate a placeholder signature for development.
pub fn dev_signature() -> String {
    let ts = chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0);
    format!("0x{}", hex::encode(ts.to_le_bytes()))
}

/// Generate a placeholder chain ID.
pub fn dev_chain_id() -> String {
    let ts = chrono::Utc::now().timestamp();
    format!("0x{}", hex::encode(ts.to_le_bytes()))
}
