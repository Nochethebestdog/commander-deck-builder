use clap::{Parser, Subcommand, ValueEnum};

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum Format {
    Moxfield,
    Archidekt,
    Text,
}

#[derive(Debug, Parser)]
#[command(
    name = "commander-deck-builder",
    about = "Build a rough Commander deck"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    Build(BuildArgs),
    Data(DataArgs),
}

#[derive(Debug, Parser)]
pub struct BuildArgs {
    #[arg(long)]
    pub commander: String,
    #[arg(long, value_parser = clap::value_parser!(u8).range(1..=5))]
    pub bracket: u8,
    #[arg(long)]
    pub theme: Option<String>,
    #[arg(long)]
    pub win_condition: Option<String>,
    #[arg(long)]
    pub budget: Option<f64>,
    #[arg(long, default_value = "")]
    pub include: String,
    #[arg(long, default_value = "")]
    pub exclude: String,
    #[arg(long, value_enum, default_value = "text")]
    pub format: Format,
}

#[derive(Debug, Parser)]
pub struct DataArgs {
    #[command(subcommand)]
    pub action: DataAction,
}

#[derive(Debug, Subcommand)]
pub enum DataAction {
    Refresh,
}
