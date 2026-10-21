use async_openai::config::OpenAIConfig;
use clap::Parser;
use env_logger::Env;
use serde::{Deserialize, Serialize};
use std::{env, process};

use crate::{agent::Agent, chat_message::ChatMessage, chat_tools::AvailableTool, skills::Skill};

mod agent;
mod chat_message;
mod chat_tools;
mod skills;

#[derive(Parser)]
#[command(author, version, about)]
struct Args {
    #[arg(short = 'p', long)]
    prompt: String,

    #[arg(short = 'm', long, default_value = "anthropic/claude-haiku-4.5")]
    model: String,

    #[arg(long)]
    verbose: bool,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();

    env_logger::Builder::from_env(Env::default().default_filter_or(if args.verbose {
        "debug"
    } else {
        "info"
    }))
    .init();

    let base_url = env::var("OPENROUTER_BASE_URL")
        .unwrap_or_else(|_| "https://openrouter.ai/api/v1".to_string());

    let api_key = env::var("OPENROUTER_API_KEY").unwrap_or_else(|_| {
        eprintln!("OPENROUTER_API_KEY is not set");
        process::exit(1);
    });

    let config = OpenAIConfig::new()
        .with_api_base(base_url)
        .with_api_key(api_key);

    let skills = Skill::load_skills()?;

    let agent = Agent::new(config, skills, args.model.clone());
    let result = agent.execute(&args.prompt, &args.model).await?;
    println!("{result}");

    Ok(())
}

#[derive(Debug, Clone, Deserialize, Serialize)]
struct ChatRequest {
    messages: Vec<ChatMessage>,
    model: String,
    tools: Vec<AvailableTool>,
}
