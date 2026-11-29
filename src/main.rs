mod cli;
mod data;
mod deck;
mod export;
mod facts;
mod model;
mod web;

use clap::Parser;
use cli::{BuildArgs, Cli, Command, DataAction};
use model::DeckRequest;

fn split_list(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_string)
        .collect()
}

fn run_build(args: BuildArgs) {
    let request = DeckRequest {
        commander: args.commander,
        bracket: args.bracket,
        theme: args.theme,
        win_condition: args.win_condition,
        budget: args.budget,
        include: split_list(&args.include),
        exclude: split_list(&args.exclude),
    };
    let deck = deck::build(&request);
    export::print_deck(&deck, args.format);
}

fn main() {
    let cli = Cli::parse();
    match cli.command {
        None => {
            let runtime = match tokio::runtime::Runtime::new() {
                Ok(runtime) => runtime,
                Err(error) => {
                    eprintln!("Web runtime failed: {error}");
                    return;
                }
            };
            if let Err(error) = runtime.block_on(web::run()) {
                eprintln!("Web UI failed: {error}");
            }
        }
        Some(Command::Build(args)) => run_build(args),
        Some(Command::Data(data)) => match data.action {
            DataAction::Refresh => match data::refresh() {
                Ok(path) => println!("Refreshed Scryfall cache: {}", path.display()),
                Err(error) => eprintln!("Refresh failed: {error}"),
            },
        },
    }
}
