use windows::{
    Win32::{
        Foundation::{HLOCAL, LocalFree},
        Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData},
    },
    core::PCWSTR,
};

pub fn encrypt(secret: &[u8]) -> windows::core::Result<Vec<u8>> {
    let mut encrypted = CRYPT_INTEGER_BLOB::default();
    // SAFETY: the input blob points at `secret`, which outlives the call. Windows allocates the output.
    unsafe {
        let flags = CRYPTPROTECT_UI_FORBIDDEN;
        CryptProtectData(&blob(secret), PCWSTR::null(), None, None, None, flags, &mut encrypted)?;
        Ok(taken(encrypted))
    }
}

pub fn decrypt(encrypted: &[u8]) -> windows::core::Result<Vec<u8>> {
    let mut secret = CRYPT_INTEGER_BLOB::default();
    // SAFETY: the input blob points at `encrypted`, which outlives the call. Windows allocates the output.
    unsafe {
        CryptUnprotectData(&blob(encrypted), None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut secret)?;
        Ok(taken(secret))
    }
}

fn blob(bytes: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB { cbData: bytes.len() as u32, pbData: bytes.as_ptr().cast_mut() }
}

/// # Safety
/// `blob` was filled in by Windows, and isn't used again.
unsafe fn taken(blob: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    // SAFETY: the caller promises the blob is Windows' own, so it holds `cbData` bytes and is ours to free.
    unsafe {
        let bytes = match blob.pbData.is_null() {
            true => vec![],
            false => std::slice::from_raw_parts(blob.pbData, blob.cbData as usize).to_vec(),
        };
        let _ = LocalFree(Some(HLOCAL(blob.pbData.cast())));
        bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_is_unreadable_until_decrypted() {
        let encrypted = encrypt("hunter2-é".as_bytes()).unwrap();

        assert!(!encrypted.windows(7).any(|bytes| bytes == b"hunter2"));
        assert_eq!(decrypt(&encrypted).unwrap(), "hunter2-é".as_bytes());
    }

    #[test]
    fn what_windows_didnt_encrypt_isnt_decrypted() {
        let mut tampered = encrypt(b"hunter2").unwrap();
        *tampered.last_mut().unwrap() ^= 1;

        assert!(decrypt(&tampered).is_err());
        assert!(decrypt(b"hunter2").is_err());
        assert!(decrypt(b"").is_err());
    }
}
