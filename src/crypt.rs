//! Windows helpers used to read Chromium cookie databases: DPAPI unprotect for
//! the browser's master key and AES-256-GCM (CNG) for the `v10`/`v11` cookies.

use std::ffi::c_void;

use windows::Win32::Security::Cryptography::{
    BCRYPT_AES_ALGORITHM, BCRYPT_ALG_HANDLE, BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO,
    BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO_VERSION, BCRYPT_CHAINING_MODE, BCRYPT_FLAGS,
    BCRYPT_ALG_HANDLE_HMAC_FLAG, BCRYPT_HANDLE, BCRYPT_KEY_HANDLE,
    BCRYPT_OPEN_ALGORITHM_PROVIDER_FLAGS, BCRYPT_SHA256_ALGORITHM, BCryptCloseAlgorithmProvider,
    BCryptDecrypt, BCryptDeriveKeyPBKDF2, BCryptDestroyKey, BCryptGenerateSymmetricKey,
    BCryptOpenAlgorithmProvider, BCryptSetProperty, CRYPT_INTEGER_BLOB, CryptProtectData,
    CryptUnprotectData,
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

/// Encrypt a blob with the current Windows user's DPAPI key.
pub fn dpapi_protect(data: &[u8]) -> Result<Vec<u8>, String> {
    unsafe {
        let input = CRYPT_INTEGER_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_ptr() as *mut u8,
        };
        let mut output = CRYPT_INTEGER_BLOB::default();
        CryptProtectData(&input, None, None, None, None, 0, &mut output)
            .map_err(|error| format!("DPAPI protect failed: {}", error.message()))?;
        let slice = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(output.pbData as *mut c_void);
        Ok(slice)
    }
}

fn open_cbc() -> Result<Algorithm, String> {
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
        let mode = windows::core::w!("ChainingModeCBC");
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

/// Decrypt AES-CBC data with PKCS#7 padding. `iv` must be 16 bytes.
pub fn aes_cbc_decrypt(key: &[u8], iv: &[u8], ciphertext: &[u8]) -> Result<Vec<u8>, String> {
    if iv.len() != 16 || ciphertext.is_empty() || ciphertext.len() % 16 != 0 {
        return Err("invalid AES-CBC input".to_string());
    }
    let algorithm = open_cbc()?;
    let key_handle = import_key(&algorithm, key)?;
    let mut iv_block = iv.to_vec();
    let mut output = vec![0u8; ciphertext.len()];
    let mut written = 0u32;
    let status = unsafe {
        let status = BCryptDecrypt(
            key_handle,
            Some(ciphertext),
            None,
            Some(&mut iv_block),
            Some(&mut output),
            &mut written,
            BCRYPT_FLAGS(0),
        );
        let _ = BCryptDestroyKey(key_handle);
        status
    };
    if status.0 < 0 {
        return Err(format!("AES-CBC decrypt failed: {:#x}", status.0));
    }
    output.truncate(written as usize);
    let padding = *output.last().ok_or("empty AES-CBC output")? as usize;
    if padding == 0 || padding > 16 || padding > output.len() {
        return Err("invalid AES-CBC padding".to_string());
    }
    if output[output.len() - padding..]
        .iter()
        .any(|byte| *byte as usize != padding)
    {
        return Err("invalid AES-CBC padding".to_string());
    }
    output.truncate(output.len() - padding);
    Ok(output)
}

/// PBKDF2-HMAC-SHA256 key derivation.
pub fn pbkdf2_sha256(password: &[u8], salt: &[u8], iterations: u32, length: usize) -> Result<Vec<u8>, String> {
    unsafe {
        let mut handle = BCRYPT_ALG_HANDLE::default();
        let status = BCryptOpenAlgorithmProvider(
            &mut handle,
            BCRYPT_SHA256_ALGORITHM,
            None,
            BCRYPT_ALG_HANDLE_HMAC_FLAG,
        );
        if status.0 < 0 {
            return Err(format!("BCryptOpenAlgorithmProvider failed: {:#x}", status.0));
        }
        let mut out = vec![0u8; length];
        let status = BCryptDeriveKeyPBKDF2(
            handle,
            Some(password),
            Some(salt),
            iterations as u64,
            &mut out,
            0,
        );
        let _ = BCryptCloseAlgorithmProvider(handle, 0);
        if status.0 < 0 {
            return Err(format!("BCryptDeriveKeyPBKDF2 failed: {:#x}", status.0));
        }
        Ok(out)
    }
}

/// SHA-256 digest. Used to derive the official extension id from a CRX
/// public key so installed extensions keep their store id.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut message = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in message.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (index, word) in chunk.chunks_exact(4).enumerate() {
            w[index] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for index in 16..64 {
            let s0 = w[index - 15].rotate_right(7)
                ^ w[index - 15].rotate_right(18)
                ^ (w[index - 15] >> 3);
            let s1 = w[index - 2].rotate_right(17)
                ^ w[index - 2].rotate_right(19)
                ^ (w[index - 2] >> 10);
            w[index] = w[index - 16]
                .wrapping_add(s0)
                .wrapping_add(w[index - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for index in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[index])
                .wrapping_add(w[index]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 32];
    for (index, word) in h.iter().enumerate() {
        out[index * 4..index * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

#[cfg(test)]
pub(crate) fn aes_cbc_encrypt(key: &[u8], iv: &[u8], plaintext: &[u8]) -> Vec<u8> {
    use windows::Win32::Security::Cryptography::BCryptEncrypt;
    let algorithm = open_cbc().expect("cbc");
    let handle = import_key(&algorithm, key).expect("key");
    let pad = 16 - (plaintext.len() % 16);
    let mut input = plaintext.to_vec();
    input.extend(std::iter::repeat(pad as u8).take(pad));
    let mut iv_block = iv.to_vec();
    let mut output = vec![0u8; input.len() + 16];
    let mut written = 0u32;
    let status = unsafe {
        let status = BCryptEncrypt(
            handle,
            Some(&input),
            None,
            Some(&mut iv_block),
            Some(&mut output),
            &mut written,
            BCRYPT_FLAGS(0),
        );
        let _ = BCryptDestroyKey(handle);
        status
    };
    assert!(status.0 >= 0, "encrypt {:#x}", status.0);
    output.truncate(written as usize);
    output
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
        let protected = dpapi_protect(b"master key").unwrap();
        assert_eq!(dpapi_unprotect(&protected).unwrap(), b"master key");
    }

    #[test]
    fn aes_cbc_and_pbkdf2_work() {
        let key = [9u8; 32];
        let iv = [4u8; 16];
        let encrypted = aes_cbc_encrypt(&key, &iv, b"firefox login secret");
        assert_eq!(aes_cbc_decrypt(&key, &iv, &encrypted).unwrap(), b"firefox login secret");
        let derived = pbkdf2_sha256(b"password", b"salt", 1000, 32).unwrap();
        // RFC 7914 style sanity: PBKDF2-HMAC-SHA256("password", "salt", 1) prefix.
        let one = pbkdf2_sha256(b"password", b"salt", 1, 32).unwrap();
        assert_eq!(
            one.iter().map(|b| format!("{b:02x}")).collect::<String>(),
            "120fb6cffcf8b32c43e7225256c4f837a86548c92ccc35480805987cb70be17b"
        );
        assert_ne!(derived, one);
    }

    #[test]
    fn sha256_known_vector() {
        let digest = sha256(b"abc");
        assert_eq!(
            digest.iter().map(|b| format!("{b:02x}")).collect::<String>(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256(b"").iter().map(|b| format!("{b:02x}")).collect::<String>(),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }
}
