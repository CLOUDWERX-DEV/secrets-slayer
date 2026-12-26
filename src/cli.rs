//! What can be typed on the command line.

use clap::{Args, Parser, Subcommand, ValueEnum};
use clap_complete::Shell;
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "slayer",
    version,
    about = "Hunts down passwords, API keys and tokens in your AI coding chat logs and X's them out.",
    after_help = "Run it without a command for the full-screen version. Try it safely with `slayer --demo`."
)]
pub struct Cli {
    #[command(subcommand)]
    pub cmd: Option<Cmd>,
    /// Use a pretend home full of made-up secrets, so you can try everything.
    #[arg(long, global = true)]
    pub demo: bool,
}

#[derive(Subcommand)]
pub enum Cmd {
    /// List the secrets in your logs. Values are never printed.
    Scan(ScanArgs),
    /// Replace the secrets in your logs with X's.
    Slay(SlayArgs),
    /// Find one secret you know, asked for at a hidden prompt or read from stdin, and slay every copy.
    Hunt(HuntArgs),
    /// Show the apps, or switch some on or off.
    Apps {
        #[command(subcommand)]
        change: Option<AppsCmd>,
    },
    /// List what it looks for.
    Rules,
    /// Where the settings file is.
    Config,
    /// Print tab completions for your shell.
    Completions { shell: Shell },
}

#[derive(Subcommand)]
pub enum AppsCmd {
    On { apps: Vec<String> },
    Off { apps: Vec<String> },
}

#[derive(Clone, Copy, ValueEnum, PartialEq)]
pub enum Least {
    Sure,
    Likely,
    Maybe,
}

#[derive(Args)]
pub struct ScanArgs {
    /// Only these apps, like `--app claude --app codex`. Counts even for apps that are switched off.
    #[arg(short, long = "app", value_name = "APP")]
    pub apps: Vec<String>,
    /// How sure it has to be.
    #[arg(long, value_enum, default_value = "likely")]
    pub least: Least,
    /// List every place, not just the count.
    #[arg(short, long)]
    pub places: bool,
    /// Print JSON. It has no values in it either.
    #[arg(long)]
    pub json: bool,
    /// Exit with 1 when something is found, for scripts.
    #[arg(long)]
    pub check: bool,
}

#[derive(Args)]
pub struct WipeArgs {
    /// Don't ask first.
    #[arg(short, long)]
    pub yes: bool,
    /// Show what would happen and change nothing.
    #[arg(short = 'n', long)]
    pub dry_run: bool,
    /// Also mask copies that could stop an app from continuing a chat, or that sit in saved copies of your files.
    #[arg(long)]
    pub cursed: bool,
    /// Also change logs that are in use.
    #[arg(long)]
    pub live: bool,
    /// Copy every log to this folder first. Those copies still have the secrets in them!
    #[arg(long, value_name = "FOLDER")]
    pub backup: Option<PathBuf>,
}

#[derive(Args)]
pub struct SlayArgs {
    #[arg(short, long = "app", value_name = "APP")]
    pub apps: Vec<String>,
    #[arg(long, value_enum, default_value = "likely")]
    pub least: Least,
    #[command(flatten)]
    pub wipe: WipeArgs,
}

#[derive(Args)]
pub struct HuntArgs {
    #[arg(short, long = "app", value_name = "APP")]
    pub apps: Vec<String>,
    /// Hunt every value in a .env file instead.
    #[arg(long, value_name = "FILE")]
    pub env: Option<PathBuf>,
    /// Read the secret from stdin, one per line.
    #[arg(long)]
    pub stdin: bool,
    #[command(flatten)]
    pub wipe: WipeArgs,
}
