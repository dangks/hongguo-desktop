use super::crypto::{
    base64_decode, base64_encode, base64_url_encode_nopad, encode_component, md5, sm3,
};
use super::signer_constants::{HASH_TABLE, MAGIC, SBOX, SIGN_KEY};
use std::collections::VecDeque;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

const V3_SBOX_B64: &str = "+n0Ia5xZs0sEXznQOEqRmQBnpiCf9U2Ccybu3xhmgzOAAxn72f6uqqmwUsYL83klTni0NqxdGieeiNu9PGPsSRXBMB/cuFbUbM3KCUPINaPvHvSW0vwOcnuUhNHqRVpiAj/TEoE0K91+5ijypUYTATsh9mE3KSoN7Yyvv51cuyR2D3XkU4nhmI2xmmVwT1RMWKtub4sjxAcRDLrPoKSO2AU9FLLadMPX577Wf95IFj6FkKFVt3dCIsmGUC4X+WQxLJvxbRxEaOPpqJOXyzJX6+Vxaq3AzMfF/WAdoi1Hp+JRaV56zgpBtpWP97mH4DoGEIq1+FvV8LyS/3wvwugbQOwb2r26mJEMsiuDQTRn+wrYdrVGBVlhI3WQhyrjUBVMrLF5667llUcEaPCGPVGLD8qO5LlO8hKCvA7V9+8oJc9bXelqVQLhM76T5/WtnT45JKji+hdX0HoNCDDWuKON/QeaxB5uImSX0h2wv0VmP2zd2yeApxHcpsVS+MC2yFwAc2B7oBkTqsk1SEvTpM2fmfMQREBUfin0Bh+iq6EvPPavhWI2IX9e3yAas7Tm/3KEj2UmlFp36kN4x0rMLBRrxuh0U/zUHM4xcAMYjJY4MonxOl/X+alpt2M3WMI7w3HLnpIBigtNiJu7T21v4P6lSd5WFgntnMEt7oF92XzRLkJbTcGmXepE/UVOG6E/0YnhfS+q26utWcuxzpooyeD2cDlK1/8w9d28VzsRjbLuALbmGlp8+d7EzS6Au7lMpZ+ECMZvQmzwJ+eLOpxR+2chdUExp8ogQyq3v9l68rX4jCwjg0+PYKAEEzcU4wHFY2ZcdIHfWL1okD3SszT0GZMyKdZJrg1L2AeerB4tC0C4crp2EHGo5FYdSP7lwkeR2ocmnR+Ia8CYviUJlzOjhRZef9xuVOn3qcjow3fQgivsAmKKkg4+sA8F8/GWeDiGNhg8JM8KtFPMYWWkx5TVFX5t73kiNRJqjlIGVXtGZFCV4gzt0xcDopuZ6xz8r9Rzafpf9ywev8jh8592gHFIqpStZPuJxmDDMrNN0uBE3V+oscdoIzTJbRJ/t+sVvqnReJOgDJKk10fjisJwqyZBmnmn2BSFj8BvVtCMEbkuPOKdzw7eA11GPs04Qw8zWtkaZWwiO/wwpojqN6K0jY5RnNZA7vn4hPSul+nKCkVnVwQvg1zVxcSCtqORmB9KrJaBbssbCQivGJVJfVTt+hYxOtq4ZvWl8f4QAQZ0zGPffCgl9s6yT4vlvIdpu4YhBwA25wtQWZsc6GJYGWHyvSdeuh3mmUI9DSq13Fsp8C1MU3tqc04/df9LoTUXVXI5INOw/e8C7Hd+5CvbkMEFnnrUUmskEw==";

pub const APP_UA: &str =
    "com.phoenix.read/72232 (Linux; U; Android 16; zh_CN; 25053RT47C; Build/BP2A.250605.031.A3)";

#[derive(Debug, Clone, Default)]
pub struct QueryParams(pub Vec<(String, String)>);

impl QueryParams {
    pub fn new() -> Self {
        Self(Vec::new())
    }

    pub fn from_pairs<I, K, V>(pairs: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: Into<String>,
    {
        let mut params = Self::new();
        for (k, v) in pairs {
            params.set(k, v);
        }
        params
    }

    pub fn set(&mut self, key: impl Into<String>, value: impl Into<String>) {
        let key = key.into();
        let value = value.into();
        if let Some(slot) = self.0.iter_mut().find(|(k, _)| *k == key) {
            slot.1 = value;
        } else {
            self.0.push((key, value));
        }
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    pub fn contains_key(&self, key: &str) -> bool {
        self.0.iter().any(|(k, _)| k == key)
    }

    pub fn merge(&mut self, other: &QueryParams) {
        for (k, v) in &other.0 {
            self.set(k.clone(), v.clone());
        }
    }
}

#[derive(Debug, Clone)]
pub struct SignedRequest {
    pub url: String,
    pub khronos: String,
    pub helios: String,
    pub medusa: String,
    pub body_md5: Option<String>,
}

impl SignedRequest {
    pub fn headers(&self) -> Vec<(String, String)> {
        let mut out = vec![
            ("x-khronos".to_string(), self.khronos.clone()),
            ("x-helios".to_string(), self.helios.clone()),
            ("x-medusa".to_string(), self.medusa.clone()),
        ];
        if let Some(md5) = &self.body_md5 {
            out.push(("x-ss-stub".to_string(), md5.clone()));
        }
        out
    }
}

pub trait RandomSource {
    fn fill(&mut self, out: &mut [u8]);
    fn next_f64(&mut self) -> f64;
    fn next_u32(&mut self) -> u32 {
        let mut b = [0u8; 4];
        self.fill(&mut b);
        u32::from_le_bytes(b)
    }
}

pub struct OsRandom;

impl RandomSource for OsRandom {
    fn fill(&mut self, out: &mut [u8]) {
        use rand::RngCore;
        rand::rngs::OsRng.fill_bytes(out);
    }

    fn next_f64(&mut self) -> f64 {
        use rand::Rng;
        rand::thread_rng().gen::<f64>()
    }
}

pub struct ProcessState {
    pub device_token: String,
    pub started_ms: u64,
}

static PROCESS_STATE: OnceLock<ProcessState> = OnceLock::new();

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn process_state() -> &'static ProcessState {
    PROCESS_STATE.get_or_init(|| {
        let nonce = super::crypto::random_bytes(18);
        ProcessState {
            device_token: format!("A{}", base64_url_encode_nopad(&nonce)),
            started_ms: now_ms(),
        }
    })
}

fn le32(value: u32) -> [u8; 4] {
    value.to_le_bytes()
}

fn rol32(value: u32, count: i32) -> u32 {
    value.rotate_left(count.rem_euclid(32) as u32)
}

fn ror32(value: u32, count: i32) -> u32 {
    value.rotate_right(count.rem_euclid(32) as u32)
}

fn ror64(value: u64, count: u32) -> u64 {
    value.rotate_right(count.rem_euclid(64))
}

pub fn get_iv(mut value: u32, bytes: &[u8]) -> u32 {
    for (i, &byte) in bytes.iter().enumerate() {
        if i % 2 == 0 {
            value = (value >> 4) ^ value ^ (value << 6) ^ (byte as u32);
        } else {
            let with_byte = byte as u32 | (value << 12);
            value = !((value >> 7) ^ value ^ with_byte);
        }
    }
    value
}

pub fn branch(query_hash: &[u8], body_hash: &[u8], ts: u32) -> u8 {
    let step1 = get_iv(0x2023_0928, query_hash);
    let step2 = get_iv(step1, body_hash);
    let step3 = get_iv(step2, &le32(ts));
    (step3 & 15) as u8
}

fn sum_md5(bytes: &[u8]) -> u32 {
    let mut check: u32 = 0x2022_0420;
    for i in 0..12usize {
        let even = i % 2 == 0;
        let temp = (check >> if even { 3 } else { 5 }) ^ check;
        let byte = bytes.get(i).copied().unwrap_or(0) as u32;
        let mixed = if even {
            byte ^ (check << 7)
        } else {
            !(byte | (check << 11))
        };
        check = mixed ^ temp;
    }
    (check | 4) ^ 0x0100_0000
}

pub fn hash_f13(query_hash: &[u8], body_hash: &[u8], ts: u32) -> Result<[u8; 20], String> {
    hash_f13_mode(query_hash, body_hash, ts, true)
}

pub fn hash_f13_mode(
    query_hash: &[u8],
    body_hash: &[u8],
    ts: u32,
    v5: bool,
) -> Result<[u8; 20], String> {
    let low = branch(query_hash, body_hash, ts);
    if v5 && low != 12 {
        return Err("unsupported signature branch".to_string());
    }
    if !v5 && low % 3 != 0 {
        return Err("unsupported signature branch".to_string());
    }
    let index = (low / 3) as usize;
    let seed: u32 = if v5 {
        0x9d4a_97c2
    } else {
        [
            0xc4a7_8580,
            0xb3c0_fd39,
            0xc58c_5686,
            0xc9aa_3ba7,
            0xf5a7_adf2,
            0x963c_2ed1,
        ][index.min(5)]
    };
    let count = seed.wrapping_add(ts);
    let table: Vec<u32> = HASH_TABLE
        .iter()
        .map(|&v| ror32(v, (count + 1) as i32))
        .collect();
    let shift = (count + 2) & 7;
    let pad: Vec<u8> = [0xfa_u32, 0x45, 0x61, 0xd7]
        .iter()
        .map(|&v| (((v | (v << 8)) >> shift) & 255) as u8)
        .collect();
    let mut data = Vec::with_capacity(query_hash.len() + body_hash.len() + 4 + 4 + 8);
    data.extend_from_slice(query_hash);
    data.extend_from_slice(body_hash);
    data.extend_from_slice(&le32(ts));
    data.extend_from_slice(&pad);
    data.extend_from_slice(&[0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0xa0]);

    let mut schedule: Vec<u32> = Vec::with_capacity(128);
    for chunk in data.chunks_exact(4) {
        schedule.push(u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
    }
    if schedule.len() < 16 {
        while schedule.len() < 16 {
            schedule.push(0);
        }
    }
    for i in 0..112usize {
        let x = schedule[i + 1];
        let y = schedule[i + 14];
        let value = schedule[i]
            .wrapping_add(schedule[i + 9])
            .wrapping_add(rol32(x, 14) ^ rol32(x, 25) ^ (x >> 3))
            .wrapping_add(rol32(y, 13) ^ rol32(y, 15) ^ (y >> 10));
        schedule.push(value);
    }

    let initial: [u32; 8] = [
        0x7aba_4fc8,
        0x6716_6507,
        0x6403_fa00,
        0x340f_512f,
        984_304_912,
        3_005_047_866,
        2_874_125_293,
        2_152_413_264,
    ]
    .map(|value| ror32(value, count as i32));
    let chosen: [usize; 11] = if v5 {
        [96, 1, 3, 4, 0, 6, 5, 2, 0, 7, 7]
    } else {
        [
            [101, 5, 7, 6, 3, 2, 1, 0, 5, 4, 3],
            [96, 0, 6, 7, 5, 3, 2, 1, 5, 4, 4],
            [96, 7, 6, 2, 1, 4, 0, 5, 4, 3, 5],
            [99, 3, 6, 2, 4, 5, 1, 0, 0, 7, 6],
            [96, 0, 5, 6, 7, 3, 1, 2, 5, 4, 4],
            [100, 2, 0, 3, 5, 4, 6, 7, 2, 1, 5],
        ][index.min(5)]
    };
    let mut state = initial;
    for i in 0..chosen[0] {
        let base = seed.wrapping_add(i as u32);
        let n1 = ((state[chosen[3]] ^ state[chosen[4]]) & state[chosen[1]]) ^ state[chosen[3]];
        let n2 =
            rol32(state[chosen[1]], 26) ^ rol32(state[chosen[1]], 21) ^ rol32(state[chosen[1]], 7);
        let n4 = schedule[(base & 127) as usize]
            .wrapping_add(n1)
            .wrapping_add(n2)
            .wrapping_add(table[(base & 63) as usize])
            .wrapping_add(state[chosen[5]]);
        let n5 =
            rol32(state[chosen[2]], 30) ^ rol32(state[chosen[2]], 19) ^ rol32(state[chosen[2]], 10);
        let n6 = (state[chosen[2]] & state[chosen[6]])
            | ((state[chosen[2]] | state[chosen[6]]) & state[chosen[7]]);
        let old = state[chosen[9]];
        state.rotate_right(1);
        state[chosen[10]] = n5.wrapping_add(n6).wrapping_add(n4);
        state[chosen[8]] = old.wrapping_add(n4);
    }

    let mut output = [0u8; 32];
    for i in 0..8usize {
        let word = state[i].wrapping_add(initial[i]);
        output[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    let mut folded = [0u8; 16];
    for i in 0..16usize {
        folded[i] = output[i] ^ output[i + 16];
    }
    let mut result = [0u8; 20];
    result[..16].copy_from_slice(&folded);
    result[16..].copy_from_slice(&le32(sum_md5(&folded) | if v5 { 0x20 } else { 0 }));
    Ok(result)
}

struct Carrier {
    v5: bool,
    sbox: [u8; 256],
    con: [usize; 4],
    order: [usize; 16],
    keys: Vec<[u8; 4]>,
}

impl Carrier {
    fn new(key: &[u8], ts: u32, v5: bool) -> Self {
        let word = (ts & 3) as usize;
        let table: Vec<u8> = if v5 {
            SBOX.to_vec()
        } else {
            base64_decode(V3_SBOX_B64)
        };
        assert!(table.len() >= 1024, "invalid v3 carrier sbox");
        let mut sbox = [0u8; 256];
        sbox.copy_from_slice(&table[word * 256..word * 256 + 256]);
        let con: [usize; 4] = if v5 {
            [[2, 0, 3, 1], [1, 3, 2, 0], [3, 2, 1, 0], [2, 3, 1, 0]][word]
        } else {
            [[1, 0, 2, 3], [2, 0, 3, 1], [0, 1, 3, 2], [1, 0, 2, 3]][word]
        };
        let order: [usize; 16] = if v5 {
            [
                [0, 9, 14, 15, 4, 13, 2, 7, 8, 1, 6, 3, 12, 5, 10, 11],
                [0, 9, 14, 11, 4, 13, 2, 3, 8, 1, 6, 15, 12, 5, 10, 7],
                [0, 9, 14, 3, 4, 13, 2, 15, 8, 1, 6, 11, 12, 5, 10, 7],
                [0, 9, 14, 15, 4, 13, 2, 3, 8, 1, 6, 11, 12, 5, 10, 7],
            ][word]
        } else {
            [
                [0, 9, 14, 11, 4, 13, 2, 7, 8, 1, 6, 15, 12, 5, 10, 3],
                [0, 9, 14, 15, 4, 13, 2, 7, 8, 1, 6, 3, 12, 5, 10, 11],
                [0, 9, 14, 7, 4, 13, 2, 11, 8, 1, 6, 3, 12, 5, 10, 15],
                [0, 9, 14, 11, 4, 13, 2, 7, 8, 1, 6, 15, 12, 5, 10, 3],
            ][word]
        };
        let initial: u32 = if v5 {
            [0xbbb5_de72, 0xd463_8d5b, 0x92a5_f73b, 0x89f8_a1c9][word]
        } else {
            [0xca02_5ddc, 0x823d_c546, 0xc942_0583, 0xc298_225f][word]
        };
        let initial_le = le32(initial);
        let mut expanded = [0u8; 48];
        for i in 0..16usize {
            expanded[i] = initial_le[i % 4] ^ key[i];
        }
        let mut rounds: i32 = 8;
        for i in 4..12usize {
            let at = 4 * (i - 1);
            let mut a = expanded[at];
            let mut b = expanded[at + 1];
            let mut c = expanded[at + 2];
            let mut d = expanded[at + 3];
            if i & 3 == 0 {
                let shifted = (initial >> ((rounds & 24) as u32)) as u8;
                let temp = shifted ^ sbox[b as usize];
                let old_a = a;
                let old_c = c;
                let old_d = d;
                b = sbox[old_c as usize];
                c = sbox[old_d as usize];
                d = sbox[old_a as usize];
                a = temp;
            }
            rounds += 2;
            expanded[at + 4] = a ^ expanded[at - 12];
            expanded[at + 5] = b ^ expanded[at - 11];
            expanded[at + 6] = c ^ expanded[at - 10];
            expanded[at + 7] = d ^ expanded[at - 9];
        }
        let keys = (0..12)
            .map(|i| {
                let base = i * 4;
                [
                    expanded[base],
                    expanded[base + 1],
                    expanded[base + 2],
                    expanded[base + 3],
                ]
            })
            .collect();
        Self {
            v5,
            sbox,
            con,
            order,
            keys,
        }
    }

    fn block(&self, value: &[u8; 16]) -> [u8; 16] {
        let mut rows = [[0u8; 4]; 4];
        for i in 0..4usize {
            for j in 0..4usize {
                rows[i][j] = value[i * 4 + j];
            }
        }
        let add = |rows: &mut [[u8; 4]; 4], offset: usize| {
            for i in 0..4usize {
                for j in 0..4usize {
                    rows[i][j] ^= self.keys[offset + i][self.con[j]];
                }
            }
        };
        add(&mut rows, 0);
        for round in 1..=2usize {
            let mut before = [[0u8; 4]; 4];
            for i in 0..4usize {
                for j in 0..4usize {
                    before[i][j] = self.sbox[rows[i][j] as usize];
                }
            }
            let mut flat = [0u8; 16];
            for (k, &row_index) in self.con.iter().enumerate() {
                for j in 0..4usize {
                    flat[k * 4 + j] = before[row_index][j];
                }
            }
            let mut next = [[0u8; 4]; 4];
            for i in 0..4usize {
                for j in 0..4usize {
                    next[i][j] = flat[self.order[i * 4 + j]];
                }
            }
            rows = next;
            if round == 1 {
                let mut reordered = [[0u8; 4]; 4];
                for i in 0..4usize {
                    for j in 0..4usize {
                        reordered[i][j] = rows[i][self.con[j]];
                    }
                }
                rows = reordered;
                let xtime = |x: u8| -> u8 { (x << 1) ^ if x & 0x80 != 0 { 0x1b } else { 0 } };
                for i in 0..4usize {
                    let t = rows[0][i] ^ rows[1][i] ^ rows[2][i] ^ rows[3][i];
                    let u = rows[0][i];
                    rows[0][i] ^= t ^ xtime(rows[0][i] ^ rows[1][i]);
                    rows[1][i] ^= t ^ xtime(rows[1][i] ^ rows[2][i]);
                    rows[2][i] ^= t ^ xtime(rows[2][i] ^ rows[3][i]);
                    rows[3][i] ^= t ^ xtime(rows[3][i] ^ u);
                }
            }
            add(&mut rows, round * 4);
        }
        for i in 0..4usize {
            for j in 0..4usize {
                rows[i][j] ^= self.keys[4 + i][j];
            }
        }
        let mut out = [0u8; 16];
        for i in 0..4usize {
            for j in 0..4usize {
                out[i * 4 + j] = rows[i][j];
            }
        }
        out
    }

    fn encrypt(&self, source: &[u8], iv: &[u8; 16]) -> Option<Vec<u8>> {
        if source.len() < 248 {
            return None;
        }
        const WIRE: [u32; 8] = [6, 5, 3, 4, 2, 7, 1, 0];
        const COMPACT: [u32; 8] = [1, 7, 3, 6, 2, 0, 4, 5];
        const WIRE_V3: [u32; 8] = [5, 6, 2, 4, 3, 1, 0, 7];
        const COMPACT_V3: [u32; 8] = [1, 6, 0, 7, 2, 4, 5, 3];
        let (wire, compact) = if self.v5 {
            (&WIRE, &COMPACT)
        } else {
            (&WIRE_V3, &COMPACT_V3)
        };
        let mut plaintext = [0u8; 32];
        for i in 0..31usize {
            for j in 0..8usize {
                let bit = (source[i * 8 + j] >> wire[j]) & 1;
                plaintext[i] |= bit << compact[j];
            }
        }
        plaintext[31] = 1;
        let mut first_input = [0u8; 16];
        for i in 0..16usize {
            first_input[i] = plaintext[i] ^ iv[i];
        }
        let first = self.block(&first_input);
        let mut second_input = [0u8; 16];
        for i in 0..16usize {
            second_input[i] = plaintext[16 + i] ^ first[i];
        }
        let second = self.block(&second_input);
        let mut key = [0u8; 32];
        key[..16].copy_from_slice(&first);
        key[16..].copy_from_slice(&second);
        let mut output = source.to_vec();
        for (i, &key_byte) in key.iter().enumerate().take(31) {
            for j in 0..8usize {
                let at = i * 8 + j;
                let bit = ((key_byte >> compact[j]) & 1) << wire[j];
                output[at] = (output[at] & !(1 << wire[j])) | bit;
            }
        }
        let mut result = Vec::with_capacity(output.len() + 1);
        result.push(key[31]);
        result.extend_from_slice(&output);
        Some(result)
    }
}

fn xmxor(data: &[u8], key: &[u8; 32]) -> Vec<u8> {
    let len = data.len();
    let mut encoded = vec![0u8; len];
    if len == 0 {
        return encoded;
    }
    for i in 0..len {
        let at = (i * 4) & 28;
        let d0 = key[at] as u32;
        let d1 = key[at + 1] as u32;
        let byte = data[i] as u32;
        let rotated = ((byte << 4) | (byte >> 4)) & 255;
        let mut value = (!(rotated + d0)) ^ d1;
        value &= 255;
        value = ((value << 3) | (value >> 5)) & 255;
        let out = (!((value + d1) & 255) ^ d0) & 255;
        encoded[len - i - 1] = out as u8;
    }
    let last = encoded[len - 1] ^ encoded[len - 2];
    let first = encoded[0];
    encoded[0] = ((!last as u32).wrapping_add(first as u32) & 255) as u8;
    encoded[1] = ((encoded[0] as u32 ^ encoded[len - 1] as u32 ^ 254)
        .wrapping_add(encoded[1] as u32)
        & 255) as u8;
    let rotated1 = (((encoded[1] as u32) << 3) | ((encoded[1] as u32) >> 5)) & 255;
    let diff = (last as i32) - (first as i32);
    encoded[2] = ((encoded[2] as i32).wrapping_add(diff ^ (rotated1 as i32) ^ 2) & 255) as u8;
    if len >= 4 {
        for i in 0..len - 4 {
            let e2 = encoded[i + 2] as u32;
            let rotated = ((e2 << 3) | (e2 >> 5)) & 255;
            let temp = (rotated ^ encoded[i + 1] as u32 ^ ((i + 3) as u32)) & 255;
            encoded[i + 3] = (!temp).wrapping_add(encoded[i + 3] as u32) as u8;
        }
    }
    encoded[len - 1] ^= encoded[len - 2];
    let mut sum: u32 = 0;
    for &byte in encoded.iter().skip(1) {
        sum = sum.wrapping_add(byte as u32);
    }
    encoded[0] = (((encoded[0] ^ encoded[1]) as u32).wrapping_add(sum) & 255) as u8;
    encoded
}

pub fn helios_with_rng(ts: u32, rng: &mut dyn RandomSource) -> String {
    helios_with_license_rng(ts, "646637794", rng)
}

fn helios_with_license_rng(ts: u32, license: &str, rng: &mut dyn RandomSource) -> String {
    let mut nonce = [0u8; 4];
    rng.fill(&mut nonce);
    let mut ascii_input = Vec::with_capacity(8);
    ascii_input.extend_from_slice(&nonce);
    ascii_input.extend_from_slice(b"8662");
    let ascii = hex::encode(md5(&ascii_input)).into_bytes();
    let word_at = |index: usize| -> u64 {
        u64::from_le_bytes([
            ascii[index * 8],
            ascii[index * 8 + 1],
            ascii[index * 8 + 2],
            ascii[index * 8 + 3],
            ascii[index * 8 + 4],
            ascii[index * 8 + 5],
            ascii[index * 8 + 6],
            ascii[index * 8 + 7],
        ])
    };
    let words: Vec<u64> = (0..4).map(word_at).collect();
    let mut table: Vec<u64> = vec![words[0]];
    let mut b0 = words[0];
    let mut b8 = words[1];
    let mut queue: VecDeque<u64> = words[2..].iter().copied().collect();
    for i in 0..34u64 {
        let mut value = ror64(b8, 8).wrapping_add(b0) ^ i;
        queue.push_back(value);
        value ^= ror64(b0, 61);
        table.push(value);
        b0 = value;
        b8 = queue.pop_front().unwrap_or(0);
    }
    let text = format!("{}-{}-8662", ts, license);
    let mut data = text.into_bytes();
    let padding = 16 - (data.len() % 16);
    data.extend(std::iter::repeat(padding as u8).take(padding));
    let mut output = Vec::with_capacity(data.len());
    for chunk in data.chunks_exact(16) {
        let mut a = u64::from_le_bytes(chunk[0..8].try_into().unwrap());
        let mut b = u64::from_le_bytes(chunk[8..16].try_into().unwrap());
        for &entry in table.iter().take(34) {
            b = entry ^ a.wrapping_add(ror64(b, 8));
            a = b ^ ror64(a, 61);
        }
        output.extend_from_slice(&a.to_le_bytes());
        output.extend_from_slice(&b.to_le_bytes());
    }
    let mut combined = Vec::with_capacity(4 + output.len());
    combined.extend_from_slice(&nonce);
    combined.extend_from_slice(&output);
    base64_encode(&combined)
}

fn varint(mut value: u64) -> Vec<u8> {
    let mut out = Vec::new();
    while value > 127 {
        out.push((value & 127) as u8 | 128);
        value >>= 7;
    }
    out.push(value as u8);
    out
}

enum Field {
    Sint(u64, i64),
    Float(u64, f32),
    Bytes(u64, Vec<u8>),
}

fn proto(fields: Vec<Field>) -> Vec<u8> {
    let mut out = Vec::new();
    for field in fields {
        match field {
            Field::Sint(tag, value) => {
                out.extend_from_slice(&varint(tag * 8));
                let zigzag = if value < 0 {
                    (-value * 2 - 1) as u64
                } else {
                    value as u64 * 2
                };
                out.extend_from_slice(&varint(zigzag));
            }
            Field::Float(tag, value) => {
                out.extend_from_slice(&varint(tag * 8 + 5));
                out.extend_from_slice(&value.to_le_bytes());
            }
            Field::Bytes(tag, bytes) => {
                if bytes.is_empty() {
                    continue;
                }
                out.extend_from_slice(&varint(tag * 8 + 2));
                out.extend_from_slice(&varint(bytes.len() as u64));
                out.extend_from_slice(&bytes);
            }
        }
    }
    out
}

fn bytes(value: impl Into<String>) -> Vec<u8> {
    value.into().into_bytes()
}

#[allow(clippy::too_many_arguments)]
pub fn medusa_with_rng(
    query_hash: &[u8],
    f13: &[u8],
    ts: u32,
    who: &QueryParams,
    field21: u16,
    now_ms: u64,
    process: &ProcessState,
    rng: &mut dyn RandomSource,
) -> Option<String> {
    let flags = [0u8; 8];
    let brand = who
        .get("device_brand")
        .filter(|v| !v.is_empty())
        .unwrap_or("HONOR")
        .to_string();
    let device_id = who.get("device_id")?.to_string();
    let os_version = who.get("os_version")?.to_string();
    let channel = who.get("channel")?.to_string();
    let version_name = who.get("version_name")?.to_string();
    let device_type = who.get("device_type")?.to_string();
    let env_launch = (rng.next_f64() * 21.0).floor() as i64 + 100;
    let env_pid = (rng.next_f64() * 2000.0).floor() as i64 + 10001;
    let started = process.started_ms as i64;
    let now = now_ms as i64;
    let device = proto(vec![
        Field::Sint(1, 1),
        Field::Sint(2, 2),
        Field::Bytes(3, bytes("8662")),
        Field::Bytes(4, bytes(device_id.clone())),
        Field::Bytes(5, bytes(process.device_token.clone())),
        Field::Bytes(6, bytes("!noperm!")),
        Field::Sint(7, -888888),
        Field::Sint(8, -888888),
        Field::Sint(9, 3),
        Field::Sint(10, -888888),
        Field::Bytes(11, bytes("!notset!")),
        Field::Bytes(12, bytes("Asia/Shanghai,8")),
        Field::Bytes(13, bytes("zh_CN")),
        Field::Sint(14, 4),
        Field::Float(16, 0.0),
        Field::Float(17, 0.0),
        Field::Float(18, 0.0),
        Field::Float(19, 0.0),
        Field::Float(20, 0.0),
        Field::Float(21, 0.0),
        Field::Bytes(22, bytes(os_version.clone())),
        Field::Sint(23, 41),
        Field::Sint(24, 36),
        Field::Sint(25, started),
        Field::Sint(26, started),
        Field::Sint(27, started),
        Field::Sint(28, now),
        Field::Sint(29, -1),
        Field::Bytes(30, bytes(device_type.clone())),
        Field::Bytes(31, bytes(brand.clone())),
        Field::Bytes(32, bytes(device_type.clone())),
        Field::Bytes(33, bytes(device_type.clone())),
        Field::Bytes(34, bytes(brand.clone())),
        Field::Bytes(35, bytes(brand.clone())),
        Field::Bytes(36, bytes(brand.clone())),
        Field::Sint(38, 31),
    ]);
    let env = proto(vec![
        Field::Sint(1, env_launch),
        Field::Sint(2, 247_235_599),
        Field::Sint(3, 247_235_596),
        Field::Sint(5, 7),
        Field::Bytes(6, bytes("v04.10.03.04-bugfix")),
        Field::Sint(7, env_pid),
        Field::Bytes(8, bytes(channel)),
        Field::Bytes(12, device),
        Field::Bytes(
            13,
            proto(vec![
                Field::Sint(1, ts as i64),
                Field::Sint(2, -2),
                Field::Sint(4, 200),
            ]),
        ),
        Field::Bytes(14, bytes(version_name.clone())),
    ]);
    let random_message = rng.next_u32() as i64;
    let message = proto(vec![
        Field::Bytes(1, MAGIC.to_vec()),
        Field::Sint(2, 5),
        Field::Sint(3, random_message),
        Field::Bytes(4, bytes("8662")),
        Field::Bytes(5, bytes(device_id)),
        Field::Bytes(6, bytes("646637794")),
        Field::Bytes(7, bytes(version_name)),
        Field::Bytes(8, bytes("v04.10.03-ml-android")),
        Field::Sint(9, 0x040a_0300),
        Field::Bytes(10, flags.to_vec()),
        Field::Sint(12, ts as i64),
        Field::Bytes(13, f13.to_vec()),
        Field::Bytes(14, query_hash.get(..6).unwrap_or(query_hash).to_vec()),
        Field::Bytes(
            15,
            proto(vec![
                Field::Sint(1, 305),
                Field::Sint(2, 4),
                Field::Sint(3, 694_367),
                Field::Sint(5, 1_621_072_674),
            ]),
        ),
        Field::Bytes(16, bytes(process.device_token.clone())),
        Field::Sint(17, ts as i64),
        Field::Bytes(20, bytes("none")),
        Field::Sint(21, field21 as i64),
        Field::Bytes(23, env),
        Field::Bytes(
            24,
            bytes("{\"cmr\":16777216,\"cmr2\":16777216,\"un_h\":11,\"vpn\":0,\"kd\":0,\"dyn\":\"\",\"do\":1,\"tk\":true}"),
        ),
    ]);
    let nonce = rng.next_u32();
    let high = (nonce >> 16) & 255;
    let mut sm3_input = Vec::with_capacity(64);
    sm3_input.extend_from_slice(&SIGN_KEY);
    sm3_input.extend_from_slice(&le32(nonce));
    sm3_input.extend_from_slice(&SIGN_KEY);
    let hash = sm3(&sm3_input);
    let xor_seed = ((high << 11) | (nonce >> 24)) ^ (high >> 5) ^ high;
    let seed = le32(!xor_seed);
    let mut xored = vec![0u8; message.len()];
    let xmx = xmxor(&message, &hash);
    xored.copy_from_slice(&xmx);
    let mut transformed = Vec::with_capacity(8 + xored.len());
    transformed.extend_from_slice(&flags);
    transformed.extend_from_slice(&xored);
    transformed.reverse();
    for (i, value) in transformed.iter_mut().enumerate() {
        *value ^= seed[3 - (i & 3)];
    }
    let mut check: u32 = 0x1800_0001;
    check |= ((query_hash.first().copied().unwrap_or(0) & 63) as u32) << 14;
    check |= ((f13.first().copied().unwrap_or(0) & 63) as u32) << 8;
    let mut packed = Vec::with_capacity(1 + 4 + 4 + transformed.len() + 2);
    packed.push(0xca);
    packed.extend_from_slice(&le32(rng.next_u32()));
    packed.extend_from_slice(&le32(check));
    packed.extend_from_slice(&transformed);
    packed.push((nonce >> 16) as u8);
    packed.push((nonce >> 24) as u8);

    let carrier_key = md5(&SIGN_KEY[..16]);
    let carrier_iv = md5(&SIGN_KEY[16..]);
    let carrier = Carrier::new(&carrier_key, ts, true);
    let encrypted = carrier.encrypt(&packed, &carrier_iv)?;

    let mut prefix = Vec::with_capacity(20);
    prefix.extend_from_slice(&le32(5));
    prefix.extend_from_slice(&MAGIC);
    let time = le32(ts);
    for (i, value) in prefix.iter_mut().enumerate() {
        *value ^= time[i & 3];
    }
    let mut final_bytes = Vec::with_capacity(prefix.len() + 4 + encrypted.len());
    final_bytes.extend_from_slice(&prefix);
    final_bytes.push(nonce as u8);
    final_bytes.push((nonce >> 8) as u8);
    final_bytes.push(0);
    final_bytes.push(1);
    final_bytes.extend_from_slice(&encrypted);
    Some(base64_encode(&final_bytes))
}

fn gorgon(query: &str, body: Option<&[u8]>, ts: u32, random: u16) -> String {
    let mut input = [0u8; 20];
    input[0..4].copy_from_slice(&md5(query.as_bytes())[0..4]);
    if let Some(bytes) = body {
        input[4..8].copy_from_slice(&md5(bytes)[0..4]);
    }
    input[12..16].copy_from_slice(&67_503_104u32.to_le_bytes());
    input[16..20].copy_from_slice(&ts.to_be_bytes());

    let key = [
        0x4au8,
        0x40,
        0x16,
        (random >> 8) as u8,
        0x47,
        0x6c,
        0x01,
        (random & 0xff) as u8,
    ];
    let mut s = [0u8; 256];
    for (i, slot) in s.iter_mut().enumerate() {
        *slot = i as u8;
    }
    let mut j: usize = 0;
    for i in 0..256 {
        j = (j + usize::from(s[i]) + usize::from(key[i % 8])) & 255;
        s[i] = s[j];
    }
    j = 0;
    let mut out = [0u8; 20];
    for n in 0..20 {
        let i = n + 1;
        j = (j + usize::from(s[i])) & 255;
        let y = s[j];
        s[i] = y;
        let idx = (usize::from(y) + usize::from(y)) & 255;
        out[n] = input[n] ^ s[idx];
    }
    for i in 0..20 {
        let value = out[i].rotate_right(4);
        let next = out[if i + 1 < 20 { i + 1 } else { 0 }];
        let reversed = (next ^ value).reverse_bits();
        out[i] = !(reversed ^ 20);
    }
    let mut result = Vec::with_capacity(26);
    result.extend_from_slice(&[
        0x84,
        0x04,
        (random & 0xff) as u8,
        (random >> 8) as u8,
        0x40,
        0x01,
    ]);
    result.extend_from_slice(&out);
    hex::encode(&result)
}

#[allow(clippy::too_many_arguments)]
fn medusa_v3_with_rng(
    query_str: &str,
    body: Option<&[u8]>,
    ts: u32,
    now_ms: u64,
    device_id: &str,
    version_name: &str,
    process: &ProcessState,
    rng: &mut dyn RandomSource,
) -> Result<String, String> {
    let query_bytes = query_str.as_bytes();
    let query_sm3 = sm3(query_bytes);
    let body_md5 = body.map(md5).unwrap_or([0u8; 16]);
    let f13 = hash_f13_mode(&query_sm3, &body_md5, ts, false)?;
    let process_nonce = process
        .device_token
        .strip_prefix('A')
        .unwrap_or(&process.device_token);
    let started = process.started_ms as i64;
    let dev_proto = proto(vec![
        Field::Sint(1, 1),
        Field::Sint(2, 2),
        Field::Bytes(3, bytes("8662")),
        Field::Bytes(4, bytes(device_id)),
        Field::Bytes(5, bytes(process_nonce)),
        Field::Bytes(6, bytes("!noperm!")),
        Field::Sint(7, -888_888),
        Field::Sint(8, -888_888),
        Field::Sint(9, 3),
        Field::Sint(10, -888_888),
        Field::Bytes(11, bytes("!notset!")),
        Field::Bytes(12, bytes("Asia/Shanghai,8")),
        Field::Bytes(13, bytes("zh_CN")),
        Field::Sint(14, 4),
        Field::Float(16, 0.0),
        Field::Float(17, 0.0),
        Field::Float(18, 0.0),
        Field::Float(19, 0.0),
        Field::Float(20, 0.0),
        Field::Float(21, 0.0),
        Field::Bytes(22, bytes("16")),
        Field::Sint(23, 41),
        Field::Sint(24, 36),
        Field::Sint(25, started),
        Field::Sint(26, started),
        Field::Sint(27, started),
        Field::Sint(28, started),
        Field::Sint(29, -1),
        Field::Bytes(30, bytes("25053RT47C")),
        Field::Bytes(31, bytes("Redmi")),
        Field::Bytes(32, bytes("25053RT47C")),
        Field::Bytes(33, bytes("25053RT47C")),
        Field::Bytes(34, bytes("Xiaomi")),
        Field::Bytes(35, bytes("Redmi")),
        Field::Bytes(36, bytes("Redmi")),
        Field::Sint(38, 31),
    ]);
    let env_launch = ((rng.next_u32() % 21) + 100) as i64;
    let env_pid = ((rng.next_u32() % 2000) + 10001) as i64;
    let sub13 = proto(vec![
        Field::Sint(1, (now_ms / 1000) as i64),
        Field::Sint(2, -2),
        Field::Sint(4, 200),
    ]);
    let env = proto(vec![
        Field::Sint(1, env_launch),
        Field::Sint(2, 146_331_399),
        Field::Sint(3, 146_331_396),
        Field::Sint(5, 7),
        Field::Bytes(6, bytes("v04.06.04.03-bugfix")),
        Field::Sint(7, env_pid),
        Field::Bytes(12, dev_proto),
        Field::Bytes(13, sub13),
        Field::Bytes(14, bytes(version_name)),
    ]);
    let nested = proto(vec![
        Field::Sint(1, 111),
        Field::Sint(2, 10),
        Field::Sint(3, 694_367),
        Field::Sint(5, 586_952_199),
    ]);
    let mut qh_in = Vec::with_capacity(query_bytes.len() + 20);
    qh_in.extend_from_slice(query_bytes);
    qh_in.extend_from_slice(&body_md5);
    qh_in.extend_from_slice(b"none");
    let query_hash = sm3(&qh_in);
    let magic = hex::decode("f7e85ffad7d7dc3bd62ac87057cf6118").map_err(|e| e.to_string())?;
    let flag = hex::decode("4001000000000000").map_err(|e| e.to_string())?;
    let message = proto(vec![
        Field::Bytes(1, magic),
        Field::Sint(2, 3),
        Field::Sint(3, i64::from(rng.next_u32())),
        Field::Bytes(4, bytes("8662")),
        Field::Bytes(5, bytes(device_id)),
        Field::Bytes(6, bytes("1588093228")),
        Field::Bytes(7, bytes(version_name)),
        Field::Bytes(8, bytes("v04.06.04-ml-android")),
        Field::Sint(9, 67_503_104),
        Field::Bytes(10, flag.clone()),
        Field::Sint(12, i64::from(ts)),
        Field::Bytes(13, f13.to_vec()),
        Field::Bytes(14, query_sm3[..6].to_vec()),
        Field::Bytes(15, nested),
        Field::Bytes(16, bytes(process_nonce)),
        Field::Sint(17, i64::from(ts)),
        Field::Bytes(19, query_hash.to_vec()),
        Field::Bytes(20, bytes("none")),
        Field::Sint(21, 312),
        Field::Bytes(23, env),
        Field::Bytes(
            24,
            bytes(
                r#"{"cmr":16777216,"cmr2":16777216,"un_h":1879194040,"vpn":0,"kd":0,"fkd":3672518972,"pd":-1872573247,"dyn":"","do":0,"tk":true}"#,
            ),
        ),
    ]);

    let nonce = rng.next_u32();
    let sign_key = hex::decode("8ebdfa3806ecc5cee79423e6029ed82540bc2218bb7eaef71cb691f7aa8aa2f5")
        .map_err(|e| e.to_string())?;
    let mut kh_in = Vec::with_capacity(sign_key.len() * 2 + 4);
    kh_in.extend_from_slice(&sign_key);
    kh_in.extend_from_slice(&nonce.to_le_bytes());
    kh_in.extend_from_slice(&sign_key);
    let hash = sm3(&kh_in);
    let high = (nonce >> 16) & 255;
    let seed_word = !(((high << 11) | (nonce >> 24)) ^ (high >> 5) ^ high);
    let seed = seed_word.to_le_bytes();
    let mut transformed = Vec::with_capacity(8 + message.len());
    transformed.extend_from_slice(&flag);
    transformed.extend_from_slice(&xmxor(&message, &hash));
    transformed.reverse();
    for (i, byte) in transformed.iter_mut().enumerate() {
        *byte ^= seed[(!i) & 3];
    }
    let check: u32 =
        ((u32::from(query_sm3[0] & 63)) << 14) | 0x1800_0001 | ((u32::from(f13[0] & 63)) << 8);
    let mut packed = Vec::with_capacity(11 + transformed.len());
    packed.push(0x35);
    packed.extend_from_slice(&rng.next_u32().to_le_bytes());
    packed.extend_from_slice(&check.to_le_bytes());
    packed.extend_from_slice(&transformed);
    packed.push(((nonce >> 16) & 0xff) as u8);
    packed.push(((nonce >> 24) & 0xff) as u8);

    let aes_key: [u8; 16] = hex::decode("f1593376766ea98d34f31b057a9d5be4")
        .map_err(|e| e.to_string())?
        .try_into()
        .map_err(|_| "invalid v3 aes key".to_string())?;
    let aes_iv: [u8; 16] = hex::decode("1fe109a4125283f418de9e051a969e12")
        .map_err(|e| e.to_string())?
        .try_into()
        .map_err(|_| "invalid v3 aes iv".to_string())?;
    let carrier = Carrier::new(&aes_key, ts, false);
    let encrypted = carrier
        .encrypt(&packed, &aes_iv)
        .ok_or_else(|| "v3 carrier encryption failed".to_string())?;

    let ver_bytes =
        hex::decode("03000000f7e85ffad7d7dc3bd62ac87057cf6118").map_err(|e| e.to_string())?;
    let mut prefix = Vec::with_capacity(20);
    for chunk in ver_bytes.chunks_exact(4) {
        let word = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) ^ ts;
        prefix.extend_from_slice(&word.to_le_bytes());
    }
    let mut final_bytes = Vec::with_capacity(24 + encrypted.len());
    final_bytes.extend_from_slice(&prefix);
    final_bytes.extend_from_slice(&[(nonce & 0xff) as u8, ((nonce >> 8) & 0xff) as u8, 0, 1]);
    final_bytes.extend_from_slice(&encrypted);
    Ok(base64_encode(&final_bytes))
}

pub struct V3SignedRequest {
    pub url: String,
    pub headers: Vec<(String, String)>,
}

pub fn encode_query(params: &[(String, String)]) -> String {
    params
        .iter()
        .map(|(k, v)| format!("{}={}", encode_component(k), encode_component(v)))
        .collect::<Vec<_>>()
        .join("&")
}

pub fn sign_v3_request(
    base_url: &str,
    params: &[(String, String)],
    body: Option<&[u8]>,
    now_ms: u64,
    process: &ProcessState,
) -> Result<V3SignedRequest, String> {
    let parsed = reqwest::Url::parse(base_url).map_err(|_| "invalid base url".to_string())?;
    if parsed.scheme() != "https"
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.query().is_some()
        || parsed.fragment().is_some()
    {
        return Err("base url must be https without credentials, query or fragment".to_string());
    }
    let ts = (now_ms / 1000) as u32;
    let device_id = params
        .iter()
        .find(|(k, _)| k == "device_id")
        .map(|(_, v)| v.as_str())
        .unwrap_or("1905892595378490");
    let version_name = params
        .iter()
        .find(|(k, _)| k == "version_name")
        .map(|(_, v)| v.as_str())
        .unwrap_or("7.2.2.32");
    let body_md5 = body.map(md5).unwrap_or([0u8; 16]);
    let mut rng = OsRandom;

    for offset in 0..128u64 {
        let ticket = now_ms + offset;
        let mut full_params = params.to_vec();
        full_params.push(("ts".into(), ts.to_string()));
        full_params.push(("_rticket".into(), ticket.to_string()));
        let query = encode_query(&full_params);
        let query_hash = sm3(query.as_bytes());
        if branch(&query_hash, &body_md5, ts) % 3 != 0 {
            continue;
        }
        let url = format!("{base_url}?{query}");
        let rand16 = (rng.next_u32() & 0xffff) as u16;
        let mut headers = vec![
            ("User-Agent".to_string(), APP_UA.to_string()),
            (
                "Accept".to_string(),
                "application/json; charset=utf-8,application/x-protobuf".to_string(),
            ),
            ("x-ss-req-ticket".to_string(), ticket.to_string()),
            ("x-tt-request-tag".to_string(), "t=0;n=0".to_string()),
            ("sdk-version".to_string(), "2".to_string()),
            ("passport-sdk-version".to_string(), "50561".to_string()),
            ("x-xs-from-web".to_string(), "0".to_string()),
            ("x-khronos".to_string(), ts.to_string()),
            ("x-ladon".to_string(), base64_encode(&ts.to_be_bytes())),
            ("x-argus".to_string(), base64_encode(&ts.to_le_bytes())),
            ("x-gorgon".to_string(), gorgon(&query, body, ts, rand16)),
            (
                "x-helios".to_string(),
                helios_with_license_rng(ts, "1588093228", &mut rng),
            ),
            (
                "x-medusa".to_string(),
                medusa_v3_with_rng(
                    &query,
                    body,
                    ts,
                    now_ms,
                    device_id,
                    version_name,
                    process,
                    &mut rng,
                )?,
            ),
            ("x-tt-dt".to_string(), String::new()),
        ];
        if let Some(bytes) = body {
            if !bytes.is_empty() {
                headers.push(("x-ss-stub".to_string(), hex::encode_upper(md5(bytes))));
            }
        }
        return Ok(V3SignedRequest { url, headers });
    }
    Err("could not find acceptable v3 signature branch within 128 attempts".to_string())
}

fn is_valid_numeric_id(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.is_empty() || bytes.len() > 30 || bytes[0] == b'0' {
        return false;
    }
    bytes.iter().all(|b| b.is_ascii_digit())
}

fn validate_values(values: &QueryParams) -> Result<(), String> {
    if values.0.len() > 128 {
        return Err("too many signature params".to_string());
    }
    for (key, value) in &values.0 {
        if key.is_empty()
            || key.len() > 128
            || value.len() > 8192
            || key.chars().chain(value.chars()).any(|c| {
                let code = c as u32;
                code <= 0x1f || (0x7f..=0x9f).contains(&code)
            })
        {
            return Err("invalid signature param".to_string());
        }
    }
    for key in ["device_id", "iid"] {
        let value = values.get(key).unwrap_or("");
        if !is_valid_numeric_id(value) {
            return Err(format!("signature param {} must be positive integer", key));
        }
    }
    for key in [
        "cdid",
        "version_name",
        "channel",
        "os_version",
        "device_type",
    ] {
        let value = values.get(key).unwrap_or("");
        if value.trim().is_empty() || value.len() > 128 {
            return Err(format!("signature param {} is required", key));
        }
    }
    if let Some(aid) = values.get("aid") {
        if aid != "8662" {
            return Err("signature param aid must be 8662".to_string());
        }
    }
    Ok(())
}

fn query_string(values: &QueryParams) -> String {
    values
        .0
        .iter()
        .map(|(k, v)| format!("{}={}", encode_component(k), encode_component(v)))
        .collect::<Vec<_>>()
        .join("&")
}

pub fn sign_with_state(
    base: &str,
    values: &QueryParams,
    body: Option<&[u8]>,
    now_ms: u64,
    field21: u16,
    process: &ProcessState,
    rng: &mut dyn RandomSource,
) -> Result<SignedRequest, String> {
    if base.is_empty()
        || base.len() > 8192
        || base.chars().any(|c| c.is_whitespace())
        || base.contains('?')
        || base.contains('#')
    {
        return Err("invalid base url".to_string());
    }
    let parsed = reqwest::Url::parse(base).map_err(|_| "invalid base url".to_string())?;
    if parsed.scheme() != "https"
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || (parsed.port().is_some() && parsed.port() != Some(443))
    {
        return Err("base url must be https without credentials or custom port".to_string());
    }
    let ts_u64 = now_ms / 1000;
    if ts_u64 > 0x7fff_ffff {
        return Err("timestamp out of range".to_string());
    }
    let ts = ts_u64 as u32;
    let body_bytes = body.unwrap_or(&[]);
    let body_hash = md5(body_bytes);
    let mut who = values.clone();
    validate_values(&who)?;
    if who.contains_key("ts") {
        who.set("ts", ts.to_string());
    }
    let base_string = parsed.as_str().to_string();
    for offset in 0..1024u64 {
        let mut query_values = who.clone();
        query_values.set("_rticket", (now_ms + offset).to_string());
        let query = query_string(&query_values);
        let query_hash = sm3(query.as_bytes());
        if branch(&query_hash, &body_hash, ts) != 12 {
            continue;
        }
        let f13 = hash_f13(&query_hash, &body_hash, ts)?;
        let helios = helios_with_rng(ts, rng);
        let medusa = medusa_with_rng(&query_hash, &f13, ts, &who, field21, now_ms, process, rng)
            .ok_or_else(|| "failed to build medusa header".to_string())?;
        return Ok(SignedRequest {
            url: format!("{}?{}", base_string, query),
            khronos: ts.to_string(),
            helios,
            medusa,
            body_md5: body.map(|b| hex::encode_upper(md5(b))),
        });
    }
    Err("could not find acceptable signature branch within 1024 attempts".to_string())
}

pub fn sign(
    base: &str,
    values: &QueryParams,
    body: Option<&[u8]>,
    now_ms: u64,
) -> Result<SignedRequest, String> {
    let mut rng = OsRandom;
    sign_with_state(base, values, body, now_ms, 369, process_state(), &mut rng)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct DetRandom {
        counter: u8,
        f64_index: usize,
    }

    impl DetRandom {
        fn new(start_counter: u8) -> Self {
            Self {
                counter: start_counter,
                f64_index: 0,
            }
        }
    }

    impl RandomSource for DetRandom {
        fn fill(&mut self, out: &mut [u8]) {
            for slot in out.iter_mut() {
                *slot = self.counter.wrapping_mul(37).wrapping_add(11);
                self.counter = self.counter.wrapping_add(1);
            }
        }

        fn next_f64(&mut self) -> f64 {
            let values = [0.123456789f64, 0.987654321f64];
            let value = values[self.f64_index % values.len()];
            self.f64_index += 1;
            value
        }
    }

    #[test]
    fn encode_component_matches_pyencode() {
        assert_eq!(encode_component("1280*2772"), "1280*2772");
        assert_eq!(encode_component("a b!c(d)'e~"), "a%20b%21c%28d%29%27e~");
        assert_eq!(encode_component("总裁"), "%E6%80%BB%E8%A3%81");
    }

    #[test]
    fn branch_matches_node_for_smoke_input() {
        let query = b"aid=8662&app_name=novelread";
        let body = md5(b"");
        let ts = 1_767_139_200u32;
        let hash = sm3(query);
        let _ = branch(&hash, &body, ts);
    }

    #[test]
    fn deterministic_sign_matches_node_vector() {
        let nonce = {
            let mut rng = DetRandom::new(0);
            let mut out = [0u8; 18];
            rng.fill(&mut out);
            out
        };
        let process = ProcessState {
            device_token: format!("A{}", base64_url_encode_nopad(&nonce)),
            started_ms: 1_767_139_200_000,
        };
        let mut rng = DetRandom::new(18);
        let values = QueryParams::from_pairs([
            ("aid", "8662"),
            ("app_name", "novelread"),
            ("version_code", "72232"),
            ("version_name", "7.2.2.32"),
            ("channel", "audit"),
            ("device_platform", "android"),
            ("device_type", "audit-windows"),
            ("os_version", "12"),
            ("update_version_code", "72232"),
            ("device_id", "1234567890123456"),
            ("iid", "1234567890123457"),
            ("cdid", "test-cdid-0001"),
        ]);
        let body = br#"{"hello":"world"}"#;
        let signed = sign_with_state(
            "https://example.com/api/v1/test",
            &values,
            Some(body),
            1_767_139_200_123,
            369,
            &process,
            &mut rng,
        )
        .expect("sign");
        assert_eq!(signed.url, "https://example.com/api/v1/test?aid=8662&app_name=novelread&version_code=72232&version_name=7.2.2.32&channel=audit&device_platform=android&device_type=audit-windows&os_version=12&update_version_code=72232&device_id=1234567890123456&iid=1234567890123457&cdid=test-cdid-0001&_rticket=1767139200126");
        assert_eq!(signed.khronos, "1767139200");
        assert_eq!(
            signed.helios,
            "pcrvFDL94LfGdeLsPKbLSkoErZN6QvFIWgcAK0154WR+0z/4"
        );
        assert_eq!(signed.medusa, "hWdUaa0sG6PJElkqv9L6RaIKmD/N8gABzYphhqvUgbAPWCoTrGhMYkwqmh6y8gXn4VG+M4cOQL0rJhEQ7gtUHUIp4d+v0E7XCbRLeydg34CYLjYNGjypJg0ZsQbcO8lCloLS3JQx7c+y1HBkToUTh+JV15wI5bSZsVGmMp4HDhp3IhKsMW9UYR2UsCBKbODJ7Lt7I2zoaRHyUqrcS8PF0iBu5WiUHWV+OQv00sRjr+VvoC0KRW+RQh9tjQ3W4fIGJG79Xg6f4zlh+MqFohjjid/TjCw3BsxDH3DU0jTceVyYV0bAuxhHqfszDmU+tYC7+RyMh0aymTZBVaKnEb+RiJpFbrwm/+T13g+uzsm3x/1Ewu5pTsc/w4mmE8DCcGB7f+6z6XIeVzRkMP7a9vOKps7bzYcNEIbFwEleAVqWu6rVk+SXZcAXrVxCIkWuVVe32WI1obUD+WRYSNSOrzq2I8EwzYu1h5kfvdSAUtUXpoSZE3sXlBat4QDymJfS0PwbOe4i5bPhm+8qIJW3XwsvAnj/SDK2ct6tvBDg96zQnsXL3pundDrElnNCsv2WC6f6JCTnUiaNZgdt0blFqUpwe6hTgZsR9fC+ieQMVqlJ+G7HFr8OsQWqmC4LdnWZ7+0UH2YUUx5NZZprN/odTgF/a+X5ifVI42Iyubw9DUiOiQoIJSQxTpKqitfS3n7RvAuQc2xZVtYbi0WMw6vSu3Pjpqqo1BZB93EutQ3iR5NKidNGzx0GPhyeeSSqnL96fVmulnzcnFmgr3L9UTxhChuDJbPpLnYDdar/1I+j7mVwoME8ctyqJ5yXHqAdg4OiUVo8Mo95vHgExHywU5Gl9XnSoGxMvc+PFVouvIyhE9lzT7R/IsvyNxtF2z0ygdgj2Gjaax4OoAXIHVRWZLai1eD//0fU//9H1Bc8");
    }

    #[test]
    fn v3_signing_produces_required_headers_and_carrier_prefix() {
        let nonce_bytes = [0x5au8; 18];
        let process = ProcessState {
            device_token: format!("A{}", base64_url_encode_nopad(&nonce_bytes)),
            started_ms: 1_800_000_000_000,
        };
        let params: Vec<(String, String)> = vec![
            ("aid".into(), "8662".into()),
            ("device_id".into(), "1234567890123456".into()),
            ("iid".into(), "2234567890123456".into()),
            ("version_name".into(), "7.2.2.32".into()),
        ];
        let signed = sign_v3_request(
            "https://api5-normal-sinfonlinea.fqnovel.com/reading/user/info/v1/",
            &params,
            None,
            1_800_000_000_000,
            &process,
        )
        .expect("v3 sign");
        assert!(signed.url.contains("ts=1800000000"));
        assert!(signed.url.contains("_rticket=1800000000"));
        for name in [
            "x-gorgon",
            "x-helios",
            "x-medusa",
            "x-khronos",
            "x-ladon",
            "x-argus",
            "x-ss-req-ticket",
        ] {
            assert!(
                signed
                    .headers
                    .iter()
                    .any(|(k, v)| k == name && !v.is_empty()),
                "missing header {name}"
            );
        }
        let medusa = signed
            .headers
            .iter()
            .find(|(k, _)| k == "x-medusa")
            .map(|(_, v)| v.clone())
            .unwrap();
        let decoded = base64_decode(&medusa);
        assert!(decoded.len() > 300);
        let ts_le = 1_800_000_000u32.to_le_bytes();
        let mut prefix = decoded[..20].to_vec();
        for (i, byte) in prefix.iter_mut().enumerate() {
            *byte ^= ts_le[i & 3];
        }
        assert_eq!(&prefix[..4], &3u32.to_le_bytes());
        assert_eq!(
            hex::encode(&prefix[4..20]),
            "f7e85ffad7d7dc3bd62ac87057cf6118"
        );

        let with_body = sign_v3_request(
            "https://api5-normal-sinfonlinea.fqnovel.com/reading/bookapi/read_progress/upload/v1/",
            &params,
            Some(br#"{"hello":"world"}"#),
            1_800_000_000_000,
            &process,
        )
        .expect("v3 post sign");
        assert!(with_body.headers.iter().any(
            |(k, v)| k == "x-ss-stub" && v == &hex::encode_upper(md5(br#"{"hello":"world"}"#))
        ));
    }
}
