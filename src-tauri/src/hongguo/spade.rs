use super::crypto::{base64_decode, popcount};

fn strncmp0(a: &[u8], b: &[u8], n: usize) -> bool {
    for k in 0..n {
        let ca = a.get(k).copied().unwrap_or(0);
        let cb = b.get(k).copied().unwrap_or(0);
        if ca != cb {
            return false;
        }
        if ca == 0 {
            return true;
        }
    }
    true
}

pub fn unwrap_v1(spade: &[u8], flag: u8) -> Option<String> {
    let len = spade.len();
    if len < 3 {
        return None;
    }
    let b_var5 = spade[0] ^ spade[1] ^ spade[2];
    if b_var5 <= 0x30 {
        return None;
    }
    let i_var9 = b_var5 as usize - 0x30;
    let u_var1_i = len as i64 - b_var5 as i64 + 0x2f;
    if u_var1_i < 1 || 1 + u_var1_i > len as i64 {
        return None;
    }
    let u_var1 = u_var1_i as usize;
    let mut dest = spade[1..1 + u_var1].to_vec();

    if len < i_var9 + 2 {
        return None;
    }
    let b16 = spade[len - i_var9 - 2];
    let b14 = spade[len - i_var9 - 1];
    let mut s1 = vec![0u8; i_var9];
    for i in 0..i_var9 {
        s1[i] = b14 ^ b16 ^ spade[i + (len - i_var9)];
    }
    if strncmp0(&s1, b"app_v2", i_var9) || strncmp0(&s1, b"web_v2", i_var9) {
        return None;
    }

    let mut cur14: u8 = 0x55;
    let mut cur16: u8 = 0xfa;
    for (i, slot) in dest.iter_mut().enumerate().take(u_var1) {
        let b6 = *slot;
        let pop = popcount(i as u32) as i32;
        let c_var4 = if flag != 0 { pop + 0x15 } else { -0x15 - pop };
        let mut b3 = b6;
        let mut b7 = cur14;
        if i & 1 == 1 {
            b3 = cur16;
            b7 = b6;
            cur16 = cur14;
        }
        *slot = (c_var4 + (cur16 ^ b6) as i32) as u8;
        cur14 = b7;
        cur16 = b3;
    }

    let b0 = dest[0];
    let u11: usize = if (0x30..=0x39).contains(&b0) {
        (b0 - 0x30) as usize
    } else if (0x61..=0x7a).contains(&b0) {
        (b0 - 0x57) as usize
    } else {
        return None;
    };
    if u_var1 < u11 + 2 {
        return None;
    }
    let iv9 = u_var1 - u11;
    if iv9 < 2 {
        return None;
    }
    let key_bytes = &dest[1..iv9];
    Some(key_bytes.iter().map(|&b| b as char).collect())
}

pub fn is_valid_key(key: &str) -> bool {
    key.len() == 32
        && key
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub fn spade_to_key(spade_b64: &str, flag: u8) -> Option<(String, u8)> {
    let raw = base64_decode(spade_b64);
    if raw.is_empty() {
        return None;
    }
    if let Some(key) = unwrap_v1(&raw, flag) {
        if is_valid_key(&key) {
            return Some((key, flag));
        }
    }
    let alt = 1 - flag;
    if let Some(key) = unwrap_v1(&raw, alt) {
        if is_valid_key(&key) {
            return Some((key, alt));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRUTH: [(&str, &str); 5] = [
        (
            "93bc1df253ba1bf7618b19c448b806f64d810afc45b715fe5eb925f26cbf12f541ba098282",
            "287216bfa89e662a0f748120c305e199",
        ),
        (
            "a1bc2ff164b91df04dbf00f17dba00f47cbb35c27b922aec67a628eb52972fdc7ea036a7a7",
            "d742b28967e4e6c92b699f4375add27f",
        ),
        (
            "9cbc12fb588721cd69b739f977b70be7429c08e074990ec847843dcc738638cf76b33ebcbc",
            "113fb30d9767d80e3edbb905b052204f",
        ),
        (
            "a3bc2df760ba2bc27b8b34c04a8907f557be19f249be35c748ba03f64fbc1ff161ba29a2a2",
            "b5674a8384f25d757585dadf343274d5",
        ),
        (
            "9cbc12f45aba11f76fb814f444bd15f459b225cb5e8c15dd459a0fd170ac0ad358aa108b8b",
            "121846f9d5829130ebc0397023feaf8c",
        ),
    ];

    #[test]
    fn unwrap_matches_truth_vectors() {
        for (spade_hex, expected) in TRUTH {
            let raw = hex::decode(spade_hex).unwrap();
            let key = unwrap_v1(&raw, 0).expect("unwrap");
            assert_eq!(key, expected);
            assert!(is_valid_key(&key));
        }
    }
}
