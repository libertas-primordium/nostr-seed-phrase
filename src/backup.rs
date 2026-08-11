use bip39::{Language, Mnemonic};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use crate::nip19::{Nip19Error, PrivateKeyBytes};

pub const WORD_COUNT: usize = 24;
const MAX_WORD_LENGTH: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupError {
    InvalidWord,
    InvalidChecksum,
    InvalidScalar,
    InternalConsistency,
}

#[derive(Zeroize, ZeroizeOnDrop)]
pub struct SecretWordIndices {
    indices: [u16; WORD_COUNT],
    len: usize,
}

impl SecretWordIndices {
    pub fn new() -> Self {
        Self {
            indices: [0u16; WORD_COUNT],
            len: 0,
        }
    }

    pub fn push(&mut self, index: u16) -> Result<(), BackupError> {
        let slot = self
            .indices
            .get_mut(self.len)
            .ok_or(BackupError::InternalConsistency)?;
        *slot = index;
        self.len += 1;
        Ok(())
    }

    pub fn as_slice(&self) -> Option<&[u16]> {
        self.indices.get(..self.len)
    }

    pub fn accepted_count(&self) -> usize {
        self.len
    }

    pub fn is_complete(&self) -> bool {
        self.len == WORD_COUNT
    }

    pub fn clear_for_restart(&mut self) {
        self.zeroize();
    }

    pub fn is_cleared(&self) -> bool {
        self.len == 0 && self.indices.iter().all(|index| *index == 0)
    }
}

impl Default for SecretWordIndices {
    fn default() -> Self {
        Self::new()
    }
}

pub fn english_word_index(word: &mut String) -> Result<u16, BackupError> {
    if word.is_empty()
        || word.len() > MAX_WORD_LENGTH
        || !word.as_bytes().iter().all(u8::is_ascii_alphabetic)
    {
        return Err(BackupError::InvalidWord);
    }
    word.make_ascii_lowercase();
    Language::English
        .find_word(word)
        .ok_or(BackupError::InvalidWord)
}

pub fn private_key_to_mnemonic(private_key: &PrivateKeyBytes) -> Result<Mnemonic, BackupError> {
    let mnemonic = Mnemonic::from_entropy(private_key.as_bytes())
        .map_err(|_| BackupError::InternalConsistency)?;
    if mnemonic.language() != Language::English || mnemonic.word_count() != WORD_COUNT {
        return Err(BackupError::InternalConsistency);
    }
    Ok(mnemonic)
}

pub fn mnemonic_to_private_key(mnemonic: &Mnemonic) -> Result<PrivateKeyBytes, BackupError> {
    if mnemonic.language() != Language::English || mnemonic.word_count() != WORD_COUNT {
        return Err(BackupError::InternalConsistency);
    }

    let (entropy, entropy_length) = mnemonic.to_entropy_array();
    let entropy = Zeroizing::new(entropy);
    if entropy_length != 32 {
        return Err(BackupError::InternalConsistency);
    }
    let source = entropy
        .get(..entropy_length)
        .ok_or(BackupError::InternalConsistency)?;
    PrivateKeyBytes::from_slice(source).map_err(|error| match error {
        Nip19Error::InvalidScalar => BackupError::InvalidScalar,
        _ => BackupError::InternalConsistency,
    })
}

pub fn mnemonic_from_indices(indices: &SecretWordIndices) -> Result<Mnemonic, BackupError> {
    if !indices.is_complete() {
        return Err(BackupError::InternalConsistency);
    }

    let word_list = Language::English.word_list();
    let mut phrase = Zeroizing::new(String::with_capacity(WORD_COUNT * 9));
    let accepted = indices.as_slice().ok_or(BackupError::InternalConsistency)?;
    for (position, index) in accepted.iter().enumerate() {
        if position != 0 {
            phrase.push(' ');
        }
        let word = word_list
            .get(usize::from(*index))
            .ok_or(BackupError::InternalConsistency)?;
        phrase.push_str(word);
    }

    Mnemonic::parse_in_normalized(Language::English, phrase.as_str()).map_err(|error| match error {
        bip39::Error::InvalidChecksum => BackupError::InvalidChecksum,
        _ => BackupError::InternalConsistency,
    })
}

pub fn mnemonic_matches_indices(mnemonic: &Mnemonic, indices: &SecretWordIndices) -> bool {
    let Some(accepted) = indices.as_slice() else {
        return false;
    };
    mnemonic.word_count() == WORD_COUNT
        && mnemonic
            .word_indices()
            .eq(accepted.iter().map(|index| usize::from(*index)))
}
