//! Windows helpers used to read Chromium cookie databases: DPAPI unprotect for
//! the browser's master key and AES-256-GCM (CNG) for the `v10`/`v11` cookies.

use std::ffi::c_void;

use windows::Win32::Security::Cryptography::{
    BCRYPT_AES_ALGORITHM, BCRYPT_ALG_HANDLE, BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO,
    BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO_VERSION, BCRYPT_CHAINING_MODE, BCRYPT_FLAGS,
    BCRYPT_HANDLE, BCRYPT_KEY_HANDLE, BCRYPT_OPEN_ALGORITHM_PROVIDER_FLAGS, BCryptCloseAlgorithmProvider,
    BCryptDecrypt, BCryptDestroyKey, BCryptGenerateSymmetricKey, BCryptOpenAlgorithmProvider,
    BCryptSetProperty, CRYPT_INTEGER_BLOB, CryptUnprotectData,
};
use windows::core::PCWSTR;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn LocalFree(memory: *mut c_void) -> *mut c_void;
}

fn wide_bytes(text: PCWSTR) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut index = 0isize;
    unsafe {
        loop {
            let unit = *text.0.offset(index);
            bytes.extend_from_slice(&unit.to_le_bytes());
            if unit == 0 {
                break;
            }
            index += 1;
        }
    }
    bytes
}

/// Decrypt a blob protected with the current Windows user's DPAPI key.
pub fn dpapi_unprotect(data: &[u8]) -> Result<Vec<u8>, String> {
    if data.is_empty() {
        return Err("empty DPAPI blob".to_string());
    }
    unsafe {
        let input = CRYPT_INTEGER_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_ptr() as *mut u8,
        };
        let mut output = CRYPT_INTEGER_BLOB::default();
        CryptUnprotectData(&input, None, None, None, None, 0, &mut output)
            .map_err(|error| error.message())?;
        let slice = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(output.pbData as *mut c_void);
        Ok(slice)
    }
}

struct Algorithm {
    handle: BCRYPT_ALG_HANDLE,
}

impl Drop for Algorithm {
    fn drop(&mut self) {
        unsafe {
            let _ = BCryptCloseAlgorithmProvider(self.handle, 0);
        }
    }
}

fn open_gcm() -> Result<Algorithm, String> {
    unsafe {
        let mut handle = BCRYPT_ALG_HANDLE::default();
        let status = BCryptOpenAlgorithmProvider(
            &mut handle,
            BCRYPT_AES_ALGORITHM,
            None,
            BCRYPT_OPEN_ALGORITHM_PROVIDER_FLAGS(0),
        );
        if status.0 < 0 {
            return Err(format!("BCryptOpenAlgorithmProvider failed: {:#x}", status.0));
        }
        let algorithm = Algorithm { handle };
        let mode = windows::core::w!("ChainingModeGCM");
        let mode_bytes = wide_bytes(PCWSTR(mode.0));
        let status = BCryptSetProperty(
            BCRYPT_HANDLE(algorithm.handle.0),
            BCRYPT_CHAINING_MODE,
            &mode_bytes,
            0,
        );
        if status.0 < 0 {
            return Err(format!("BCryptSetProperty failed: {:#x}", status.0));
        }
        Ok(algorithm)
    }
}

fn import_key(algorithm: &Algorithm, key: &[u8]) -> Result<BCRYPT_KEY_HANDLE, String> {
    if key.len() != 16 && key.len() != 24 && key.len() != 32 {
        return Err("invalid AES key length".to_string());
    }
    unsafe {
        let mut handle = BCRYPT_KEY_HANDLE::default();
        let status = BCryptGenerateSymmetricKey(algorithm.handle, &mut handle, None, key, 0);
        if status.0 < 0 {
            return Err(format!("BCryptGenerateSymmetricKey failed: {:#x}", status.0));
        }
        Ok(handle)
    }
}

/// Decrypt AES-256-GCM data. `nonce` is 12 bytes and `tag` is 16 bytes.
pub fn aes_gcm_decrypt(key: &[u8], nonce: &[u8], ciphertext: &[u8], tag: &[u8]) -> Result<Vec<u8>, String> {
    if nonce.len() != 12 || tag.len() != 16 {
        return Err("invalid AES-GCM nonce or tag".to_string());
    }
    let algorithm = open_gcm()?;
    let key_handle = import_key(&algorithm, key)?;
    let result = unsafe {
        let mut info = BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO {
            cbSize: std::mem::size_of::<BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO>() as u32,
            dwInfoVersion: BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO_VERSION,
            pbNonce: nonce.as_ptr() as *mut u8,
            cbNonce: nonce.len() as u32,
            pbAuthData: std::ptr::null_mut(),
            cbAuthData: 0,
            pbTag: tag.as_ptr() as *mut u8,
            cbTag: tag.len() as u32,
            pbMacContext: std::ptr::null_mut(),
            cbMacContext: 0,
            cbAAD: 0,
            cbData: 0,
            dwFlags: 0,
        };
        let mut output = vec![0u8; ciphertext.len()];
        let mut written = 0u32;
        let status = BCryptDecrypt(
            key_handle,
            Some(ciphertext),
            Some(&mut info as *mut _ as *const c_void),
            None,
            Some(&mut output),
            &mut written,
            BCRYPT_FLAGS(0),
        );
        let _ = BCryptDestroyKey(key_handle);
        if status.0 < 0 {
            return Err(format!("AES-GCM authentication failed: {:#x}", status.0));
        }
        output.truncate(written as usize);
        Ok(output)
    };
    result
}

#[cfg(test)]
pub fn dpapi_protect(data: &[u8]) -> Vec<u8> {
    use windows::Win32::Security::Cryptography::CryptProtectData;
    unsafe {
        let input = CRYPT_INTEGER_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_ptr() as *mut u8,
        };
        let mut output = CRYPT_INTEGER_BLOB::default();
        CryptProtectData(&input, None, None, None, None, 0, &mut output).expect("protect");
        let slice = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(output.pbData as *mut c_void);
        slice
    }
}

#[cfg(test)]
pub fn aes_gcm_encrypt(key: &[u8], nonce: &[u8], plaintext: &[u8]) -> (Vec<u8>, Vec<u8>) {
    use windows::Win32::Security::Cryptography::BCryptEncrypt;
    let algorithm = open_gcm().expect("gcm");
    let key_handle = import_key(&algorithm, key).expect("key");
    let mut tag = vec![0u8; 16];
    let mut output = vec![0u8; plaintext.len() + 16];
    let written = unsafe {
        let mut info = BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO {
            cbSize: std::mem::size_of::<BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO>() as u32,
            dwInfoVersion: BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO_VERSION,
            pbNonce: nonce.as_ptr() as *mut u8,
            cbNonce: nonce.len() as u32,
            pbAuthData: std::ptr::null_mut(),
            cbAuthData: 0,
            pbTag: tag.as_mut_ptr(),
            cbTag: tag.len() as u32,
            pbMacContext: std::ptr::null_mut(),
            cbMacContext: 0,
            cbAAD: 0,
            cbData: 0,
            dwFlags: 0,
        };
        let mut written = 0u32;
        let status = BCryptEncrypt(
            key_handle,
            Some(plaintext),
            Some(&mut info as *mut _ as *const c_void),
            None,
            Some(&mut output),
            &mut written,
            BCRYPT_FLAGS(0),
        );
        let _ = BCryptDestroyKey(key_handle);
        assert!(status.0 >= 0, "encrypt status {:#x}", status.0);
        written
    };
    output.truncate(written as usize);
    (output, tag)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aes_gcm_roundtrip_and_tamper_detection() {
        let key = [7u8; 32];
        let nonce = [3u8; 12];
        let (ciphertext, tag) = aes_gcm_encrypt(&key, &nonce, b"hello cookie");
        assert_eq!(aes_gcm_decrypt(&key, &nonce, &ciphertext, &tag).unwrap(), b"hello cookie");
        let mut bad = tag.clone();
        bad[0] ^= 1;
        assert!(aes_gcm_decrypt(&key, &nonce, &ciphertext, &bad).is_err());
    }

    #[test]
    fn dpapi_roundtrip() {
        let protected = dpapi_protect(b"master key");
        assert_eq!(dpapi_unprotect(&protected).unwrap(), b"master key");
    }
}
