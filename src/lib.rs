#![forbid(unsafe_code)]

pub mod app;
pub mod backup;
pub mod cli;
pub mod nip19;
pub mod terminal;

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppError {
    InvalidArguments,
    TerminalRequired,
    HiddenInputFailed,
    VisibleInputFailed,
    OutputFailed,
    InvalidNsec,
    InvalidNip19Checksum,
    WrongNip19Entity,
    InvalidPrivateScalar,
    InvalidRecoveredScalar,
    InternalConsistency,
}

impl AppError {
    pub const fn user_message(self) -> &'static str {
        match self {
            Self::InvalidArguments => "Invalid command-line arguments. Use --help for usage.",
            Self::TerminalRequired => {
                "Secret input and secret output require interactive terminals on stdin, stdout, and stderr."
            }
            Self::HiddenInputFailed => "Hidden terminal input failed.",
            Self::VisibleInputFailed => "Terminal confirmation input failed.",
            Self::OutputFailed => "Terminal output failed.",
            Self::InvalidNsec => "The supplied nsec is invalid.",
            Self::InvalidNip19Checksum => "The supplied nsec has an invalid NIP-19 checksum.",
            Self::WrongNip19Entity => "The supplied NIP-19 value is not an nsec.",
            Self::InvalidPrivateScalar => "The nsec payload is not a valid Nostr private key.",
            Self::InvalidRecoveredScalar => {
                "The phrase is valid BIP39 but does not encode a valid Nostr private key.\nNo nsec was produced."
            }
            Self::InternalConsistency => "An internal consistency check failed.",
        }
    }

    pub const fn exit_code(self) -> u8 {
        match self {
            Self::InvalidArguments => 2,
            Self::TerminalRequired => 3,
            Self::HiddenInputFailed | Self::VisibleInputFailed | Self::OutputFailed => 4,
            Self::InvalidNsec
            | Self::InvalidNip19Checksum
            | Self::WrongNip19Entity
            | Self::InvalidPrivateScalar
            | Self::InvalidRecoveredScalar => 5,
            Self::InternalConsistency => 70,
        }
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.user_message())
    }
}

impl std::error::Error for AppError {}
