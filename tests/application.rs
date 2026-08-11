#![forbid(unsafe_code)]

use std::{collections::VecDeque, ffi::OsString};

use bip39::Mnemonic;
use nostr_seed_phrase::{
    AppError,
    app::{report_error, run},
    cli::{self, Command},
    terminal::{Terminal, TerminalCapabilities, TerminalFailure, VisibleLine},
};
use zeroize::Zeroizing;

const VECTOR_A_NSEC: &str = "nsec1qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqsmhltgl";
const VECTOR_A_NPUB: &str = "npub10xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vqpkge6d";
const VECTOR_C_NPUB: &str = "npub10elfcs4fr0l0r8af98jlmgdh9c8tcxjvz9qkw038js35mp4dma8qzvjptg";
const VECTOR_C_PHRASE: &str = "guitar vital robust adapt already hen style popular gain latin remove pigeon nuclear priority marine force forest twenty kind original minor hold say eight";
const ORDER_HEX: &str = "fffffffffffffffffffffffffffffffebaaedce6af48a03bbfd25e8cd0364141";
const ORDER_PLUS_ONE_HEX: &str = "fffffffffffffffffffffffffffffffebaaedce6af48a03bbfd25e8cd0364142";

enum FakeInput {
    Text(String),
    Failure,
}

struct FakeTerminal {
    capabilities: TerminalCapabilities,
    hidden: VecDeque<FakeInput>,
    visible: VecDeque<FakeInput>,
    stdout: Zeroizing<String>,
    stderr: Zeroizing<String>,
    hidden_reads: usize,
    visible_reads: usize,
    flushes: usize,
    stdout_length_at_visible_read: Option<usize>,
    fail_stdout: bool,
}

impl FakeTerminal {
    fn interactive() -> Self {
        Self {
            capabilities: TerminalCapabilities {
                stdin: true,
                stdout: true,
                stderr: true,
            },
            hidden: VecDeque::new(),
            visible: VecDeque::new(),
            stdout: Zeroizing::new(String::new()),
            stderr: Zeroizing::new(String::new()),
            hidden_reads: 0,
            visible_reads: 0,
            flushes: 0,
            stdout_length_at_visible_read: None,
            fail_stdout: false,
        }
    }

    fn noninteractive() -> Self {
        let mut terminal = Self::interactive();
        terminal.capabilities = TerminalCapabilities {
            stdin: false,
            stdout: false,
            stderr: false,
        };
        terminal
    }

    fn queue_hidden(&mut self, value: &str) {
        self.hidden.push_back(FakeInput::Text(value.to_owned()));
    }

    fn queue_hidden_failure(&mut self) {
        self.hidden.push_back(FakeInput::Failure);
    }

    fn queue_visible(&mut self, value: &str) {
        self.visible.push_back(FakeInput::Text(value.to_owned()));
    }
}

impl Terminal for FakeTerminal {
    fn capabilities(&self) -> TerminalCapabilities {
        self.capabilities
    }

    fn write_stdout(&mut self, text: &str) -> Result<(), TerminalFailure> {
        if self.fail_stdout {
            return Err(TerminalFailure);
        }
        self.stdout.push_str(text);
        Ok(())
    }

    fn write_stderr(&mut self, text: &str) -> Result<(), TerminalFailure> {
        self.stderr.push_str(text);
        Ok(())
    }

    fn flush_stdout(&mut self) -> Result<(), TerminalFailure> {
        self.flushes += 1;
        Ok(())
    }

    fn read_hidden(&mut self) -> Result<Zeroizing<String>, TerminalFailure> {
        self.hidden_reads += 1;
        match self.hidden.pop_front() {
            Some(FakeInput::Text(text)) => Ok(Zeroizing::new(text)),
            Some(FakeInput::Failure) | None => Err(TerminalFailure),
        }
    }

    fn read_visible_line(&mut self) -> Result<VisibleLine, TerminalFailure> {
        self.visible_reads += 1;
        self.stdout_length_at_visible_read = Some(self.stdout.len());
        match self.visible.pop_front() {
            Some(FakeInput::Text(text)) => {
                let terminated = text.ends_with('\n');
                Ok(VisibleLine::new(text, terminated))
            }
            Some(FakeInput::Failure) | None => Err(TerminalFailure),
        }
    }
}

fn vector_a_words() -> Vec<&'static str> {
    let mut words = vec!["abandon"; 23];
    words.push("diesel");
    words
}

fn queue_words(terminal: &mut FakeTerminal, words: impl IntoIterator<Item = impl AsRef<str>>) {
    for word in words {
        terminal.queue_hidden(word.as_ref());
    }
}

fn run_vector_a_import(decision: &str) -> (Result<(), AppError>, FakeTerminal) {
    let mut terminal = FakeTerminal::interactive();
    queue_words(&mut terminal, vector_a_words());
    terminal.queue_visible(decision);
    let result = run(Command::Import, &mut terminal);
    (result, terminal)
}

fn occurrences(haystack: &str, needle: &str) -> usize {
    haystack.match_indices(needle).count()
}

fn hex_32(hex: &str) -> [u8; 32] {
    assert_eq!(hex.len(), 64);
    let mut bytes = [0u8; 32];
    for (position, slot) in bytes.iter_mut().enumerate() {
        let start = position * 2;
        *slot = u8::from_str_radix(&hex[start..start + 2], 16).unwrap();
    }
    bytes
}

fn numbered_words(output: &str) -> Vec<(usize, &str)> {
    output
        .lines()
        .filter_map(|line| {
            let (number, word) = line.trim_start().split_once(". ")?;
            let number = number.parse::<usize>().ok()?;
            Some((number, word))
        })
        .collect()
}

#[test]
fn help_and_version_aliases_work_without_terminals() {
    for argument in ["--help", "-h"] {
        let command = cli::parse([OsString::from(argument)]).unwrap();
        let mut terminal = FakeTerminal::noninteractive();
        assert_eq!(run(command, &mut terminal), Ok(()));
        assert!(terminal.stdout.starts_with("Usage:\n"));
        assert_eq!(terminal.hidden_reads, 0);
    }

    for argument in ["--version", "-V"] {
        let command = cli::parse([OsString::from(argument)]).unwrap();
        let mut terminal = FakeTerminal::noninteractive();
        assert_eq!(run(command, &mut terminal), Ok(()));
        assert_eq!(terminal.stdout.as_str(), "nostr-seed 0.1.0\n");
        assert_eq!(terminal.hidden_reads, 0);
    }
}

#[test]
fn invalid_cli_shapes_fail_without_echoing_values() {
    assert_eq!(
        cli::parse(Vec::<OsString>::new()),
        Err(AppError::InvalidArguments)
    );
    assert_eq!(
        cli::parse([OsString::from("--export"), OsString::from("--import")]),
        Err(AppError::InvalidArguments)
    );
    assert_eq!(
        cli::parse([OsString::from("--export"), OsString::from("--export")]),
        Err(AppError::InvalidArguments)
    );

    for hostile in [
        "--unknown-private-value",
        "positional-secret",
        VECTOR_A_NSEC,
    ] {
        let error = cli::parse([OsString::from(hostile)]).unwrap_err();
        let mut terminal = FakeTerminal::noninteractive();
        report_error(error, &mut terminal);
        assert!(!terminal.stderr.contains(hostile));
        assert_eq!(
            terminal.stderr.as_str(),
            "Error: Invalid command-line arguments. Use --help for usage.\n"
        );
    }
}

#[cfg(unix)]
#[test]
fn invalid_utf8_argument_is_rejected_without_panic_or_echo() {
    use std::os::unix::ffi::OsStringExt;

    let hostile = OsString::from_vec(vec![b'-', b'-', 0xff, b'n', b's', b'e', b'c']);
    let error = cli::parse([hostile]).unwrap_err();
    let mut terminal = FakeTerminal::noninteractive();
    report_error(error, &mut terminal);
    assert_eq!(
        terminal.stderr.as_str(),
        "Error: Invalid command-line arguments. Use --help for usage.\n"
    );
}

#[test]
fn every_secret_mode_requires_each_of_the_three_terminal_streams() {
    for command in [Command::Export, Command::Import] {
        for missing in 0..3 {
            let mut terminal = FakeTerminal::interactive();
            match missing {
                0 => terminal.capabilities.stdin = false,
                1 => terminal.capabilities.stdout = false,
                _ => terminal.capabilities.stderr = false,
            }
            terminal.queue_hidden(VECTOR_A_NSEC);
            let result = run(command, &mut terminal);
            assert_eq!(result, Err(AppError::TerminalRequired));
            assert_eq!(terminal.hidden_reads, 0);
            assert_eq!(terminal.visible_reads, 0);
            assert!(terminal.stdout.is_empty());
            assert!(!terminal.stdout.contains("Nostr private-key backup phrase"));
            assert!(!terminal.stdout.contains(VECTOR_A_NSEC));
        }
    }
}

#[test]
fn export_uses_hidden_input_and_renders_exactly_one_numbered_phrase() {
    let mut terminal = FakeTerminal::interactive();
    terminal.queue_hidden(VECTOR_A_NSEC);
    assert_eq!(run(Command::Export, &mut terminal), Ok(()));

    assert_eq!(terminal.hidden_reads, 1);
    assert_eq!(terminal.visible_reads, 0);
    assert!(terminal.flushes >= 1);
    assert!(
        terminal
            .stdout
            .starts_with("Nostr private key (nsec; input hidden): ")
    );
    assert!(!terminal.stdout.contains(VECTOR_A_NSEC));

    let listing = numbered_words(&terminal.stdout);
    assert_eq!(listing.len(), 24);
    let expected = vector_a_words();
    for (position, ((number, word), expected_word)) in
        listing.iter().zip(expected.iter()).enumerate()
    {
        assert_eq!(*number, position + 1);
        assert_eq!(word, expected_word);
    }
    assert!(!terminal.stdout.contains(&expected.join(" ")));

    let warning = terminal.stdout.find("IMPORTANT: THIS IS").unwrap();
    let first_word = terminal.stdout.find(" 1. abandon").unwrap();
    let last_word = terminal.stdout.find("24. diesel").unwrap();
    let npub = terminal.stdout.find(VECTOR_A_NPUB).unwrap();
    assert!(warning < first_word);
    assert!(first_word < last_word);
    assert!(last_word < npub);
    assert!(terminal.stdout[..first_word].contains("Bitcoin wallet"));
    assert!(terminal.stdout[..first_word].contains("NIP-06"));
    assert!(terminal.stdout.contains("verify the paper copy"));
    assert!(
        terminal
            .stdout
            .contains("Do not destroy or discard the original nsec")
    );
}

#[test]
fn invalid_nsec_fails_without_echoing_or_printing_backup_material() {
    let supplied = "nsec1this-is-not-valid-and-must-not-be-echoed";
    let mut terminal = FakeTerminal::interactive();
    terminal.queue_hidden(supplied);
    let error = run(Command::Export, &mut terminal).unwrap_err();
    report_error(error, &mut terminal);
    assert_eq!(terminal.hidden_reads, 1);
    assert!(!terminal.stdout.contains(supplied));
    assert!(!terminal.stderr.contains(supplied));
    assert!(!terminal.stdout.contains("Nostr private-key backup phrase:"));
    assert!(!terminal.stdout.contains("npub1"));
}

#[test]
fn import_uses_24_hidden_reads_then_one_visible_decision() {
    let (result, terminal) = run_vector_a_import("\n");
    assert_eq!(result, Ok(()));
    assert_eq!(terminal.hidden_reads, 24);
    assert_eq!(terminal.visible_reads, 1);
    assert!(terminal.flushes >= 25);

    let mut previous_end = terminal
        .stdout
        .find("Enter the 24 words from the paper backup.\n")
        .unwrap();
    for position in 1..=24 {
        let prompt = format!("Enter word {position}  (input hidden): ");
        assert_eq!(occurrences(&terminal.stdout, &prompt), 1);
        let relative_position = terminal.stdout[previous_end..].find(&prompt).unwrap();
        previous_end += relative_position + prompt.len();
    }
    let npub_position = terminal.stdout[previous_end..]
        .find("Recovered npub:\n")
        .map(|position| position + previous_end)
        .unwrap();
    let reveal_position = terminal.stdout[npub_position..]
        .find("Type REVEAL to display the recovered nsec")
        .map(|position| position + npub_position)
        .unwrap();
    assert!(previous_end < npub_position);
    assert!(npub_position < reveal_position);
    assert!(
        terminal.stdout_length_at_visible_read.unwrap()
            > reveal_position + "Type REVEAL to display the recovered nsec".len()
    );
    assert!(terminal.stdout.contains(VECTOR_A_NPUB));
    assert!(
        terminal
            .stdout
            .contains("Backup verification completed without displaying the recovered nsec.")
    );
    assert!(!terminal.stdout.contains(VECTOR_A_NSEC));
    assert!(!terminal.stdout.contains("abandon"));
    assert!(!terminal.stdout.contains("diesel"));
}

#[test]
fn invalid_word_reprompts_same_position_without_echo_or_suggestion() {
    let misspelling = "abandno";
    let mut terminal = FakeTerminal::interactive();
    terminal.queue_hidden(misspelling);
    queue_words(&mut terminal, vector_a_words());
    terminal.queue_visible("\n");
    assert_eq!(run(Command::Import, &mut terminal), Ok(()));

    assert_eq!(terminal.hidden_reads, 25);
    assert!(terminal.stdout.contains(
        "Word 1 is not in the BIP39 English word list.\nRe-enter word 1 (input hidden): "
    ));
    assert_eq!(
        occurrences(&terminal.stdout, "Enter word 2  (input hidden):"),
        1
    );
    assert!(!terminal.stdout.contains(misspelling));
    assert!(!terminal.stderr.contains(misspelling));
}

#[test]
fn invalid_checksum_clears_state_and_restarts_from_word_one() {
    let mut terminal = FakeTerminal::interactive();
    queue_words(&mut terminal, vec!["abandon"; 24]);
    queue_words(&mut terminal, VECTOR_C_PHRASE.split(' '));
    terminal.queue_visible("\n");
    assert_eq!(run(Command::Import, &mut terminal), Ok(()));

    assert_eq!(terminal.hidden_reads, 48);
    assert_eq!(terminal.visible_reads, 1);
    assert_eq!(
        occurrences(&terminal.stdout, "Enter word 1  (input hidden):"),
        2
    );
    assert!(terminal.stdout.contains(
        "The 24 words do not pass the BIP39 checksum.\nNo key was recovered. Re-enter the phrase from word 1."
    ));
    assert!(terminal.stdout.contains(VECTOR_C_NPUB));
    assert!(!terminal.stdout.contains(VECTOR_A_NPUB));
    assert!(!terminal.stdout.contains("abandon"));
    assert!(!terminal.stdout.contains(VECTOR_A_NSEC));
}

#[test]
fn checksum_failure_emits_no_key_material_before_the_restarted_read() {
    let submitted_word = "abandon";
    let mut terminal = FakeTerminal::interactive();
    queue_words(&mut terminal, vec![submitted_word; 24]);
    terminal.queue_hidden_failure();

    let error = run(Command::Import, &mut terminal).unwrap_err();
    assert_eq!(error, AppError::HiddenInputFailed);
    assert_eq!(terminal.hidden_reads, 25);
    assert_eq!(terminal.visible_reads, 0);
    assert_eq!(
        occurrences(&terminal.stdout, "Enter word 1  (input hidden):"),
        2
    );
    assert!(terminal.stdout.contains(
        "The 24 words do not pass the BIP39 checksum.\nNo key was recovered. Re-enter the phrase from word 1."
    ));
    assert!(!terminal.stdout.contains(submitted_word));
    assert!(!terminal.stdout.contains("Recovered npub:"));
    assert!(!terminal.stdout.contains("Recovered nsec:"));
    assert!(!terminal.stdout.contains("npub1"));
    assert!(!terminal.stdout.contains("nsec1"));
}

#[test]
fn checksum_valid_zero_scalar_fails_closed_without_identity_or_reveal() {
    let mut words = vec!["abandon"; 23];
    words.push("art");
    let mut terminal = FakeTerminal::interactive();
    queue_words(&mut terminal, words);
    terminal.queue_visible("REVEAL\n");
    let error = run(Command::Import, &mut terminal).unwrap_err();
    assert_eq!(error, AppError::InvalidRecoveredScalar);
    report_error(error, &mut terminal);

    assert_eq!(terminal.hidden_reads, 24);
    assert_eq!(terminal.visible_reads, 0);
    assert!(!terminal.stdout.contains("Recovered npub:"));
    assert!(!terminal.stdout.contains("Recovered nsec:"));
    assert!(!terminal.stdout.contains("npub1"));
    assert!(!terminal.stdout.contains("nsec1"));
    assert!(terminal.stderr.contains("valid BIP39"));
}

#[test]
fn checksum_valid_out_of_range_scalars_never_emit_nsec_or_npub() {
    for entropy in [hex_32(ORDER_HEX), hex_32(ORDER_PLUS_ONE_HEX)] {
        let mnemonic = Mnemonic::from_entropy(&entropy).unwrap();
        let mut terminal = FakeTerminal::interactive();
        queue_words(&mut terminal, mnemonic.words());
        terminal.queue_visible("REVEAL\n");

        let error = run(Command::Import, &mut terminal).unwrap_err();
        assert_eq!(error, AppError::InvalidRecoveredScalar);
        assert_eq!(terminal.hidden_reads, 24);
        assert_eq!(terminal.visible_reads, 0);
        assert!(!terminal.stdout.contains("Recovered npub:"));
        assert!(!terminal.stdout.contains("Recovered nsec:"));
        assert!(!terminal.stdout.contains("npub1"));
        assert!(!terminal.stdout.contains("nsec1"));
    }
}

#[test]
fn exact_reveal_displays_nsec_once_and_only_after_public_identity() {
    let (result, terminal) = run_vector_a_import("REVEAL\n");
    assert_eq!(result, Ok(()));
    assert_eq!(occurrences(&terminal.stdout, VECTOR_A_NSEC), 1);
    assert!(!terminal.stdout.contains("abandon"));
    assert!(!terminal.stdout.contains("diesel"));

    let npub_position = terminal.stdout.find(VECTOR_A_NPUB).unwrap();
    let prompt_position = terminal
        .stdout
        .find("Type REVEAL to display the recovered nsec")
        .unwrap();
    let warning_position = terminal
        .stdout
        .find("WARNING: The recovered nsec controls")
        .unwrap();
    let nsec_position = terminal.stdout.find(VECTOR_A_NSEC).unwrap();
    assert!(npub_position < prompt_position);
    assert!(prompt_position < warning_position);
    assert!(warning_position < nsec_position);

    let before_visible = terminal.stdout_length_at_visible_read.unwrap();
    assert!(!terminal.stdout[..before_visible].contains(VECTOR_A_NSEC));
}

#[test]
fn every_nonexact_reveal_decision_keeps_nsec_hidden() {
    for decision in [
        "\n",
        "reveal\n",
        "Reveal\n",
        " REVEAL\n",
        "REVEAL \n",
        "REVEAL anything\n",
        "YES\n",
        "Y\n",
        "REVEAL",
    ] {
        let (result, terminal) = run_vector_a_import(decision);
        assert_eq!(result, Ok(()), "decision fixture {decision:?}");
        assert!(!terminal.stdout.contains(VECTOR_A_NSEC));
        assert!(!terminal.stdout.contains("Recovered nsec:\n"));
        assert!(terminal.stdout.contains(VECTOR_A_NPUB));
    }
}

#[test]
fn hidden_input_failure_after_partial_phrase_leaks_no_entered_material() {
    let entered = "zoo";
    let mut terminal = FakeTerminal::interactive();
    terminal.queue_hidden(entered);
    terminal.queue_hidden_failure();
    let error = run(Command::Import, &mut terminal).unwrap_err();
    assert_eq!(error, AppError::HiddenInputFailed);
    report_error(error, &mut terminal);
    assert!(!terminal.stdout.contains(entered));
    assert!(!terminal.stderr.contains(entered));
    assert!(!terminal.stdout.contains("npub1"));
    assert!(!terminal.stdout.contains("nsec1"));
}

#[test]
fn visible_input_failure_occurs_only_after_npub_and_never_reveals_nsec() {
    let mut terminal = FakeTerminal::interactive();
    queue_words(&mut terminal, vector_a_words());
    terminal.visible.push_back(FakeInput::Failure);
    let error = run(Command::Import, &mut terminal).unwrap_err();
    assert_eq!(error, AppError::VisibleInputFailed);
    assert!(terminal.stdout.contains(VECTOR_A_NPUB));
    assert!(!terminal.stdout.contains(VECTOR_A_NSEC));
}

#[test]
fn output_failure_fails_closed_before_hidden_input() {
    let mut terminal = FakeTerminal::interactive();
    terminal.fail_stdout = true;
    terminal.queue_hidden(VECTOR_A_NSEC);
    assert_eq!(
        run(Command::Export, &mut terminal),
        Err(AppError::OutputFailed)
    );
    assert_eq!(terminal.hidden_reads, 0);
}
