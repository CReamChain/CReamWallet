use std::{
    env, fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    ptr,
};

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::{aead::AeadInPlace, KeyInit, XChaCha20Poly1305};
use creamchain_cli::crypto::{generate_signing_key, verifying_key_to_hex};
use ed25519_dalek::SigningKey;
use windows_sys::Win32::{
    Foundation::LocalFree,
    Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    },
};
use zeroize::{Zeroize, Zeroizing};

pub type Seed = Zeroizing<[u8; 32]>;
pub type Password = Zeroizing<Vec<u8>>;
const LOCAL_HEADER: &[u8] = b"CW-LOCAL\x01";
const BACKUP_HEADER: &[u8] = b"CW-BACK1\x01";
const MAX_LOCAL_SIZE: usize = 64 * 1024;
pub const BACKUP_SIZE: usize = 97;

pub fn profile_path() -> Result<PathBuf, String> {
    env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .map(|path| path.join("CReamWallet").join("account-key.v1"))
        .ok_or_else(|| "LOCALAPPDATA is unavailable.".into())
}

pub fn account_exists(path: &Path) -> Result<bool, String> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(format!("Cannot inspect the account file. {error}")),
    }
}

pub fn address(seed: &Seed) -> String {
    verifying_key_to_hex(&SigningKey::from_bytes(seed).verifying_key())
}

pub fn create(path: &Path) -> Result<String, String> {
    let seed = Zeroizing::new(
        generate_signing_key()
            .map_err(|error| error.to_string())?
            .to_bytes(),
    );
    save(path, &seed)?;
    Ok(address(&seed))
}

pub fn save(path: &Path, seed: &Seed) -> Result<(), String> {
    if account_exists(path)? {
        return Err("This profile already has an account.".into());
    }
    save_protected(path, &protect(seed)?)
}

fn protect(seed: &Seed) -> Result<Vec<u8>, String> {
    let blob = dpapi(seed.as_ref(), true)?;
    let mut encoded = LOCAL_HEADER.to_vec();
    encoded.extend_from_slice(blob.bytes());
    if encoded.len() > MAX_LOCAL_SIZE {
        return Err("The protected account file exceeds the size limit.".into());
    }
    Ok(encoded)
}

pub fn save_protected(path: &Path, encoded: &[u8]) -> Result<(), String> {
    let parent = path.parent().ok_or("Invalid local account path.")?;
    fs::create_dir_all(parent)
        .map_err(|error| format!("Cannot create the account directory. {error}"))?;
    publish(path, encoded).map_err(|error| {
        if error.kind() == io::ErrorKind::AlreadyExists {
            "This profile already has an account.".into()
        } else {
            format!("Cannot save the account. {error}")
        }
    })
}

pub fn unlock(path: &Path) -> Result<Seed, String> {
    let encoded = read_bounded(path, MAX_LOCAL_SIZE)?;
    let blob = encoded
        .strip_prefix(LOCAL_HEADER)
        .filter(|blob| !blob.is_empty())
        .ok_or("Unsupported or damaged local account file.")?;
    let decoded = dpapi(blob, false)?;
    let mut seed = Zeroizing::new([0; 32]);
    if decoded.bytes().len() != seed.len() {
        return Err("The local account file has an invalid key length.".into());
    }
    seed.copy_from_slice(decoded.bytes());
    Ok(seed)
}

fn publish(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist_noclobber(path).map_err(|error| error.error)?;
    Ok(())
}

fn read_bounded(path: &Path, limit: usize) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|file| file.take(limit as u64 + 1).read_to_end(&mut bytes))
        .map_err(|error| format!("Cannot read the selected file. {error}"))?;
    if bytes.len() > limit {
        return Err("The selected file exceeds the size limit.".into());
    }
    Ok(bytes)
}

struct DpapiBlob(CRYPT_INTEGER_BLOB);

impl DpapiBlob {
    fn bytes(&self) -> &[u8] {
        if self.0.cbData == 0 {
            return &[];
        }
        // DPAPI owns the allocation until LocalFree.
        unsafe { std::slice::from_raw_parts(self.0.pbData, self.0.cbData as usize) }
    }
}

impl Drop for DpapiBlob {
    fn drop(&mut self) {
        if !self.0.pbData.is_null() {
            unsafe {
                std::slice::from_raw_parts_mut(self.0.pbData, self.0.cbData as usize).zeroize();
                LocalFree(self.0.pbData.cast());
            }
        }
    }
}

fn dpapi(bytes: &[u8], protect: bool) -> Result<DpapiBlob, String> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr().cast_mut(),
    };
    let mut output = DpapiBlob(CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: ptr::null_mut(),
    });
    let ok = unsafe {
        if protect {
            CryptProtectData(
                &input,
                ptr::null(),
                ptr::null(),
                ptr::null(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output.0,
            )
        } else {
            CryptUnprotectData(
                &input,
                ptr::null_mut(),
                ptr::null(),
                ptr::null(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output.0,
            )
        }
    };
    if ok == 0 {
        return Err(if protect {
            "Windows could not protect the account key."
        } else {
            "Windows could not unlock this account in the current profile."
        }
        .into());
    }
    Ok(output)
}

fn backup_cipher(password: &Password, salt: &[u8]) -> Result<XChaCha20Poly1305, String> {
    let params = Params::new(65536, 3, 1, Some(32)).expect("valid backup v1 parameters");
    let mut key = Zeroizing::new([0u8; 32]);
    let mut memory = Zeroizing::new(vec![argon2::Block::default(); params.block_count()]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into_with_memory(password, salt, key.as_mut(), memory.as_mut_slice())
        .map_err(|_| "Could not derive the backup key.")?;
    Ok(XChaCha20Poly1305::new((&*key).into()))
}

pub fn encode_backup(
    password: &Password,
    with_seed: impl FnOnce(&mut [u8]) -> Result<(), String>,
) -> Result<[u8; BACKUP_SIZE], String> {
    if password.is_empty() {
        return Err("Enter a nonempty backup password.".into());
    }
    let mut encoded = [0; BACKUP_SIZE];
    let (header, body) = encoded.split_at_mut(49);
    header[..9].copy_from_slice(BACKUP_HEADER);
    for chunk in header[9..].chunks_mut(32) {
        let random = Zeroizing::new(
            generate_signing_key()
                .map_err(|error| error.to_string())?
                .to_bytes(),
        );
        chunk.copy_from_slice(&random[..chunk.len()]);
    }
    let cipher = backup_cipher(password, &header[9..25])?;
    let mut buffer = Zeroizing::new([0u8; 32]);
    with_seed(buffer.as_mut())?;
    let tag = cipher
        .encrypt_in_place_detached(header[25..].into(), header, buffer.as_mut())
        .map_err(|_| "Could not encrypt the backup.")?;
    body[..32].copy_from_slice(buffer.as_ref());
    body[32..].copy_from_slice(&tag);
    Ok(encoded)
}

pub fn export(path: &Path, encrypted: &[u8]) -> Result<(), String> {
    publish(path, encrypted).map_err(|error| format!("Cannot export the backup. {error}"))
}

pub fn prepare_recovery(path: &Path, password: &Password) -> Result<(String, Vec<u8>), String> {
    let seed = recover(path, password)?;
    Ok((address(&seed), protect(&seed)?))
}

fn recover(path: &Path, password: &Password) -> Result<Seed, String> {
    let bytes = read_bounded(path, BACKUP_SIZE)?;
    if bytes.len() != BACKUP_SIZE || !bytes.starts_with(BACKUP_HEADER) {
        return Err("Unsupported or damaged backup format.".into());
    }
    let (header, body) = bytes.split_at(49);
    let cipher = backup_cipher(password, &header[9..25])?;
    let mut seed = Zeroizing::new([0; 32]);
    seed.copy_from_slice(&body[..32]);
    cipher
        .decrypt_in_place_detached(
            header[25..].into(),
            header,
            seed.as_mut(),
            body[32..].into(),
        )
        .map_err(|_| "Incorrect password or damaged backup.")?;
    Ok(seed)
}

#[cfg(test)]
mod tests;
