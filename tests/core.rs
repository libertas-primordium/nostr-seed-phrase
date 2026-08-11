#![forbid(unsafe_code)]

use bech32::{Bech32, Bech32m, Hrp, encode, primitives::decode::CheckedHrpstring};
use bip39::{Language, Mnemonic};
use nostr_seed_phrase::{
    backup::{
        BackupError, SecretWordIndices, english_word_index, mnemonic_from_indices,
        mnemonic_matches_indices, mnemonic_to_private_key, private_key_to_mnemonic,
    },
    nip19::{
        Nip19Error, PrivateKeyBytes, decode_npub, decode_nsec, derive_npub,
        derive_x_only_public_key, encode_nsec,
    },
};

const VECTOR_A_NSEC: &str = "nsec1qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqsmhltgl";
const VECTOR_A_NPUB: &str = "npub10xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vqpkge6d";
const VECTOR_A_HEX: &str = "0000000000000000000000000000000000000000000000000000000000000001";

const VECTOR_B_NSEC: &str = "nsec1qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqrqlcx5qx";
const VECTOR_B_NPUB: &str = "npub1lluhh4t4tmh2ggz98g2r25346wp0v3e0s452rze0q4apgcpfw4tqf7pfhd";
const VECTOR_B_HEX: &str = "0000000000000000000000000000000000000000000000000000000000000006";

const VECTOR_C_NSEC: &str = "nsec1vl029mgpspedva04g90vltkh6fvh240zqtv9k0t9af8935ke9laqsnlfe5";
const VECTOR_C_NPUB: &str = "npub10elfcs4fr0l0r8af98jlmgdh9c8tcxjvz9qkw038js35mp4dma8qzvjptg";
const VECTOR_C_HEX: &str = "67dea2ed018072d675f5415ecfaed7d2597555e202d85b3d65ea4e58d2d92ffa";
const VECTOR_C_PHRASE: &str = "guitar vital robust adapt already hen style popular gain latin remove pigeon nuclear priority marine force forest twenty kind original minor hold say eight";

const ORDER_HEX: &str = "fffffffffffffffffffffffffffffffebaaedce6af48a03bbfd25e8cd0364141";
const ORDER_PLUS_ONE_HEX: &str = "fffffffffffffffffffffffffffffffebaaedce6af48a03bbfd25e8cd0364142";
const ORDER_MINUS_ONE_HEX: &str =
    "fffffffffffffffffffffffffffffffebaaedce6af48a03bbfd25e8cd0364140";

fn vector_a_phrase() -> String {
    let mut words = vec!["abandon"; 23];
    words.push("diesel");
    words.join(" ")
}

fn vector_b_phrase() -> String {
    let mut words = vec!["abandon"; 23];
    words.push("surface");
    words.join(" ")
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

fn indices_for_phrase(phrase: &str) -> SecretWordIndices {
    let mut indices = SecretWordIndices::new();
    for word in phrase.split(' ') {
        let index = Language::English.find_word(word).unwrap();
        indices.push(index).unwrap();
    }
    indices
}

fn assert_vector(nsec: &str, hex: &str, phrase: &str, npub: &str) {
    let private_key = decode_nsec(nsec).unwrap();
    assert_eq!(*private_key.as_bytes(), hex_32(hex));

    let mnemonic = private_key_to_mnemonic(&private_key).unwrap();
    assert_eq!(mnemonic.language(), Language::English);
    assert_eq!(mnemonic.word_count(), 24);
    assert_eq!(mnemonic.words().collect::<Vec<_>>().join(" "), phrase);
    assert_eq!(derive_npub(&private_key).unwrap(), npub);
    assert_eq!(encode_nsec(&private_key).unwrap().as_str(), nsec);

    let reparsed = Mnemonic::parse_in_normalized(Language::English, phrase).unwrap();
    let recovered = mnemonic_to_private_key(&reparsed).unwrap();
    assert_eq!(recovered.as_bytes(), private_key.as_bytes());
    assert_eq!(encode_nsec(&recovered).unwrap().as_str(), nsec);
    assert_eq!(derive_npub(&recovered).unwrap(), npub);
}

#[test]
fn immutable_vector_a_maps_exactly_in_both_directions() {
    assert_vector(
        VECTOR_A_NSEC,
        VECTOR_A_HEX,
        &vector_a_phrase(),
        VECTOR_A_NPUB,
    );
}

#[test]
fn immutable_vector_b_preserves_odd_y_scalar_six() {
    assert_vector(
        VECTOR_B_NSEC,
        VECTOR_B_HEX,
        &vector_b_phrase(),
        VECTOR_B_NPUB,
    );
    let private_key = decode_nsec(VECTOR_B_NSEC).unwrap();
    assert_eq!(private_key.as_bytes()[31], 6);
    assert!(private_key.as_bytes()[..31].iter().all(|byte| *byte == 0));
}

#[test]
fn immutable_vector_c_maps_exactly_in_both_directions() {
    assert_vector(VECTOR_C_NSEC, VECTOR_C_HEX, VECTOR_C_PHRASE, VECTOR_C_NPUB);
}

#[test]
fn export_is_direct_deterministic_32_byte_entropy_mapping() {
    let private_key = decode_nsec(VECTOR_A_NSEC).unwrap();
    let first = private_key_to_mnemonic(&private_key).unwrap();
    let second = private_key_to_mnemonic(&private_key).unwrap();
    assert_eq!(first.word_count(), 24);
    assert_eq!(first.language(), Language::English);
    assert_eq!(
        first.word_indices().collect::<Vec<_>>(),
        second.word_indices().collect::<Vec<_>>()
    );

    let reparsed = Mnemonic::parse_in_normalized(
        Language::English,
        &first.words().collect::<Vec<_>>().join(" "),
    )
    .unwrap();
    let (entropy, length) = reparsed.to_entropy_array();
    assert_eq!(length, 32);
    assert_eq!(&entropy[..length], private_key.as_bytes());
}

#[test]
fn imported_uppercase_words_normalize_to_the_same_key() {
    let mut indices = SecretWordIndices::new();
    for word in vector_a_phrase().split(' ') {
        let mut uppercase = word.to_ascii_uppercase();
        indices
            .push(english_word_index(&mut uppercase).unwrap())
            .unwrap();
    }
    let mnemonic = mnemonic_from_indices(&indices).unwrap();
    let private_key = mnemonic_to_private_key(&mnemonic).unwrap();
    assert_eq!(encode_nsec(&private_key).unwrap().as_str(), VECTOR_A_NSEC);
}

#[test]
fn canonical_encodings_are_lowercase_bech32_and_round_trip() {
    let private_key = decode_nsec(VECTOR_B_NSEC).unwrap();
    let nsec = encode_nsec(&private_key).unwrap();
    let npub = derive_npub(&private_key).unwrap();
    assert_eq!(nsec.as_str(), nsec.to_ascii_lowercase());
    assert_eq!(npub, npub.to_ascii_lowercase());
    assert!(CheckedHrpstring::new::<Bech32>(&nsec).is_ok());
    assert!(CheckedHrpstring::new::<Bech32m>(&nsec).is_err());
    assert_eq!(
        decode_nsec(&nsec).unwrap().as_bytes(),
        private_key.as_bytes()
    );
    assert_eq!(
        decode_npub(&npub).unwrap(),
        derive_x_only_public_key(&private_key).unwrap()
    );
}

#[test]
fn maximum_valid_scalar_is_accepted() {
    let private_key = PrivateKeyBytes::from_array(hex_32(ORDER_MINUS_ONE_HEX)).unwrap();
    let mnemonic = private_key_to_mnemonic(&private_key).unwrap();
    let recovered = mnemonic_to_private_key(&mnemonic).unwrap();
    assert_eq!(recovered.as_bytes(), private_key.as_bytes());
    assert!(decode_nsec(&encode_nsec(&private_key).unwrap()).is_ok());
}

#[test]
fn strict_nsec_rejects_bad_checksum_and_bech32m() {
    let mut bad_checksum = VECTOR_A_NSEC.to_owned();
    bad_checksum.pop();
    bad_checksum.push('q');
    assert!(matches!(
        decode_nsec(&bad_checksum),
        Err(Nip19Error::InvalidChecksum)
    ));

    let bech32m = "nsec1qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqswt08da";
    assert!(CheckedHrpstring::new::<Bech32m>(bech32m).is_ok());
    assert!(matches!(
        decode_nsec(bech32m),
        Err(Nip19Error::InvalidChecksum)
    ));
}

#[test]
fn strict_nsec_rejects_wrong_hrps() {
    assert!(matches!(
        decode_nsec(VECTOR_A_NPUB),
        Err(Nip19Error::WrongEntity)
    ));
    for hrp in ["note", "secret", "x"] {
        let encoded = encode::<Bech32>(Hrp::parse(hrp).unwrap(), &hex_32(VECTOR_A_HEX)).unwrap();
        assert!(matches!(
            decode_nsec(&encoded),
            Err(Nip19Error::WrongEntity)
        ));
    }
}

#[test]
fn strict_nsec_rejects_wrong_payload_lengths() {
    for payload in [vec![], vec![1u8; 31], vec![1u8; 33]] {
        let encoded = encode::<Bech32>(Hrp::parse("nsec").unwrap(), &payload).unwrap();
        assert!(matches!(
            decode_nsec(&encoded),
            Err(Nip19Error::WrongLength)
        ));
    }
}

#[test]
fn strict_nsec_rejects_invalid_scalar_boundaries() {
    for bytes in [[0u8; 32], hex_32(ORDER_HEX), hex_32(ORDER_PLUS_ONE_HEX)] {
        let encoded = encode::<Bech32>(Hrp::parse("nsec").unwrap(), &bytes).unwrap();
        assert!(matches!(
            decode_nsec(&encoded),
            Err(Nip19Error::InvalidScalar)
        ));
    }
}

#[test]
fn strict_nsec_rejects_malformed_case_whitespace_suffix_and_size() {
    let mut malformed = VECTOR_A_NSEC.to_owned();
    malformed.replace_range(10..11, "!");
    assert!(decode_nsec(&malformed).is_err());

    let mut mixed_case = VECTOR_A_NSEC.to_owned();
    mixed_case.replace_range(0..1, "N");
    assert!(matches!(
        decode_nsec(&mixed_case),
        Err(Nip19Error::InvalidEncoding)
    ));
    assert!(decode_nsec(&format!(" {VECTOR_A_NSEC}")).is_err());
    assert!(decode_nsec(&format!("{VECTOR_A_NSEC} ")).is_err());
    assert!(
        decode_nsec(&format!(
            "{} {}",
            &VECTOR_A_NSEC[..20],
            &VECTOR_A_NSEC[20..]
        ))
        .is_err()
    );
    assert!(decode_nsec(&format!("{VECTOR_A_NSEC}suffix")).is_err());
    assert!(matches!(
        decode_nsec(&"q".repeat(129)),
        Err(Nip19Error::InvalidEncoding)
    ));
}

#[test]
fn strict_nsec_accepts_uppercase_and_canonicalizes_lowercase() {
    let uppercase = VECTOR_A_NSEC.to_ascii_uppercase();
    let private_key = decode_nsec(&uppercase).unwrap();
    assert_eq!(encode_nsec(&private_key).unwrap().as_str(), VECTOR_A_NSEC);
}

#[test]
fn strict_nsec_rejects_nonzero_padding_even_with_valid_checksum() {
    let noncanonical = "nsec1qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq3xpt74d";
    assert!(matches!(
        decode_nsec(noncanonical),
        Err(Nip19Error::InvalidEncoding)
    ));
}

#[test]
fn word_validation_accepts_only_single_ascii_english_words() {
    let mut lowercase = "abandon".to_owned();
    let mut uppercase = "ZOO".to_owned();
    assert_eq!(english_word_index(&mut lowercase).unwrap(), 0);
    assert_eq!(english_word_index(&mut uppercase).unwrap(), 2047);
    assert_eq!(uppercase, "zoo");

    for invalid in [
        "abandno",
        "aban-don",
        "word1",
        "",
        " abandon",
        "abandon ",
        "aban don",
        "abandon ability",
        "ábaco",
        "аbandon",
    ] {
        let mut word = invalid.to_owned();
        assert_eq!(english_word_index(&mut word), Err(BackupError::InvalidWord));
    }
}

#[test]
fn checksum_invalid_words_are_individually_valid_but_phrase_is_rejected() {
    let phrase = vec!["abandon"; 24].join(" ");
    let indices = indices_for_phrase(&phrase);
    assert!(indices.is_complete());
    assert!(indices.as_slice().unwrap().iter().all(|index| *index == 0));
    assert!(matches!(
        mnemonic_from_indices(&indices),
        Err(BackupError::InvalidChecksum)
    ));
}

#[test]
fn checksum_valid_invalid_scalars_are_rejected_after_mnemonic_validation() {
    let zero_phrase = format!("{} art", vec!["abandon"; 23].join(" "));
    let zero_mnemonic = Mnemonic::parse_in_normalized(Language::English, &zero_phrase).unwrap();
    assert!(matches!(
        mnemonic_to_private_key(&zero_mnemonic),
        Err(BackupError::InvalidScalar)
    ));

    for bytes in [hex_32(ORDER_HEX), hex_32(ORDER_PLUS_ONE_HEX)] {
        let mnemonic = Mnemonic::from_entropy(&bytes).unwrap();
        assert!(matches!(
            mnemonic_to_private_key(&mnemonic),
            Err(BackupError::InvalidScalar)
        ));
    }
}

#[test]
fn recreated_mnemonic_indices_must_match_entered_sequence() {
    let indices = indices_for_phrase(VECTOR_C_PHRASE);
    let mnemonic = mnemonic_from_indices(&indices).unwrap();
    assert!(mnemonic_matches_indices(&mnemonic, &indices));

    let other = indices_for_phrase(&vector_a_phrase());
    assert!(!mnemonic_matches_indices(&mnemonic, &other));
}

#[test]
fn accepted_word_indices_are_explicitly_zeroized_for_restart() {
    let mut indices = SecretWordIndices::new();
    indices.push(2047).unwrap();
    indices.push(42).unwrap();
    assert!(!indices.is_cleared());
    indices.clear_for_restart();
    assert!(indices.is_cleared());
    assert!(indices.as_slice().unwrap().is_empty());
}
