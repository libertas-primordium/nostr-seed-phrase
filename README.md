# nostr-seed-phrase

## Purpose

`nostr-seed-phrase` is a small offline utility that converts one existing Nostr `nsec` into a paper-friendly, 24-word **Nostr private-key backup phrase** and recovers that exact `nsec` later. It does not generate a key, create a deterministic wallet, contact a network, or store anything. During export and recovery it displays the corresponding `npub` so you can verify the Nostr identity.

The Cargo package and repository are named `nostr-seed-phrase`; the installed executable is `nostr-seed`.

## Critical Format Warning

**This is a reversible backup encoding of one raw Nostr private key, not a deterministic-wallet seed.**

The 24 words come from the English BIP39 word list and form a syntactically valid BIP39 mnemonic. The words directly encode the raw 32-byte private scalar from the `nsec`, plus the standard BIP39 checksum. This tool deliberately does not perform the normal BIP39 seed step.

Bitcoin wallet software may accept the phrase but will derive unrelated Bitcoin keys. NIP-06 or other mnemonic-deriving Nostr software may also accept it but will derive an unrelated Nostr identity. Recover it only with:

```text
nostr-seed --import
```

Do not add a BIP39 passphrase. Passphrases are unsupported and would change the meaning in unrelated wallet software.

## Build

Use stable Rust 1.85 or newer:

```bash
cargo build --locked --release
```

Run from the repository:

```bash
./target/release/nostr-seed --export
./target/release/nostr-seed --import
```

## Install

To install for the current user from this checked-out source:

```bash
cargo install --locked --path . --root "$HOME"
command -v nostr-seed
nostr-seed --version
```

This normally installs the executable as `$HOME/bin/nostr-seed` when `$HOME/bin` is in `PATH`.

## Export a Backup Phrase

1. Run `nostr-seed --export`.
2. Enter the existing `nsec` at the hidden prompt.
3. Write all 24 numbered words on paper in exact order.
4. Record or independently retain the displayed `npub`.
5. Do not photograph or cloud-store the phrase.
6. Do not discard the existing `nsec` yet.
7. Verify the paper copy through the import flow.

The utility never prints the entered `nsec` during export.

## Verify and Recover a Backup

1. Run `nostr-seed --import`.
2. Enter one word at each hidden prompt.
3. Correct reported misspellings at the same word number.
4. If checksum validation fails, re-enter the phrase from word 1.
5. Compare the recovered `npub` exactly with the intended identity.
6. Press Enter to finish verification without revealing the `nsec`.
7. Type exact, case-sensitive `REVEAL` only when the `nsec` must be displayed.

No other spelling, added space, or extra text passes the reveal gate.

## Why the npub Check Matters

The BIP39 checksum catches many transcription errors, but it is not an identity label. A different checksum-valid 24-word phrase can encode another valid private key. Comparing the recovered `npub` confirms which Nostr identity was recovered. Do not use the recovered `nsec` if the `npub` differs from the intended identity.

## Security

An `nsec` and its 24-word Nostr private-key backup phrase grant equivalent private authority. Anyone who obtains either can control the identity and anything secured by that key. Never send either through chat, email, an issue report, or a website. Prefer a trusted offline computer.

The program requires interactive terminals for standard input, standard output, and standard error. Secret entry is hidden, but displayed backup words and a deliberately revealed `nsec` can remain in terminal scrollback. A clipboard used manually can retain secrets. Avoid screenshots and shell transcription, and close the terminal after use.

Memory zeroization is a best-effort reduction of ordinary in-process retention, not a guarantee. It cannot defeat a compromised operating system, a keylogger, screen capture, terminal scrollback, clipboard history, swap, compiler-created copies, core dumps, hardware inspection, malicious dependencies, or a malicious binary.

## Technical Format

The mapping is exact and reversible:

```text
NIP-19 Bech32 nsec
  -> exactly 32 raw private-scalar bytes
  -> 256 bits of BIP39 entropy + 8 checksum bits
  -> exactly 24 English BIP39 words
```

Recovery performs the inverse, validates the BIP39 checksum and secp256k1 scalar, and emits a canonical lowercase NIP-19 Bech32 `nsec`. The displayed `npub` encodes the 32-byte BIP340 x-only secp256k1 public key; Y parity does not alter the backed-up private scalar.

There is no BIP39 seed conversion, PBKDF2, BIP32, derivation path, NIP-06 derivation, key generation, passphrase, networking, or persistent storage.

## Limitations and Disclaimer

This is experimental software. Verify the source and build it yourself. It comes with no warranty and is used entirely at your own risk. Contributors are not responsible for lost identities, lost funds, incorrect transcription, malware, privacy loss, incompatible software, or operational errors.

The test suite contains published or clearly synthetic private-key fixtures. They are intentionally insecure. Never use those fixtures for an actual identity or funds.

## Development

Run the local quality gates with:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets --all-features
cargo test --release --all-targets --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features
cargo audit
```

The application is intentionally synchronous and has no network, wallet, logging, telemetry, clipboard, configuration, or secret-file subsystem.

## License

MIT. See [LICENSE](LICENSE).
