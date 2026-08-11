use bech32::{Bech32, ByteIterExt, Hrp, encode, primitives::decode::CheckedHrpstring};
use secp256k1::{PublicKey, Secp256k1, SecretKey};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

const MAX_NSEC_LENGTH: usize = 128;
const PRIVATE_KEY_LENGTH: usize = 32;
const NSEC_HRP: Hrp = Hrp::parse_unchecked("nsec");
const NPUB_HRP: Hrp = Hrp::parse_unchecked("npub");

#[derive(Zeroize, ZeroizeOnDrop)]
pub struct PrivateKeyBytes([u8; PRIVATE_KEY_LENGTH]);

impl PrivateKeyBytes {
    pub fn from_array(bytes: [u8; PRIVATE_KEY_LENGTH]) -> Result<Self, Nip19Error> {
        let private_key = Self(bytes);
        validate_scalar(private_key.as_bytes())?;
        Ok(private_key)
    }

    pub fn from_slice(bytes: &[u8]) -> Result<Self, Nip19Error> {
        if bytes.len() != PRIVATE_KEY_LENGTH {
            return Err(Nip19Error::WrongLength);
        }
        let mut private_key = Self([0u8; PRIVATE_KEY_LENGTH]);
        private_key.0.copy_from_slice(bytes);
        validate_scalar(private_key.as_bytes())?;
        Ok(private_key)
    }

    pub fn as_bytes(&self) -> &[u8; PRIVATE_KEY_LENGTH] {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nip19Error {
    InvalidEncoding,
    InvalidChecksum,
    WrongEntity,
    WrongLength,
    InvalidScalar,
    InternalEncoding,
}

pub fn decode_nsec(encoded: &str) -> Result<PrivateKeyBytes, Nip19Error> {
    if encoded.len() > MAX_NSEC_LENGTH {
        return Err(Nip19Error::InvalidEncoding);
    }

    let checked = CheckedHrpstring::new::<Bech32>(encoded).map_err(|error| match error {
        bech32::primitives::decode::CheckedHrpstringError::Checksum(_) => {
            Nip19Error::InvalidChecksum
        }
        _ => Nip19Error::InvalidEncoding,
    })?;

    if checked.hrp() != NSEC_HRP {
        return Err(Nip19Error::WrongEntity);
    }

    let mut bytes = ZeroizingArray::new();
    let mut length = 0usize;
    for byte in checked.byte_iter() {
        let slot = bytes
            .as_mut()
            .get_mut(length)
            .ok_or(Nip19Error::WrongLength)?;
        *slot = byte;
        length += 1;
    }
    if length != PRIVATE_KEY_LENGTH {
        return Err(Nip19Error::WrongLength);
    }

    if !checked
        .fe32_iter()
        .eq(bytes.as_ref().iter().copied().bytes_to_fes())
    {
        return Err(Nip19Error::InvalidEncoding);
    }

    PrivateKeyBytes::from_slice(bytes.as_ref())
}

pub fn encode_nsec(private_key: &PrivateKeyBytes) -> Result<Zeroizing<String>, Nip19Error> {
    encode::<Bech32>(NSEC_HRP, private_key.as_bytes())
        .map(Zeroizing::new)
        .map_err(|_| Nip19Error::InternalEncoding)
}

pub fn derive_npub(private_key: &PrivateKeyBytes) -> Result<String, Nip19Error> {
    let public_bytes = derive_x_only_public_key(private_key)?;
    encode::<Bech32>(NPUB_HRP, &public_bytes).map_err(|_| Nip19Error::InternalEncoding)
}

pub fn derive_x_only_public_key(
    private_key: &PrivateKeyBytes,
) -> Result<[u8; PRIVATE_KEY_LENGTH], Nip19Error> {
    let secp = Secp256k1::new();
    let mut secret_key = SecretKey::from_byte_array(*private_key.as_bytes())
        .map_err(|_| Nip19Error::InvalidScalar)?;
    let public_key = PublicKey::from_secret_key(&secp, &secret_key);
    secret_key.non_secure_erase();
    let (x_only, _) = public_key.x_only_public_key();
    Ok(x_only.serialize())
}

pub fn decode_npub(encoded: &str) -> Result<[u8; PRIVATE_KEY_LENGTH], Nip19Error> {
    let checked = CheckedHrpstring::new::<Bech32>(encoded).map_err(|error| match error {
        bech32::primitives::decode::CheckedHrpstringError::Checksum(_) => {
            Nip19Error::InvalidChecksum
        }
        _ => Nip19Error::InvalidEncoding,
    })?;
    if checked.hrp() != NPUB_HRP {
        return Err(Nip19Error::WrongEntity);
    }

    let mut bytes = [0u8; PRIVATE_KEY_LENGTH];
    let mut length = 0usize;
    for byte in checked.byte_iter() {
        let slot = bytes.get_mut(length).ok_or(Nip19Error::WrongLength)?;
        *slot = byte;
        length += 1;
    }
    if length != PRIVATE_KEY_LENGTH {
        return Err(Nip19Error::WrongLength);
    }
    if !checked.fe32_iter().eq(bytes.iter().copied().bytes_to_fes()) {
        return Err(Nip19Error::InvalidEncoding);
    }
    Ok(bytes)
}

fn validate_scalar(bytes: &[u8; PRIVATE_KEY_LENGTH]) -> Result<(), Nip19Error> {
    let mut secret_key =
        SecretKey::from_byte_array(*bytes).map_err(|_| Nip19Error::InvalidScalar)?;
    secret_key.non_secure_erase();
    Ok(())
}

#[derive(Zeroize, ZeroizeOnDrop)]
struct ZeroizingArray([u8; PRIVATE_KEY_LENGTH]);

impl ZeroizingArray {
    fn new() -> Self {
        Self([0u8; PRIVATE_KEY_LENGTH])
    }

    fn as_ref(&self) -> &[u8; PRIVATE_KEY_LENGTH] {
        &self.0
    }

    fn as_mut(&mut self) -> &mut [u8; PRIVATE_KEY_LENGTH] {
        &mut self.0
    }
}
