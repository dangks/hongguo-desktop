use aes::cipher::{block_padding::NoPadding, BlockDecryptMut, BlockEncryptMut, KeyIvInit};
use base64::Engine;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use md5::Digest as Md5Digest;
use std::io::{Read, Write};

type Aes128CbcEnc = cbc::Encryptor<aes::Aes128>;
type Aes128CbcDec = cbc::Decryptor<aes::Aes128>;
#[allow(dead_code)]
type Aes128Ctr = ctr::Ctr128BE<aes::Aes128>;

pub fn md5(data: &[u8]) -> [u8; 16] {
    let mut hasher = md5::Md5::new();
    hasher.update(data);
    hasher.finalize().into()
}

pub fn md5_hex_upper(data: &[u8]) -> String {
    hex::encode_upper(md5(data))
}

pub fn sm3(data: &[u8]) -> [u8; 32] {
    use sm3::Digest as Sm3Digest;
    let mut hasher = sm3::Sm3::new();
    hasher.update(data);
    hasher.finalize().into()
}

pub fn sha512(data: &[u8]) -> [u8; 64] {
    use sha2::Digest as ShaDigest;
    let mut hasher = sha2::Sha512::new();
    hasher.update(data);
    hasher.finalize().into()
}

pub fn base64_decode(input: &str) -> Vec<u8> {
    base64::engine::general_purpose::STANDARD
        .decode(input.trim().as_bytes())
        .unwrap_or_default()
}

pub fn base64_encode(data: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(data)
}

pub fn base64_url_encode_nopad(data: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(data)
}

pub fn gzip_compress(data: &[u8]) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    let _ = encoder.write_all(data);
    encoder.finish().unwrap_or_default()
}

#[allow(dead_code)]
pub fn gzip_decompress(data: &[u8]) -> Vec<u8> {
    let mut decoder = GzDecoder::new(data);
    let mut out = Vec::new();
    let _ = decoder.read_to_end(&mut out);
    out
}

pub fn aes128_cbc_encrypt_pkcs7(key: &[u8; 16], iv: &[u8; 16], data: &[u8]) -> Vec<u8> {
    let encryptor = Aes128CbcEnc::new(key.into(), iv.into());
    encryptor.encrypt_padded_vec_mut::<aes::cipher::block_padding::Pkcs7>(data)
}

pub fn aes128_cbc_decrypt_nopad(key: &[u8; 16], iv: &[u8; 16], data: &[u8]) -> Option<Vec<u8>> {
    if data.is_empty() || data.len() % 16 != 0 {
        return None;
    }
    let decryptor = Aes128CbcDec::new(key.into(), iv.into());
    decryptor.decrypt_padded_vec_mut::<NoPadding>(data).ok()
}

#[allow(dead_code)]
pub fn aes128_ctr(key: &[u8; 16], counter: &[u8; 16], data: &[u8]) -> Vec<u8> {
    use aes::cipher::StreamCipher;
    let mut cipher = Aes128Ctr::new(key.into(), counter.into());
    let mut out = data.to_vec();
    cipher.apply_keystream(&mut out);
    out
}

pub fn popcount(mut value: u32) -> u32 {
    value = value - ((value >> 1) & 0x5555_5555);
    value = (value & 0x3333_3333) + ((value >> 2) & 0x3333_3333);
    value = (value + (value >> 4)) & 0x0f0f_0f0f;
    (value.wrapping_mul(0x0101_0101)) >> 24
}

pub fn random_bytes(len: usize) -> Vec<u8> {
    use rand::RngCore;
    let mut out = vec![0u8; len];
    rand::rngs::OsRng.fill_bytes(&mut out);
    out
}

pub fn random_uuid_v4() -> String {
    uuid::Uuid::new_v4().to_string()
}

pub fn encode_component(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for &byte in raw.as_bytes() {
        let ch = byte as char;
        if byte.is_ascii_alphanumeric()
            || matches!(
                byte,
                b'-' | b'_' | b'.' | b'~' | b'*' | b'!' | b'\'' | b'(' | b')'
            )
        {
            if matches!(byte, b'!' | b'\'' | b'(' | b')') {
                out.push('%');
                out.push_str(&format!("{:02X}", byte));
            } else {
                out.push(ch);
            }
        } else {
            out.push('%');
            out.push_str(&format!("{:02X}", byte));
        }
    }
    out
}
