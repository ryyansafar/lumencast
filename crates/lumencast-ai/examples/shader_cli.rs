//! Generate a shader with a configured provider.
//!
//! ```text
//! cargo run --example shader_cli -- --provider ollama "slow neon rings on black"
//! cargo run --example shader_cli -- --provider openai --model gpt-4.1 --attempts 4 "plasma"
//! ```
//!
//! Reads `providers.toml` from the platform config dir (or `--config`),
//! falling back to the built-in defaults. Keys come from `<ID>_API_KEY` or
//! the OS keychain. Prints the WGSL and writes it to `./out.wgsl`.

use std::path::PathBuf;
use std::process::ExitCode;

use lumencast_ai::{config, shader, KeyringStore, Registry};

struct Args {
    provider: String,
    model: String,
    attempts: u32,
    config: Option<PathBuf>,
    out: PathBuf,
    prompt: String,
}

const USAGE: &str = "usage: shader_cli --provider <id> [--model <name>] [--attempts <n>] \
[--config <providers.toml>] [--out <file.wgsl>] \"prompt\"";

fn parse_args() -> Result<Args, String> {
    let mut it = std::env::args().skip(1);
    let mut args = Args {
        provider: String::new(),
        model: String::new(),
        attempts: shader::DEFAULT_MAX_ATTEMPTS,
        config: None,
        out: PathBuf::from("out.wgsl"),
        prompt: String::new(),
    };
    let mut prompt = Vec::new();
    while let Some(a) = it.next() {
        let mut value = |name: &str| it.next().ok_or(format!("{name} needs a value"));
        match a.as_str() {
            "--provider" => args.provider = value("--provider")?,
            "--model" => args.model = value("--model")?,
            "--attempts" => {
                args.attempts = value("--attempts")?.parse().map_err(|_| "--attempts must be a number".to_string())?
            }
            "--config" => args.config = Some(value("--config")?.into()),
            "--out" => args.out = value("--out")?.into(),
            "-h" | "--help" => return Err(USAGE.into()),
            _ => prompt.push(a),
        }
    }
    args.prompt = prompt.join(" ");
    if args.provider.is_empty() || args.prompt.trim().is_empty() {
        return Err(USAGE.into());
    }
    Ok(args)
}

#[tokio::main]
async fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(a) => a,
        Err(msg) => {
            eprintln!("{msg}");
            return ExitCode::from(2);
        }
    };
    match run(args).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("error: {msg}");
            ExitCode::FAILURE
        }
    }
}

async fn run(args: Args) -> Result<(), String> {
    let path = args.config.clone().or_else(config::default_path);
    let cfg = match &path {
        Some(p) if p.exists() => {
            eprintln!("config: {}", p.display());
            config::load(p).map_err(|e| e.to_string())?
        }
        _ => {
            eprintln!("config: built-in defaults (no providers.toml found)");
            config::default_config()
        }
    };
    let registry = Registry::build(&cfg, &KeyringStore).map_err(|e| e.to_string())?;
    let Some(chat) = registry.chat(&args.provider) else {
        let reason = registry
            .skipped()
            .iter()
            .find(|s| s.id == args.provider)
            .map(|s| s.reason.clone())
            .unwrap_or_else(|| "not a configured chat provider".into());
        let available: Vec<&str> = registry.chat_providers().iter().map(|p| p.id()).collect();
        return Err(format!("provider '{}' unavailable: {reason}. Available: {}", args.provider, available.join(", ")));
    };
    eprintln!("generating with {} ...", chat.display_name());
    let generated = shader::generate_shader(chat.as_ref(), &args.model, &args.prompt, args.attempts)
        .await
        .map_err(|e| e.to_string())?;
    println!("{}", generated.wgsl);
    std::fs::write(&args.out, &generated.wgsl).map_err(|e| e.to_string())?;
    eprintln!(
        "ok after {} attempt(s); fragment entry point \"{}\"; wrote {}",
        generated.attempts,
        generated.entry_point,
        args.out.display()
    );
    Ok(())
}
