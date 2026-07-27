//! Headless driver for the agent.
//!
//! Exists so the loop, the prompts, and the tools can be iterated on without
//! rebuilding the desktop app — and so the agent stays honestly decoupled from
//! it. If something only works through Tauri, this binary will say so.

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{bail, Result};
use os_core::{Act, RunEvent, StartRun};
use os_llm::Config;
use os_agent::RuntimeConfig;

const USAGE: &str = "\
usage: os explore [options] <goal>
       os search <query>          run the retrieval layer alone, no model

options:
  --act <find|counter|outward>   dispatch mode (default: find)
  --model <slug>                 openrouter model, overriding $OPENSCHOLAR_MODEL
  --steps <n>                    tool-calling turn ceiling (default: 14)
  --trace <dir>                  write a transcript of every model turn here
  --json                         emit raw event envelopes, one per line

env:
  OPENROUTER_API_KEY             required
  OPENSCHOLAR_TRACE_DIR          default for --trace
  OPENSCHOLAR_CONTACT_EMAIL      puts OpenAlex requests on its polite pool
  SEMANTIC_SCHOLAR_API_KEY       optional, avoids the shared anonymous rate limit";

enum Command {
    Explore(Args),
    /// Retrieval only. Costs nothing and needs no OpenRouter key, so it isolates
    /// "is Semantic Scholar behaving" from "is the agent behaving".
    Search(String),
}

struct Args {
    goal: String,
    act: Act,
    model: Option<String>,
    steps: Option<u32>,
    trace: Option<PathBuf>,
    json: bool,
}

fn parse_args() -> Result<Command> {
    let mut argv = std::env::args().skip(1);

    match argv.next().as_deref() {
        Some("explore") => {}
        Some("search") => {
            let query: Vec<String> = argv.collect();
            if query.is_empty() {
                bail!("no query given\n\n{USAGE}");
            }
            return Ok(Command::Search(query.join(" ")));
        }
        Some("-h") | Some("--help") | None => bail!("{USAGE}"),
        Some(other) => bail!("unknown command '{other}'\n\n{USAGE}"),
    }

    let mut goal = Vec::new();
    let mut act = Act::Find;
    let mut model = None;
    let mut steps = None;
    let mut trace = None;
    let mut json = false;

    while let Some(arg) = argv.next() {
        match arg.as_str() {
            "--act" => {
                act = match argv.next().as_deref() {
                    Some("find") => Act::Find,
                    Some("counter") => Act::Counter,
                    Some("outward") => Act::Outward,
                    other => bail!("--act expects find|counter|outward, got {other:?}"),
                }
            }
            "--model" => model = Some(argv.next().ok_or_else(|| anyhow::anyhow!("--model needs a value"))?),
            "--steps" => {
                let raw = argv.next().ok_or_else(|| anyhow::anyhow!("--steps needs a value"))?;
                steps = Some(raw.parse()?);
            }
            "--trace" => {
                let raw = argv.next().ok_or_else(|| anyhow::anyhow!("--trace needs a directory"))?;
                trace = Some(PathBuf::from(raw));
            }
            "--json" => json = true,
            "-h" | "--help" => bail!("{USAGE}"),
            other if other.starts_with("--") => bail!("unknown option '{other}'\n\n{USAGE}"),
            other => goal.push(other.to_string()),
        }
    }

    if goal.is_empty() {
        bail!("no goal given\n\n{USAGE}");
    }

    Ok(Command::Explore(Args {
        goal: goal.join(" "),
        act,
        model,
        steps,
        trace,
        json,
    }))
}

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "warn,os_agent=info,os_tools=info,os_llm=info".into()),
        )
        .with_writer(std::io::stderr)
        .init();

    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<()> {
    match parse_args()? {
        Command::Search(query) => search(&query).await,
        Command::Explore(args) => explore(args).await,
    }
}

/// Exercise the retrieval chain without involving a model.
async fn search(query: &str) -> Result<()> {
    let source = os_tools::default_source()?;
    let papers = source.search(query, 10, None).await?;
    println!("{} results for \"{query}\" via {}\n", papers.len(), source.name());
    for paper in &papers {
        println!(
            "  {} ({})\n    {}\n    {} · {} cites · {}\n",
            paper.title,
            paper.year.map(|y| y.to_string()).unwrap_or_else(|| "n.d.".into()),
            paper.byline(),
            paper.venue.as_deref().unwrap_or("—"),
            paper.citation_count.unwrap_or(0),
            paper.ids.doi.as_deref().unwrap_or("no doi"),
        );
    }
    Ok(())
}

async fn explore(args: Args) -> Result<()> {
    let mut config = Config::from_env()?;
    if let Some(model) = args.model {
        config.model = model;
    }
    let defaults = RuntimeConfig::default();
    let runtime_config = RuntimeConfig {
        max_steps: args.steps.unwrap_or(defaults.max_steps),
        trace_dir: args.trace.or(defaults.trace_dir),
    };
    if let Some(dir) = &runtime_config.trace_dir {
        eprintln!("transcript: {}/<run id>/transcript.md", dir.display());
    }

    let runtime = os_agent::build(config, runtime_config)?;

    let run_id = runtime
        .start(StartRun {
            goal: args.goal,
            act: args.act,
            max_steps: args.steps,
        })
        .await;

    let Some((backlog, mut live)) = runtime.attach(run_id, 0).await else {
        bail!("run {run_id} vanished before it could be attached to");
    };

    // Same code path a reconnecting mobile client would take: drain what was
    // missed, then follow along.
    for envelope in backlog {
        render(&envelope.event, args.json, envelope.seq);
        if envelope.event.is_terminal() {
            return Ok(());
        }
    }

    loop {
        match live.recv().await {
            Ok(envelope) => {
                render(&envelope.event, args.json, envelope.seq);
                if envelope.event.is_terminal() {
                    return Ok(());
                }
            }
            Err(tokio::sync::broadcast::error::RecvError::Lagged(skipped)) => {
                eprintln!("(dropped {skipped} events — consumer too slow)");
            }
            Err(tokio::sync::broadcast::error::RecvError::Closed) => return Ok(()),
        }
    }
}

fn render(event: &RunEvent, json: bool, seq: u64) {
    if json {
        println!(
            "{}",
            serde_json::to_string(&serde_json::json!({"seq": seq, "event": event}))
                .unwrap_or_default()
        );
        return;
    }

    match event {
        RunEvent::Started { goal, act, model } => {
            println!("── {act} · {model}");
            println!("   {goal}\n");
        }
        RunEvent::Thought { text } => println!("\x1b[2m{text}\x1b[0m\n"),
        RunEvent::ToolCall { name, args, .. } => {
            println!("  → {name} {}", compact(args));
        }
        RunEvent::ToolResult { ok, summary, .. } => {
            let mark = if *ok { "✓" } else { "✗" };
            println!("  {mark} {summary}");
        }
        RunEvent::Candidate(c) => {
            println!(
                "\n  ★ {} ({})\n    {} · {}\n    why:  {}\n    note: {}\n    rel {:.2}  {}\n",
                c.paper.title,
                c.paper.year.map(|y| y.to_string()).unwrap_or_else(|| "n.d.".into()),
                c.paper.byline(),
                c.paper.venue.as_deref().unwrap_or("—"),
                c.why,
                c.agent_note,
                c.relevance,
                c.paper.ids.doi.as_deref().unwrap_or("no doi"),
            );
        }
        RunEvent::Done { reason, steps, candidates } => {
            println!("\n── done: {reason:?} · {steps} steps · {candidates} proposed");
        }
        RunEvent::Failed { message } => println!("\n── failed: {message}"),
    }
}

/// Tool arguments on one line, so the trace stays scannable.
fn compact(args: &serde_json::Value) -> String {
    let text = args.to_string();
    if text.chars().count() <= 120 {
        return text;
    }
    format!("{}…", text.chars().take(120).collect::<String>())
}
