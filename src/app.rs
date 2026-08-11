use zeroize::Zeroizing;

use crate::{
    AppError,
    backup::{
        BackupError, SecretWordIndices, WORD_COUNT, english_word_index, mnemonic_from_indices,
        mnemonic_matches_indices, mnemonic_to_private_key, private_key_to_mnemonic,
    },
    cli::{Command, HELP, VERSION},
    nip19::{
        Nip19Error, PrivateKeyBytes, decode_npub, decode_nsec, derive_npub,
        derive_x_only_public_key, encode_nsec,
    },
    terminal::Terminal,
};

const EXPORT_WARNING: &str = "IMPORTANT: THIS IS A NOSTR PRIVATE-KEY BACKUP PHRASE.\n\nThese 24 words directly encode the private key contained in your nsec.\n\nThey are not a Bitcoin wallet seed and are not a NIP-06 Nostr\nmnemonic. Do not import them into Bitcoin wallet software. A wallet\nmay accept the phrase but will derive entirely unrelated Bitcoin keys.\n\nDo not import the phrase into a Nostr client that performs NIP-06 or\nother mnemonic-based derivation. It will derive an unrelated Nostr\nidentity.\n\nRecover this nsec only with:\n\n    nostr-seed --import\n\nWrite the words on paper in their exact numbered order. Do not\nphotograph, screenshot, upload, email, message, or store them in a\ncloud-synchronized document.\n\nNostr private-key backup phrase:\n\n";

const EXPORT_INSTRUCTIONS: &str = "\nWrite down all 24 words before closing this terminal.\n\nBefore relying on the backup, verify the paper copy by running:\n\n    nostr-seed --import\n\nEnter the words from the paper copy and confirm that the recovered\nnpub exactly matches the npub shown above.\n\nDo not destroy or discard the original nsec until this verification\nhas succeeded.\n";

const IMPORT_INTRO: &str = "Enter the 24 words from the paper backup.\nEach word is entered separately and input is hidden.\n\n";

const REVEAL_PROMPT: &str = "\nConfirm that this is the intended Nostr identity before revealing\nthe private key.\n\nType REVEAL to display the recovered nsec, or press Enter to exit\nwithout displaying it:\n";

const REVEAL_WARNING: &str = "\nWARNING: The recovered nsec controls the Nostr identity and any funds\nor services secured by that same private key. Keep it private.\n\nRecovered nsec:\n";

pub fn run(command: Command, terminal: &mut impl Terminal) -> Result<(), AppError> {
    match command {
        Command::Help => write_stdout(terminal, HELP),
        Command::Version => write_stdout(terminal, VERSION),
        Command::Export | Command::Import => {
            if !terminal.capabilities().all_interactive() {
                return Err(AppError::TerminalRequired);
            }
            match command {
                Command::Export => run_export(terminal),
                Command::Import => run_import(terminal),
                Command::Help | Command::Version => Err(AppError::InternalConsistency),
            }
        }
    }
}

pub fn report_error(error: AppError, terminal: &mut impl Terminal) {
    let _ = terminal.write_stderr("Error: ");
    let _ = terminal.write_stderr(error.user_message());
    let _ = terminal.write_stderr("\n");
}

fn run_export(terminal: &mut impl Terminal) -> Result<(), AppError> {
    prompt(terminal, "Nostr private key (nsec; input hidden): ")?;
    let entered_nsec = terminal
        .read_hidden()
        .map_err(|_| AppError::HiddenInputFailed)?;
    let private_key = decode_nsec(entered_nsec.as_str()).map_err(map_export_nip19_error)?;
    let export = prepare_export(&private_key)?;

    write_stdout(terminal, EXPORT_WARNING)?;
    for (position, word) in export.mnemonic.words().enumerate() {
        let line = Zeroizing::new(format!("{:>2}. {word}\n", position + 1));
        write_stdout(terminal, line.as_str())?;
    }
    write_stdout(terminal, "\nExpected npub:\n")?;
    write_stdout(terminal, export.npub.as_str())?;
    write_stdout(terminal, "\n")?;
    write_stdout(terminal, EXPORT_INSTRUCTIONS)
}

fn run_import(terminal: &mut impl Terminal) -> Result<(), AppError> {
    write_stdout(terminal, IMPORT_INTRO)?;
    let recovered = loop {
        let mut indices = SecretWordIndices::new();
        for position in 1..=WORD_COUNT {
            if indices.accepted_count() + 1 != position {
                return Err(AppError::InternalConsistency);
            }
            let prompt_text = Zeroizing::new(format!("Enter word {position}  (input hidden): "));
            prompt(terminal, prompt_text.as_str())?;
            loop {
                let mut word = terminal
                    .read_hidden()
                    .map_err(|_| AppError::HiddenInputFailed)?;
                match english_word_index(&mut word) {
                    Ok(index) => {
                        indices
                            .push(index)
                            .map_err(|_| AppError::InternalConsistency)?;
                        break;
                    }
                    Err(BackupError::InvalidWord) => {
                        let message = Zeroizing::new(format!(
                            "Word {position} is not in the BIP39 English word list.\nRe-enter word {position} (input hidden): "
                        ));
                        prompt(terminal, message.as_str())?;
                    }
                    Err(_) => return Err(AppError::InternalConsistency),
                }
            }
        }

        match recover_import(&indices) {
            Ok(material) => break material,
            Err(ImportRecoveryError::Checksum) => {
                indices.clear_for_restart();
                if !indices.is_cleared() {
                    return Err(AppError::InternalConsistency);
                }
                write_stdout(
                    terminal,
                    "\nThe 24 words do not pass the BIP39 checksum.\nNo key was recovered. Re-enter the phrase from word 1.\n\n",
                )?;
            }
            Err(ImportRecoveryError::InvalidScalar) => {
                return Err(AppError::InvalidRecoveredScalar);
            }
            Err(ImportRecoveryError::Internal) => {
                return Err(AppError::InternalConsistency);
            }
        }
    };

    write_stdout(terminal, "\nRecovered npub:\n")?;
    write_stdout(terminal, recovered.npub.as_str())?;
    write_stdout(terminal, "\n")?;
    prompt(terminal, REVEAL_PROMPT)?;
    let decision = terminal
        .read_visible_line()
        .map_err(|_| AppError::VisibleInputFailed)?;

    if decision.is_exact_reveal() {
        write_stdout(terminal, REVEAL_WARNING)?;
        write_stdout(terminal, recovered.nsec.as_str())?;
        write_stdout(terminal, "\n")?;
    } else if decision.is_empty() {
        write_stdout(
            terminal,
            "\nBackup verification completed without displaying the recovered nsec.\n",
        )?;
    } else {
        write_stdout(terminal, "\nThe recovered nsec was not displayed.\n")?;
    }
    Ok(())
}

struct ExportMaterial {
    mnemonic: bip39::Mnemonic,
    npub: String,
}

fn prepare_export(private_key: &PrivateKeyBytes) -> Result<ExportMaterial, AppError> {
    let initial_npub = derive_npub(private_key).map_err(map_internal_nip19_error)?;
    let mnemonic =
        private_key_to_mnemonic(private_key).map_err(|_| AppError::InternalConsistency)?;
    if mnemonic.word_count() != WORD_COUNT {
        return Err(AppError::InternalConsistency);
    }
    let recovered =
        mnemonic_to_private_key(&mnemonic).map_err(|_| AppError::InternalConsistency)?;
    if recovered.as_bytes() != private_key.as_bytes() {
        return Err(AppError::InternalConsistency);
    }

    let canonical_nsec = encode_nsec(&recovered).map_err(map_internal_nip19_error)?;
    if canonical_nsec.as_bytes().iter().any(u8::is_ascii_uppercase) {
        return Err(AppError::InternalConsistency);
    }
    let round_tripped = decode_nsec(canonical_nsec.as_str()).map_err(map_internal_nip19_error)?;
    if round_tripped.as_bytes() != private_key.as_bytes() {
        return Err(AppError::InternalConsistency);
    }
    let recovered_npub = derive_npub(&recovered).map_err(map_internal_nip19_error)?;
    if recovered_npub != initial_npub {
        return Err(AppError::InternalConsistency);
    }
    let public_bytes = decode_npub(&recovered_npub).map_err(map_internal_nip19_error)?;
    let expected_public = derive_x_only_public_key(&recovered).map_err(map_internal_nip19_error)?;
    if public_bytes != expected_public {
        return Err(AppError::InternalConsistency);
    }

    Ok(ExportMaterial {
        mnemonic,
        npub: initial_npub,
    })
}

struct RecoveredMaterial {
    nsec: Zeroizing<String>,
    npub: String,
}

enum ImportRecoveryError {
    Checksum,
    InvalidScalar,
    Internal,
}

fn recover_import(indices: &SecretWordIndices) -> Result<RecoveredMaterial, ImportRecoveryError> {
    let mnemonic = mnemonic_from_indices(indices).map_err(|error| match error {
        BackupError::InvalidChecksum => ImportRecoveryError::Checksum,
        _ => ImportRecoveryError::Internal,
    })?;
    if mnemonic.word_count() != WORD_COUNT {
        return Err(ImportRecoveryError::Internal);
    }
    let private_key = mnemonic_to_private_key(&mnemonic).map_err(|error| match error {
        BackupError::InvalidScalar => ImportRecoveryError::InvalidScalar,
        _ => ImportRecoveryError::Internal,
    })?;

    let recreated =
        private_key_to_mnemonic(&private_key).map_err(|_| ImportRecoveryError::Internal)?;
    if !mnemonic_matches_indices(&recreated, indices) {
        return Err(ImportRecoveryError::Internal);
    }

    let nsec = encode_nsec(&private_key).map_err(|_| ImportRecoveryError::Internal)?;
    if nsec.as_bytes().iter().any(u8::is_ascii_uppercase) {
        return Err(ImportRecoveryError::Internal);
    }
    let round_tripped = decode_nsec(nsec.as_str()).map_err(|_| ImportRecoveryError::Internal)?;
    if round_tripped.as_bytes() != private_key.as_bytes() {
        return Err(ImportRecoveryError::Internal);
    }

    let npub = derive_npub(&private_key).map_err(|_| ImportRecoveryError::Internal)?;
    let round_trip_npub = derive_npub(&round_tripped).map_err(|_| ImportRecoveryError::Internal)?;
    if npub != round_trip_npub {
        return Err(ImportRecoveryError::Internal);
    }
    let decoded_public = decode_npub(&npub).map_err(|_| ImportRecoveryError::Internal)?;
    let expected_public =
        derive_x_only_public_key(&private_key).map_err(|_| ImportRecoveryError::Internal)?;
    if decoded_public != expected_public {
        return Err(ImportRecoveryError::Internal);
    }

    Ok(RecoveredMaterial { nsec, npub })
}

fn prompt(terminal: &mut impl Terminal, text: &str) -> Result<(), AppError> {
    terminal
        .write_stdout(text)
        .map_err(|_| AppError::OutputFailed)?;
    terminal.flush_stdout().map_err(|_| AppError::OutputFailed)
}

fn write_stdout(terminal: &mut impl Terminal, text: &str) -> Result<(), AppError> {
    terminal
        .write_stdout(text)
        .map_err(|_| AppError::OutputFailed)
}

fn map_export_nip19_error(error: Nip19Error) -> AppError {
    match error {
        Nip19Error::InvalidChecksum => AppError::InvalidNip19Checksum,
        Nip19Error::WrongEntity => AppError::WrongNip19Entity,
        Nip19Error::InvalidScalar => AppError::InvalidPrivateScalar,
        Nip19Error::InvalidEncoding | Nip19Error::WrongLength => AppError::InvalidNsec,
        Nip19Error::InternalEncoding => AppError::InternalConsistency,
    }
}

fn map_internal_nip19_error(_error: Nip19Error) -> AppError {
    AppError::InternalConsistency
}
