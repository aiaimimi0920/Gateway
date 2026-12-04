//! Versioned Argon2id + AES-256-GCM envelope with fixed, bounded KDF parameters.
use argon2::{Algorithm, Argon2, Params, Version};
use ring::{
    aead,
    rand::{generate, SystemRandom},
};

pub const MAX_BACKUP_BYTES: usize = 32 * 1024 * 1024;
const MAGIC: &[u8; 8] = b"NGBK\0\0\0\x01";
const SALT_LEN: usize = 16;
const SALT_END: usize = MAGIC.len() + SALT_LEN;
const HEADER_LEN: usize = SALT_END + aead::NONCE_LEN;
const TAG_LEN: usize = 16;

fn key(password: &str, salt: &[u8]) -> Result<aead::LessSafeKey, &'static str> {
    if !(8..=1024).contains(&password.len()) {
        return Err("Backup password must contain 8 to 1024 UTF-8 bytes");
    }
    let params = Params::new(65536, 3, 1, Some(32))
        .map_err(|_| "Backup key derivation configuration failed")?;
    let mut bytes = [0u8; 32];
    let result = Argon2::new(Algorithm::Argon2id, Version::V0x13, params).hash_password_into(
        password.as_bytes(),
        salt,
        &mut bytes,
    );
    let key = result
        .map_err(|_| "Backup key derivation failed")
        .and_then(|_| {
            aead::UnboundKey::new(&aead::AES_256_GCM, &bytes)
                .map(aead::LessSafeKey::new)
                .map_err(|_| "Backup encryption initialization failed")
        });
    bytes.fill(0);
    key
}

pub fn encrypt(plaintext: &[u8], password: &str) -> Result<Vec<u8>, &'static str> {
    if plaintext.len() > MAX_BACKUP_BYTES {
        return Err("Backup exceeds size limit");
    }
    let rng = SystemRandom::new();
    let salt = generate::<[u8; SALT_LEN]>(&rng)
        .map_err(|_| "Backup randomness unavailable")?
        .expose();
    let nonce_bytes = generate::<[u8; aead::NONCE_LEN]>(&rng)
        .map_err(|_| "Backup randomness unavailable")?
        .expose();
    let key = key(password, &salt)?;
    let nonce = aead::Nonce::assume_unique_for_key(nonce_bytes);
    let mut output = Vec::with_capacity(HEADER_LEN + plaintext.len() + TAG_LEN);
    output.extend_from_slice(MAGIC);
    output.extend_from_slice(&salt);
    output.extend_from_slice(&nonce_bytes);
    output.extend_from_slice(plaintext);
    let (header, body) = output.split_at_mut(HEADER_LEN);
    let tag = key
        .seal_in_place_separate_tag(nonce, aead::Aad::from(&*header), body)
        .map_err(|_| "Backup encryption failed")?;
    output.extend_from_slice(tag.as_ref());
    Ok(output)
}

pub fn decrypt(envelope: &[u8], password: &str) -> Result<Vec<u8>, &'static str> {
    // Validate the fixed version and lengths before doing expensive password work.
    if envelope.len() < HEADER_LEN + TAG_LEN
        || envelope.len() > MAX_BACKUP_BYTES + HEADER_LEN + TAG_LEN
        || &envelope[..8] != MAGIC
    {
        return Err("Invalid or unsupported Gateway backup");
    }
    let (header, ciphertext) = envelope.split_at(HEADER_LEN);
    let key = key(password, &header[MAGIC.len()..SALT_END])?;
    let nonce = aead::Nonce::try_assume_unique_for_key(&header[SALT_END..])
        .map_err(|_| "Invalid Gateway backup nonce")?;
    let mut plaintext = ciphertext.to_vec();
    let len = match key.open_in_place(nonce, aead::Aad::from(header), &mut plaintext) {
        Ok(bytes) => bytes.len(),
        Err(_) => {
            plaintext.fill(0);
            return Err("Incorrect password or damaged backup");
        }
    };
    plaintext.truncate(len);
    Ok(plaintext)
}
