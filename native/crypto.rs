//! The existing release format uses a Windows CSP key pair, RSA-3072 and
//! SHA-256. CryptoAPI stores RSA integers and signatures little endian.
use crate::{check, require};
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{
    io::{self, Read},
    ptr::{null, null_mut},
};
use windows_sys::Win32::Security::Cryptography::*;

struct Provider(usize);
struct Hash(usize);
pub struct Key(usize, Provider);
impl Drop for Provider {
    fn drop(&mut self) {
        unsafe {
            CryptReleaseContext(self.0, 0);
        }
    }
}
impl Drop for Hash {
    fn drop(&mut self) {
        unsafe {
            CryptDestroyHash(self.0);
        }
    }
}
impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            CryptDestroyKey(self.0);
        }
    }
}
impl Provider {
    fn new() -> io::Result<Self> {
        let mut p = 0;
        unsafe {
            check(CryptAcquireContextW(
                &mut p,
                null(),
                null(),
                PROV_RSA_AES,
                CRYPT_VERIFYCONTEXT,
            ))?;
        }
        Ok(Self(p))
    }
    fn hash(&self, mut input: impl Read) -> io::Result<Hash> {
        let mut h = 0;
        unsafe {
            check(CryptCreateHash(self.0, CALG_SHA_256, 0, 0, &mut h))?;
        }
        let hash = Hash(h);
        let mut buf = [0; 65536];
        loop {
            let n = input.read(&mut buf)?;
            if n == 0 {
                return Ok(hash);
            }
            unsafe {
                check(CryptHashData(h, buf.as_ptr(), n as _, 0))?;
            }
        }
    }
}
pub fn digest(input: impl Read) -> io::Result<String> {
    let provider = Provider::new()?;
    let hash = provider.hash(input)?;
    let mut bytes = [0; 32];
    unsafe {
        check(CryptGetHashParam(
            hash.0,
            HP_HASHVAL,
            bytes.as_mut_ptr(),
            &mut 32,
            0,
        ))?;
    }
    Ok(bytes.iter().map(|b| format!("{b:02X}")).collect())
}
pub fn decode(text: &str) -> io::Result<Vec<u8>> {
    STANDARD.decode(text).map_err(io::Error::other)
}
const PREFIX: &str = "<RSAKeyValue><Modulus>";
const SUFFIX: &str = "</Modulus><Exponent>AQAB</Exponent></RSAKeyValue>";
const SIZE: usize = 384;
impl Key {
    pub fn pinned(xml: &str) -> io::Result<Self> {
        let modulus = xml
            .trim()
            .strip_prefix(PREFIX)
            .and_then(|s| s.strip_suffix(SUFFIX))
            .ok_or(io::ErrorKind::InvalidData)?;
        let bytes = decode(modulus)?;
        require(bytes.len() == SIZE, "Invalid publisher key")?;
        let mut blob = vec![PUBLICKEYBLOB as u8, CUR_BLOB_VERSION as u8, 0, 0];
        blob.extend(CALG_RSA_KEYX.to_le_bytes());
        blob.extend(b"RSA1");
        blob.extend(3072u32.to_le_bytes());
        blob.extend(65537u32.to_le_bytes());
        blob.extend(bytes.into_iter().rev());
        Self::import(&blob)
    }
    pub fn import(blob: &[u8]) -> io::Result<Self> {
        let provider = Provider::new()?;
        let mut key = 0;
        require(blob.len() <= 4096, "Invalid key length")?;
        unsafe {
            check(CryptImportKey(
                provider.0,
                blob.as_ptr(),
                blob.len() as _,
                0,
                0,
                &mut key,
            ))?;
        }
        Ok(Self(key, provider))
    }
    pub fn generate() -> io::Result<Self> {
        let provider = Provider::new()?;
        let mut key = 0;
        unsafe {
            check(CryptGenKey(
                provider.0,
                AT_KEYEXCHANGE,
                3072 << 16 | CRYPT_EXPORTABLE,
                &mut key,
            ))?;
        }
        Ok(Self(key, provider))
    }
    fn export(&self, kind: u32) -> io::Result<zeroize::Zeroizing<Vec<u8>>> {
        let mut len = 0;
        unsafe {
            check(CryptExportKey(self.0, 0, kind, 0, null_mut(), &mut len))?;
        }
        let mut bytes = zeroize::Zeroizing::new(vec![0; len as usize]);
        unsafe {
            check(CryptExportKey(
                self.0,
                0,
                kind,
                0,
                bytes.as_mut_ptr(),
                &mut len,
            ))?;
        }
        Ok(bytes)
    }
    pub fn private_blob(&self) -> io::Result<zeroize::Zeroizing<Vec<u8>>> {
        self.export(PRIVATEKEYBLOB)
    }
    pub fn xml(&self) -> io::Result<String> {
        let mut blob = self.export(PUBLICKEYBLOB)?;
        require(
            blob.len() == SIZE + 20 && blob[16..20] == 65537u32.to_le_bytes(),
            "Invalid publisher key",
        )?;
        blob[20..].reverse();
        Ok(format!("{PREFIX}{}{SUFFIX}", STANDARD.encode(&blob[20..])))
    }
    pub fn sign(&self, text: &[u8]) -> io::Result<String> {
        let hash = self.1.hash(text)?;
        let mut signature = [0; SIZE];
        let mut len = SIZE as u32;
        unsafe {
            check(CryptSignHashW(
                hash.0,
                AT_KEYEXCHANGE,
                null(),
                0,
                signature.as_mut_ptr(),
                &mut len,
            ))?;
        }
        require(len as usize == SIZE, "Unexpected signature length")?;
        signature.reverse();
        Ok(STANDARD.encode(signature))
    }
    pub fn verify(&self, text: &[u8], signature: &str) -> io::Result<()> {
        let hash = self.1.hash(text)?;
        let mut bytes = decode(signature)?;
        bytes.reverse();
        require(
            bytes.len() == SIZE
                && unsafe {
                    CryptVerifySignatureW(hash.0, bytes.as_ptr(), SIZE as _, self.0, null(), 0)
                } != 0,
            "The publisher signature is invalid.",
        )
    }
}
