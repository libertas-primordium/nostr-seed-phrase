use std::ffi::{OsStr, OsString};

use crate::AppError;

pub const HELP: &str = "Usage:\n  nostr-seed --export\n  nostr-seed --import\n  nostr-seed --help\n  nostr-seed --version\n\n  --export    Convert an existing nsec to a 24-word backup phrase\n  --import    Recover and verify an nsec from a 24-word backup phrase\n\nSecrets are accepted only through hidden interactive prompts.\n";

pub const VERSION: &str = concat!("nostr-seed ", env!("CARGO_PKG_VERSION"), "\n");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Export,
    Import,
    Help,
    Version,
}

pub fn parse<I>(arguments: I) -> Result<Command, AppError>
where
    I: IntoIterator<Item = OsString>,
{
    let mut arguments = arguments.into_iter();
    let argument = arguments.next().ok_or(AppError::InvalidArguments)?;
    if arguments.next().is_some() {
        return Err(AppError::InvalidArguments);
    }

    match argument.as_os_str() {
        value if value == OsStr::new("--export") => Ok(Command::Export),
        value if value == OsStr::new("--import") => Ok(Command::Import),
        value if value == OsStr::new("--help") || value == OsStr::new("-h") => Ok(Command::Help),
        value if value == OsStr::new("--version") || value == OsStr::new("-V") => {
            Ok(Command::Version)
        }
        _ => Err(AppError::InvalidArguments),
    }
}
