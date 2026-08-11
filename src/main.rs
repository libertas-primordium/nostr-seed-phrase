#![forbid(unsafe_code)]

use std::process::ExitCode;

use nostr_seed_phrase::{
    app::{report_error, run},
    cli,
    terminal::ProductionTerminal,
};

fn main() -> ExitCode {
    let mut terminal = ProductionTerminal;
    let result =
        cli::parse(std::env::args_os().skip(1)).and_then(|command| run(command, &mut terminal));
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            report_error(error, &mut terminal);
            ExitCode::from(error.exit_code())
        }
    }
}
