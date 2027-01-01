use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use super::mp4;
use crate::hongguo::spade::spade_to_key;

pub struct DecryptOutcome {
    pub path: PathBuf,
    #[allow(dead_code)]
    pub key: String,
    #[allow(dead_code)]
    pub decrypted_samples: usize,
    pub stripped: bool,
}

fn read_file_range(file: &mut File, off: u64, len: usize) -> Result<Vec<u8>, String> {
    file.seek(SeekFrom::Start(off))
        .map_err(|e| format!("定位读取失败: {}", e))?;
    let mut buf = vec![0u8; len];
    file.read_exact(&mut buf)
        .map_err(|e| format!("读取失败: {}", e))?;
    Ok(buf)
}

pub fn decrypt_encrypted_mp4(
    spade_b64: &str,
    raw_path: &Path,
    play_path: &Path,
) -> Result<DecryptOutcome, String> {
    let (key_hex, _flag) = spade_to_key(spade_b64, 0)
        .filter(|(k, _)| k.len() == 32)
        .ok_or_else(|| "spade 解包失败（可能为 ver2/AES-GCM 或格式异常）".to_string())?;
    let key_vec = hex::decode(&key_hex).map_err(|_| "content key 不是有效十六进制".to_string())?;
    let key: [u8; 16] = key_vec
        .try_into()
        .map_err(|_| "content key 长度非法".to_string())?;
    let outcome = decrypt_with_key(raw_path, play_path, &key)?;
    Ok(DecryptOutcome {
        key: key_hex,
        ..outcome
    })
}

pub fn decrypt_with_key(
    raw_path: &Path,
    play_path: &Path,
    key: &[u8; 16],
) -> Result<DecryptOutcome, String> {
    let mut probe = File::open(raw_path).map_err(|e| format!("打开密文文件失败: {}", e))?;
    let file_len = probe
        .metadata()
        .map_err(|e| format!("读取密文文件信息失败: {}", e))?
        .len();
    let (moov_start, moov_size) =
        mp4::find_moov(&mut probe, file_len).ok_or_else(|| "密文文件无 moov 盒".to_string())?;
    if moov_size > 0x7FFF_FFF7 {
        return Err("moov 段异常过大，无法载入内存".to_string());
    }
    let moov_buf = read_file_range(&mut probe, moov_start, moov_size as usize)?;
    drop(probe);

    let analysis = {
        let view = mp4::View::new(&moov_buf, moov_start);
        mp4::analyze_encrypted_tracks(&view)?
    };
    if analysis.tracks.is_empty() {
        return Err("密文文件无加密轨".to_string());
    }
    let video_idx = analysis
        .tracks
        .iter()
        .position(|t| t.handler == "vide")
        .unwrap_or(0);

    let mut file = File::options()
        .read(true)
        .write(true)
        .open(raw_path)
        .map_err(|e| format!("以读写方式打开密文失败: {}", e))?;

    let candidates = mp4::track_base_iv_candidates(&analysis.tracks[video_idx]);
    let video_iv = mp4::verify_video_iv(&mut file, &analysis.tracks[video_idx], key, &candidates)
        .ok_or_else(|| "content key 与密文不匹配（spade 与该密文不对应）".to_string())?;

    let mut decrypted_samples = 0usize;
    for (idx, track) in analysis.tracks.iter().enumerate() {
        let iv = if idx == video_idx {
            video_iv.clone()
        } else {
            let cands = mp4::track_base_iv_candidates(track);
            if cands.is_empty() {
                video_iv.clone()
            } else {
                cands[0].clone()
            }
        };
        decrypted_samples += mp4::decrypt_track(&mut file, track, key, Some(&iv))?;
    }
    drop(file);

    if mp4::strip_encryption(raw_path, play_path) {
        let _ = std::fs::remove_file(raw_path);
        Ok(DecryptOutcome {
            path: play_path.to_path_buf(),
            key: String::new(),
            decrypted_samples,
            stripped: true,
        })
    } else {
        Ok(DecryptOutcome {
            path: raw_path.to_path_buf(),
            key: String::new(),
            decrypted_samples,
            stripped: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: [u8; 16] = [
        0xA1, 0xB2, 0xC3, 0xD4, 0xE5, 0xF6, 0x07, 0x18, 0x29, 0x3A, 0x4B, 0x5C, 0x6D, 0x7E, 0x8F,
        0x90,
    ];
    const PLAIN: [u8; 30] = [
        0, 0, 0, 2, 0x67, 0x42, 0, 0, 0, 3, 0x65, 0x88, 0x84, 0, 0, 0, 2, 0x68, 0xCE, 0, 0, 0, 2,
        0x06, 0x05, 0, 0, 0, 1, 0x41,
    ];

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("hongguo-dec-{}-{}", name, uuid::Uuid::new_v4()));
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn decrypts_and_strips_faststart_fixture() {
        let dir = temp_dir("faststart");
        let raw = dir.join("raw.mp4");
        let play = dir.join("play.mp4");
        std::fs::write(
            &raw,
            include_bytes!("../../tests/fixtures/cenc_faststart.mp4"),
        )
        .unwrap();
        let out = decrypt_with_key(&raw, &play, &KEY).unwrap();
        assert!(out.stripped);
        assert_eq!(out.path, play);
        assert!(!raw.exists());
        let data = std::fs::read(&out.path).unwrap();
        let mdat_pos = data.windows(4).position(|w| w == b"mdat").expect("mdat");
        let payload = &data[mdat_pos + 4..];
        assert_eq!(payload, &PLAIN);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn decrypts_tail_moov_fixture_without_strip() {
        let dir = temp_dir("tail");
        let raw = dir.join("raw.mp4");
        let play = dir.join("play.mp4");
        std::fs::write(&raw, include_bytes!("../../tests/fixtures/cenc_tail.mp4")).unwrap();
        let out = decrypt_with_key(&raw, &play, &KEY).unwrap();
        assert!(!out.stripped);
        assert_eq!(out.path, raw);
        assert!(!play.exists());
        let data = std::fs::read(&raw).unwrap();
        assert!(data.windows(PLAIN.len()).any(|w| w == PLAIN));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
