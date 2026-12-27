use anyhow::Result;
use clap::{CommandFactory, Parser};
use slayer::cli::{Cli, Cmd};
use slayer::config::{self, Config};
use slayer::{commands, demo};
use std::process::ExitCode;

fn run(cli: Cli) -> Result<ExitCode> {
    // Held until the end, so the pretend home is removed when the demo is over.
    let stage = cli.demo.then(tempdir).transpose()?;
    let mut c = match &stage {
        Some(s) => {
            demo::build(&s.0)?;
            Config::demo(&s.0)
        }
        None => Config::load()?,
    };
    match cli.cmd {
        None if std::io::IsTerminal::is_terminal(&std::io::stdout()) => slayer::tui::run(c).map(|_| ExitCode::SUCCESS),
        None => anyhow::bail!("the full-screen version needs a terminal. For scripts, use `slayer scan`"),
        Some(Cmd::Scan(a)) => commands::run_scan(&c, &a),
        Some(Cmd::Slay(a)) => commands::run_slay(&mut c, &a),
        Some(Cmd::Hunt(a)) => commands::run_hunt(&mut c, &a),
        Some(Cmd::Apps { change }) => commands::run_apps(&mut c, &change),
        Some(Cmd::Rules) => commands::run_rules(&c),
        Some(Cmd::Config) => {
            println!("{}", config::path()?.display());
            Ok(ExitCode::SUCCESS)
        }
        Some(Cmd::Completions { shell }) => {
            clap_complete::generate(shell, &mut Cli::command(), "slayer", &mut std::io::stdout());
            Ok(ExitCode::SUCCESS)
        }
    }
}

struct Stage(std::path::PathBuf);

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn tempdir() -> Result<Stage> {
    let dir = std::env::temp_dir().join(format!("secrets-slayer-demo-{}", std::process::id()));
    std::fs::create_dir(&dir)?;
    Ok(Stage(dir))
}

fn main() -> ExitCode {
    slayer::clean::start();
    match run(Cli::parse()) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("slayer: {e:#}");
            ExitCode::from(3)
        }
    }
}
