use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

use crate::hongguo::crypto::aes128_ctr;

const CONTAINERS: [&str; 11] = [
    "moov", "trak", "mdia", "minf", "stbl", "edts", "dinf", "udta", "mvex", "moof", "traf",
];

const VISUAL_ENTRY: [&str; 14] = [
    "encv", "hvc1", "hev1", "avc1", "av01", "mp4v", "vp08", "vp09", "dvav", "dva1", "vvc1", "vvi1",
    "bv2C", "bvc2",
];

const AUDIO_ENTRY: [&str; 8] = [
    "enca", "mp4a", "ac-3", "ec-3", "Opus", "fLaC", "samr", "sawb",
];

pub struct View<'a> {
    data: &'a [u8],
    base: u64,
}

impl<'a> View<'a> {
    pub fn new(data: &'a [u8], base: u64) -> Self {
        Self { data, base }
    }

    fn idx(&self, abs: u64) -> Option<usize> {
        let rel = abs.checked_sub(self.base)?;
        if rel >= self.data.len() as u64 {
            None
        } else {
            Some(rel as usize)
        }
    }

    pub fn at(&self, abs: u64) -> u8 {
        self.idx(abs).map(|i| self.data[i]).unwrap_or(0)
    }

    pub fn u16(&self, abs: u64) -> u16 {
        ((self.at(abs) as u16) << 8) | self.at(abs.wrapping_add(1)) as u16
    }

    pub fn u32(&self, abs: u64) -> u32 {
        ((self.at(abs) as u32) << 24)
            | ((self.at(abs.wrapping_add(1)) as u32) << 16)
            | ((self.at(abs.wrapping_add(2)) as u32) << 8)
            | self.at(abs.wrapping_add(3)) as u32
    }

    pub fn u64(&self, abs: u64) -> u64 {
        let mut out = 0u64;
        for i in 0..8u64 {
            out = (out << 8) | self.at(abs.wrapping_add(i)) as u64;
        }
        out
    }

    pub fn latin1(&self, from: u64, to: u64) -> String {
        let start = self.idx(from);
        let end = self.idx(to);
        match (start, end) {
            (Some(a), Some(b)) if a <= b && b <= self.data.len() => {
                self.data[a..b].iter().map(|&b| b as char).collect()
            }
            _ => String::new(),
        }
    }

    fn hex_at(&self, from: u64, to: u64) -> String {
        let mut out = String::new();
        let mut p = from;
        while p < to {
            out.push_str(&format!("{:02x}", self.at(p)));
            p += 1;
        }
        out
    }
}

#[derive(Debug, Clone)]
pub struct BoxNode {
    pub box_type: String,
    pub start: u64,
    pub header_size: u64,
    pub size: u64,
    pub children: Vec<BoxNode>,
}

impl BoxNode {
    pub fn end(&self) -> u64 {
        self.start + self.size
    }

    pub fn payload_start(&self) -> u64 {
        self.start + self.header_size
    }

    pub fn child(&self, kind: &str) -> Option<&BoxNode> {
        self.children.iter().find(|c| c.box_type == kind)
    }

    pub fn children_of<'a>(&'a self, kind: &str) -> Vec<&'a BoxNode> {
        self.children
            .iter()
            .filter(|c| c.box_type == kind)
            .collect()
    }
}

pub fn parse_boxes(v: &View, offset: u64, end: u64) -> Vec<BoxNode> {
    let mut boxes = Vec::new();
    let mut p = offset;
    while p + 8 <= end {
        let mut size = v.u32(p) as u64;
        let box_type = v.latin1(p + 4, p + 8);
        let mut header_size = 8u64;
        if size == 1 {
            if p + 16 > end {
                break;
            }
            size = v.u64(p + 8);
            header_size = 16;
        } else if size == 0 {
            size = end - p;
        }
        if size < header_size || size > end - p || size == 0 {
            break;
        }
        let mut node = BoxNode {
            box_type: box_type.clone(),
            start: p,
            header_size,
            size,
            children: Vec::new(),
        };
        if CONTAINERS.contains(&box_type.as_str()) {
            node.children = parse_boxes(v, node.payload_start(), node.end());
        } else if box_type == "stsd" {
            let start = node.payload_start() + 8;
            if start < node.end() {
                node.children = parse_boxes(v, start, node.end());
            }
        }
        boxes.push(node);
        p += size;
    }
    boxes
}

fn find_box<'a>(node: &'a BoxNode, kind: &str) -> Option<&'a BoxNode> {
    for child in &node.children {
        if child.box_type == kind {
            return Some(child);
        }
        if let Some(hit) = find_box(child, kind) {
            return Some(hit);
        }
    }
    None
}

fn read_timescale(v: &View, moov: &BoxNode) -> u32 {
    let Some(mvhd) = moov.child("mvhd") else {
        return 90000;
    };
    let p = mvhd.payload_start();
    if v.at(p) == 1 {
        v.u32(p + 20)
    } else {
        v.u32(p + 12)
    }
}

#[derive(Debug, Clone)]
pub struct Track {
    #[allow(dead_code)]
    pub track_id: u32,
    pub handler: String,
    #[allow(dead_code)]
    pub width: u32,
    #[allow(dead_code)]
    pub height: u32,
    pub sample_count: usize,
    pub sizes: Vec<u64>,
    pub offsets: Vec<u64>,
    pub ivs: Option<Vec<String>>,
    pub iv_size: usize,
    pub kid: Option<String>,
    pub constant_iv: Option<String>,
}

impl Default for Track {
    fn default() -> Self {
        Self {
            track_id: 0,
            handler: String::new(),
            width: 0,
            height: 0,
            sample_count: 0,
            sizes: Vec::new(),
            offsets: Vec::new(),
            ivs: None,
            iv_size: 16,
            kid: None,
            constant_iv: None,
        }
    }
}

pub struct Analysis {
    pub tracks: Vec<Track>,
    #[allow(dead_code)]
    pub timescale: u32,
}

struct Tenc {
    kid: String,
    constant_iv: Option<String>,
    iv_size: usize,
}

fn read_track_header(v: &View, trak: &BoxNode) -> (u32, u32, u32) {
    let Some(tkhd) = trak.child("tkhd") else {
        return (0, 0, 0);
    };
    let p = tkhd.payload_start();
    if v.at(p) == 1 {
        (v.u32(p + 20), v.u32(p + 88) / 65536, v.u32(p + 92) / 65536)
    } else {
        (v.u32(p + 12), v.u32(p + 76) / 65536, v.u32(p + 80) / 65536)
    }
}

fn read_handler(v: &View, trak: &BoxNode) -> String {
    let Some(mdia) = trak.child("mdia") else {
        return String::new();
    };
    let Some(hdlr) = mdia.child("hdlr") else {
        return String::new();
    };
    let p = hdlr.payload_start();
    v.latin1(p + 8, p + 12)
}

fn read_sample_table(v: &View, stbl: &BoxNode, track: &mut Track) {
    let mut sizes = Vec::new();
    if let Some(stsz) = stbl.child("stsz") {
        let p = stsz.payload_start() + 4;
        let uniform = v.u32(p) as u64;
        let count = v.u32(p + 4) as usize;
        let count = count.min(4_000_000);
        if uniform > 0 {
            sizes.resize(count, uniform);
        } else {
            for i in 0..count {
                sizes.push(v.u32(p + 8 + (i as u64) * 4) as u64);
            }
        }
    }

    let mut stsc_entries: Vec<(u32, u32, u32)> = Vec::new();
    if let Some(stsc) = stbl.child("stsc") {
        let p = stsc.payload_start() + 4;
        let n = (v.u32(p) as usize).min(1_000_000);
        for i in 0..n {
            let q = p + 4 + (i as u64) * 12;
            stsc_entries.push((v.u32(q), v.u32(q + 4), v.u32(q + 8)));
        }
    }

    let mut chunk_offsets: Vec<u64> = Vec::new();
    if let Some(stco) = stbl.child("stco") {
        let p = stco.payload_start() + 4;
        let n = (v.u32(p) as usize).min(4_000_000);
        for i in 0..n {
            chunk_offsets.push(v.u32(p + 4 + (i as u64) * 4) as u64);
        }
    } else if let Some(co64) = stbl.child("co64") {
        let p = co64.payload_start() + 4;
        let n = (v.u32(p) as usize).min(4_000_000);
        for i in 0..n {
            chunk_offsets.push(v.u64(p + 4 + (i as u64) * 8));
        }
    }

    let mut offsets: Vec<u64> = Vec::new();
    for e in 0..stsc_entries.len() {
        let cur = stsc_entries[e];
        let last_chunk = if e + 1 < stsc_entries.len() {
            stsc_entries[e + 1].0.saturating_sub(1)
        } else {
            chunk_offsets.len() as u32
        };
        for ch in cur.0..=last_chunk {
            let ci = ch.saturating_sub(1) as usize;
            if ci >= chunk_offsets.len() {
                break;
            }
            let mut off = chunk_offsets[ci];
            for _ in 0..cur.1.min(4_000_000) {
                let idx = offsets.len();
                if idx >= sizes.len() {
                    break;
                }
                offsets.push(off);
                off = off.saturating_add(sizes[idx]);
            }
            if offsets.len() >= sizes.len() {
                break;
            }
        }
        if offsets.len() >= sizes.len() {
            break;
        }
    }

    track.sizes = sizes;
    track.offsets = offsets;
    track.sample_count = track.sizes.len();
}

fn read_tenc(v: &View, trak: &BoxNode) -> Option<Tenc> {
    let sinf = find_box(trak, "sinf")?;
    if let Some(schm) = sinf.child("schm") {
        let p = schm.payload_start() + 4;
        if v.latin1(p, p + 4) != "cenc" {
            return None;
        }
    }
    let tenc = sinf.child("tenc")?;
    let p = tenc.payload_start();
    let version = v.at(p);
    let flags = ((v.at(p + 1) as u32) << 16) | ((v.at(p + 2) as u32) << 8) | v.at(p + 3) as u32;
    let (iv_size, q) = if version == 0 {
        (v.at(p + 4) as usize, p + 5)
    } else {
        (v.at(p + 9) as usize, p + 10)
    };
    let kid = v.hex_at(q, q + 16);
    let constant_iv = if flags & 0x01 != 0 {
        Some(v.hex_at(q + 16, q + 16 + iv_size as u64))
    } else {
        None
    };
    Some(Tenc {
        kid,
        constant_iv,
        iv_size,
    })
}

fn estimate_without_subsample(v: &View, start: u64, end: u64, count: u32) -> u64 {
    let mut q = start;
    let mut n = 0u32;
    while q + 18 <= end && n < count {
        let subsample_count = v.u16(q + 16) as u64;
        q = q.saturating_add(16 + 2 + subsample_count * 6);
        n += 1;
    }
    if q > end {
        end - start
    } else {
        q - start
    }
}

fn read_senc_ivs(v: &View, senc: &BoxNode, tenc_iv_size: usize) -> Vec<String> {
    let p = senc.payload_start();
    let flags = ((v.at(p + 1) as u32) << 16) | ((v.at(p + 2) as u32) << 8) | v.at(p + 3) as u32;
    let count = v.u32(p + 4);
    let has_subsample = flags & 0x02 != 0;
    let mut payload = senc.end().saturating_sub(p + 8);
    if has_subsample {
        payload = estimate_without_subsample(v, p + 8, senc.end(), count);
    }
    let mut iv_size = if count > 0 {
        (payload / count as u64) as usize
    } else {
        16
    };
    if iv_size != 8 && iv_size != 16 {
        iv_size = if tenc_iv_size == 8 { 8 } else { 16 };
    }
    if tenc_iv_size == 8 || tenc_iv_size == 16 {
        iv_size = tenc_iv_size;
    }
    let mut ivs = Vec::new();
    let mut q = p + 8;
    for _ in 0..count.min(4_000_000) {
        if q + iv_size as u64 > senc.end() {
            break;
        }
        ivs.push(v.hex_at(q, q + iv_size as u64));
        q += iv_size as u64;
        if has_subsample {
            if q + 2 > senc.end() {
                break;
            }
            let subsample_count = v.u16(q) as u64;
            q += 2 + subsample_count * 6;
        }
    }
    ivs
}

pub fn analyze_encrypted_tracks(v: &View) -> Result<Analysis, String> {
    let top = parse_boxes(v, v.base, v.base + v.data.len() as u64);
    let Some(moov) = top.iter().find(|b| b.box_type == "moov") else {
        return Err("不是有效的 MP4：缺少 moov 盒".to_string());
    };
    let mut out = Analysis {
        tracks: Vec::new(),
        timescale: read_timescale(v, moov),
    };
    for trak in moov.children_of("trak") {
        let Some(mdia) = trak.child("mdia") else {
            continue;
        };
        let Some(minf) = mdia.child("minf") else {
            continue;
        };
        let Some(stbl) = minf.child("stbl") else {
            continue;
        };
        let (track_id, width, height) = read_track_header(v, trak);
        let mut t = Track {
            handler: read_handler(v, trak),
            track_id,
            width,
            height,
            ..Track::default()
        };
        read_sample_table(v, stbl, &mut t);
        if t.sample_count == 0 {
            continue;
        }
        let senc = stbl.child("senc").or_else(|| find_box(trak, "senc"));
        let tenc = read_tenc(v, trak);
        t.ivs = senc.map(|s| read_senc_ivs(v, s, tenc.as_ref().map(|t| t.iv_size).unwrap_or(0)));
        t.iv_size = tenc.as_ref().map(|t| t.iv_size).unwrap_or(16);
        t.kid = tenc.as_ref().map(|t| t.kid.clone());
        t.constant_iv = tenc.and_then(|t| t.constant_iv);
        out.tracks.push(t);
    }
    Ok(out)
}

fn read_at(file: &mut File, off: u64, len: usize) -> Result<Vec<u8>, String> {
    file.seek(SeekFrom::Start(off))
        .map_err(|e| format!("定位读取位置失败: {}", e))?;
    let mut buf = vec![0u8; len];
    file.read_exact(&mut buf)
        .map_err(|e| format!("读取失败: {}", e))?;
    Ok(buf)
}

fn write_at(file: &mut File, off: u64, data: &[u8]) -> Result<(), String> {
    file.seek(SeekFrom::Start(off))
        .map_err(|e| format!("定位写入位置失败: {}", e))?;
    file.write_all(data).map_err(|e| format!("写入失败: {}", e))
}

pub fn find_moov(file: &mut File, file_len: u64) -> Option<(u64, u64)> {
    let mut p = 0u64;
    while p + 8 <= file_len {
        let h8 = read_at(file, p, 8).ok()?;
        let mut size = u32::from_be_bytes([h8[0], h8[1], h8[2], h8[3]]) as u64;
        let box_type = String::from_utf8_lossy(&h8[4..8]).to_string();
        let mut header_size = 8u64;
        if size == 1 {
            let h16 = read_at(file, p, 16).ok()?;
            let mut s = 0u64;
            for &b in &h16[8..16] {
                s = (s << 8) | b as u64;
            }
            size = s;
            header_size = 16;
        } else if size == 0 {
            size = file_len - p;
        }
        if size < header_size || size > file_len - p {
            return None;
        }
        if box_type == "moov" {
            return Some((p, size));
        }
        p += size;
    }
    None
}

fn iv_to_counter(iv_hex: &str) -> [u8; 16] {
    let mut s = iv_hex.trim().to_string();
    if s.len() >= 32 {
        s.truncate(32);
    } else {
        while s.len() < 32 {
            s.push('0');
        }
    }
    let mut out = [0u8; 16];
    for i in 0..16 {
        if let Ok(b) = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16) {
            out[i] = b;
        }
    }
    out
}

fn ctr_counter(base_iv_hex: &str, index: u64) -> [u8; 16] {
    let mut hi = 0u64;
    for (i, ch) in base_iv_hex.trim().chars().take(16).enumerate() {
        let Some(d) = ch.to_digit(16) else {
            break;
        };
        hi = (hi << 4) | d as u64;
        let _ = i;
    }
    let sum = hi.wrapping_add(index);
    let mut out = [0u8; 16];
    out[..8].copy_from_slice(&sum.to_be_bytes());
    out
}

fn counter_for(track: &Track, base_iv: Option<&str>, index: usize) -> [u8; 16] {
    if let Some(ivs) = &track.ivs {
        if let Some(iv) = ivs.get(index) {
            return iv_to_counter(iv);
        }
    }
    ctr_counter(base_iv.unwrap_or(""), index as u64)
}

fn push_iv_candidate(out: &mut Vec<String>, hx: &str) {
    if hx.is_empty() {
        return;
    }
    let hi = if hx.len() >= 16 { &hx[..16] } else { hx };
    if hi.len() == 16 && !out.iter().any(|v| v == hi) {
        out.push(hi.to_string());
    }
}

pub fn track_base_iv_candidates(track: &Track) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Some(c) = &track.constant_iv {
        push_iv_candidate(&mut out, c);
    }
    if let Some(ivs) = &track.ivs {
        for iv in ivs {
            push_iv_candidate(&mut out, iv);
            if out.len() >= 4 {
                break;
            }
        }
    }
    out
}

pub fn decrypt_track(
    file: &mut File,
    track: &Track,
    key: &[u8; 16],
    base_iv: Option<&str>,
) -> Result<usize, String> {
    let has_ivs = track.ivs.as_ref().map(|v| !v.is_empty()).unwrap_or(false);
    if !has_ivs && base_iv.is_none() {
        return Err("该轨既无逐样本 IV 也无 base_iv，无法解密".to_string());
    }
    let store_len = file
        .metadata()
        .map_err(|e| format!("读取文件信息失败: {}", e))?
        .len();
    let mut done = 0usize;
    for i in 0..track.sample_count {
        let Some(&off) = track.offsets.get(i) else {
            continue;
        };
        let Some(&size) = track.sizes.get(i) else {
            continue;
        };
        if size == 0 || off.checked_add(size).map(|e| e > store_len).unwrap_or(true) {
            continue;
        }
        let size = usize::try_from(size).map_err(|_| "样本过大".to_string())?;
        let counter = counter_for(track, base_iv, i);
        let sample = read_at(file, off, size)?;
        let plain = aes128_ctr(key, &counter, &sample);
        write_at(file, off, &plain)?;
        done += 1;
    }
    Ok(done)
}

pub fn avcc_self_ok(plain: &[u8]) -> bool {
    let n = plain.len();
    if n < 5 {
        return false;
    }
    if plain[0] == 0 && plain[1] == 0 && (plain[2] == 1 || (plain[2] == 0 && plain[3] == 1)) {
        return true;
    }
    let mut off = 0usize;
    let mut nals = 0usize;
    while off + 5 <= n {
        let len = u32::from_be_bytes([plain[off], plain[off + 1], plain[off + 2], plain[off + 3]])
            as usize;
        if len == 0 || off + 4 + len > n {
            return false;
        }
        if plain[off + 4] & 0x80 != 0 {
            return false;
        }
        off += 4 + len;
        nals += 1;
        if nals > 64 {
            return false;
        }
    }
    nals > 0 && (off == n || n - off <= 3)
}

fn pick_probe_indices(track: &Track) -> Vec<usize> {
    let n = track.sample_count;
    if n == 0 {
        return Vec::new();
    }
    let cand = [0usize, 1, 2, n >> 2, n >> 1, n - 1];
    let mut out = Vec::new();
    for i in cand {
        if i >= n || out.contains(&i) {
            continue;
        }
        if track.sizes.get(i).copied().unwrap_or(0) >= 8 {
            out.push(i);
        }
    }
    out.sort_unstable();
    out
}

pub fn verify_video_iv(
    file: &mut File,
    track: &Track,
    key: &[u8; 16],
    candidates: &[String],
) -> Option<String> {
    let has_ivs = track
        .ivs
        .as_ref()
        .map(|v| v.len() >= track.sample_count)
        .unwrap_or(false);
    let list: Vec<String> = if has_ivs {
        vec![track.ivs.as_ref()?.first()?.clone()]
    } else {
        candidates.to_vec()
    };
    let store_len = file.metadata().ok()?.len();
    for cand in list {
        let mut ok = 0usize;
        let mut tested = 0usize;
        for i in pick_probe_indices(track) {
            let Some(&off) = track.offsets.get(i) else {
                continue;
            };
            let Some(&size) = track.sizes.get(i) else {
                continue;
            };
            if size == 0 || off.checked_add(size).map(|e| e > store_len).unwrap_or(true) {
                continue;
            }
            let Ok(size) = usize::try_from(size) else {
                continue;
            };
            tested += 1;
            let counter = counter_for(track, Some(&cand), i);
            let Ok(cipher) = read_at(file, off, size) else {
                return None;
            };
            let plain = aes128_ctr(key, &counter, &cipher);
            if avcc_self_ok(&plain) {
                ok += 1;
            }
        }
        if tested > 0 && ok == tested {
            return Some(cand);
        }
    }
    None
}

fn entry_fixed_header(kind: &str) -> Option<usize> {
    if VISUAL_ENTRY.contains(&kind) {
        Some(78)
    } else if AUDIO_ENTRY.contains(&kind) {
        Some(28)
    } else {
        None
    }
}

fn is_plain_entry_type(kind: &str) -> bool {
    kind != "encv"
        && kind != "enca"
        && (VISUAL_ENTRY.contains(&kind) || AUDIO_ENTRY.contains(&kind))
}

fn patch_box_size(head: &mut [u8], node: &BoxNode, new_size: u64) -> Result<(), String> {
    if node.header_size != 8 {
        return Err(format!("64 位盒尺寸，放弃剥离: {}", node.box_type));
    }
    if new_size < 8 || new_size > u32::MAX as u64 {
        return Err(format!("盒尺寸越界，放弃剥离: {}", node.box_type));
    }
    let start = node.start as usize;
    if start + 4 > head.len() {
        return Err("盒头越界".to_string());
    }
    head[start..start + 4].copy_from_slice(&(new_size as u32).to_be_bytes());
    Ok(())
}

fn plain_entry_type(head: &[u8], entry: &BoxNode, sinf: &BoxNode) -> Option<String> {
    let view = View::new(head, 0);
    let inner = parse_boxes(&view, sinf.start + 8, sinf.end());
    for b in &inner {
        if b.box_type == "frma" && b.size >= 12 && b.header_size == 8 {
            let f = view.latin1(b.start + 8, b.start + 12);
            if is_plain_entry_type(&f) {
                return Some(f);
            }
        }
    }
    let fh = entry_fixed_header(&entry.box_type)?;
    let kids = parse_boxes(&view, entry.start + 8 + fh as u64, entry.end());
    for b in &kids {
        match b.box_type.as_str() {
            "hvcC" => return Some("hvc1".to_string()),
            "avcC" => return Some("avc1".to_string()),
            "av1C" => return Some("av01".to_string()),
            "esds" => return Some("mp4a".to_string()),
            _ => {}
        }
    }
    None
}

fn rewrite_entry_type(head: &mut [u8], entry: &BoxNode, sinf: &BoxNode) -> Result<(), String> {
    let Some(nt) = plain_entry_type(head, entry, sinf) else {
        return Err(format!(
            "无法确定样本条目原始类型，放弃剥离: {}",
            entry.box_type
        ));
    };
    let start = entry.start as usize;
    if start + 8 > head.len() {
        return Err("条目头越界".to_string());
    }
    head[start + 4..start + 8].copy_from_slice(nt.as_bytes());
    Ok(())
}

fn prune_encryption(
    head: &mut [u8],
    node: &BoxNode,
    removals: &mut Vec<(u64, u64)>,
) -> Result<u64, String> {
    if node.box_type == "stsd" {
        let mut removed = 0u64;
        for entry in &node.children {
            let Some(fh) = entry_fixed_header(&entry.box_type) else {
                return Err(format!("未知样本条目类型: {}", entry.box_type));
            };
            let kids = {
                let view = View::new(head, 0);
                parse_boxes(&view, entry.start + 8 + fh as u64, entry.end())
            };
            let mut er = 0u64;
            for c in &kids {
                if c.box_type == "sinf" {
                    removals.push((c.start, c.end()));
                    er += c.size;
                    rewrite_entry_type(head, entry, c)?;
                } else {
                    er += prune_encryption(head, c, removals)?;
                }
            }
            if er > 0 {
                patch_box_size(head, entry, entry.size - er)?;
                removed += er;
            }
        }
        if removed > 0 {
            patch_box_size(head, node, node.size - removed)?;
        }
        return Ok(removed);
    }
    let mut removed = 0u64;
    if node.box_type == "stbl" {
        for c in &node.children {
            if matches!(c.box_type.as_str(), "senc" | "saio" | "saiz") {
                removals.push((c.start, c.end()));
                removed += c.size;
            }
        }
    } else if node.box_type == "moov" {
        for c in &node.children {
            if c.box_type == "pssh" {
                removals.push((c.start, c.end()));
                removed += c.size;
            }
        }
    }
    for c in &node.children {
        removed += prune_encryption(head, c, removals)?;
    }
    if removed > 0 {
        patch_box_size(head, node, node.size - removed)?;
    }
    Ok(removed)
}

fn patch_chunk_offsets(
    head: &mut [u8],
    stbl: &BoxNode,
    kind: &str,
    width: u64,
    delta: u64,
    moov_end: u64,
) -> Result<(), String> {
    let Some(b) = stbl.child(kind) else {
        return Ok(());
    };
    if b.header_size != 8 {
        return Err(format!("64 位偏移盒，放弃剥离: {}", kind));
    }
    let view = View::new(head, 0);
    let mut p = b.start + 12;
    let n = view.u32(p) as u64;
    p += 4;
    if n.saturating_mul(width) > b.end().saturating_sub(p) {
        return Err(format!("偏移表长度异常，放弃剥离: {}", kind));
    }
    for _ in 0..n {
        let idx = p as usize;
        if idx + width as usize > head.len() {
            return Err("偏移表越界".to_string());
        }
        let v = if width == 4 {
            let mut a = [0u8; 4];
            a.copy_from_slice(&head[idx..idx + 4]);
            u32::from_be_bytes(a) as u64
        } else {
            let mut a = [0u8; 8];
            a.copy_from_slice(&head[idx..idx + 8]);
            u64::from_be_bytes(a)
        };
        if v < moov_end || v < delta {
            return Err("chunk 偏移落在 moov 之前，放弃剥离".to_string());
        }
        let nv = v - delta;
        if width == 4 {
            head[idx..idx + 4].copy_from_slice(&(nv as u32).to_be_bytes());
        } else {
            head[idx..idx + 8].copy_from_slice(&nv.to_be_bytes());
        }
        p += width;
    }
    Ok(())
}

fn u32_at(b: &[u8], p: usize) -> u32 {
    u32::from_be_bytes([b[p], b[p + 1], b[p + 2], b[p + 3]])
}

fn u64_at(b: &[u8], p: usize) -> u64 {
    let mut a = [0u8; 8];
    a.copy_from_slice(&b[p..p + 8]);
    u64::from_be_bytes(a)
}

fn copy_range(
    src: &mut File,
    src_off: u64,
    dst: &mut File,
    length: u64,
    buf: &mut [u8],
) -> Result<(), String> {
    src.seek(SeekFrom::Start(src_off))
        .map_err(|e| format!("定位源文件失败: {}", e))?;
    let mut left = length;
    while left > 0 {
        let want = (buf.len() as u64).min(left) as usize;
        src.read_exact(&mut buf[..want])
            .map_err(|e| format!("读取源文件失败: {}", e))?;
        dst.write_all(&buf[..want])
            .map_err(|e| format!("写入输出失败: {}", e))?;
        left -= want as u64;
    }
    Ok(())
}

pub fn strip_encryption(in_path: &Path, out_path: &Path) -> bool {
    match strip_inner(in_path, out_path) {
        Ok(ok) => ok,
        Err(_) => {
            let _ = std::fs::remove_file(out_path);
            false
        }
    }
}

fn strip_inner(in_path: &Path, out_path: &Path) -> Result<bool, String> {
    let mut src = File::open(in_path).map_err(|e| e.to_string())?;
    let file_len = src.metadata().map_err(|e| e.to_string())?.len();
    if file_len < 16 {
        return Ok(false);
    }
    let mut hdr = [0u8; 16];
    let mut moov_start: i64 = -1;
    let mut moov_end: i64 = -1;
    let mut mdat_start: i64 = -1;
    let mut mdat_header_size: u64 = 8;
    let mut ftyp_first = false;
    let mut p: u64 = 0;
    while p + 8 <= file_len {
        src.seek(SeekFrom::Start(p)).map_err(|e| e.to_string())?;
        src.read_exact(&mut hdr[..8]).map_err(|e| e.to_string())?;
        let mut size = u32_at(&hdr, 0) as u64;
        let box_type = String::from_utf8_lossy(&hdr[4..8]).to_string();
        let mut hs = 8u64;
        if size == 1 {
            src.seek(SeekFrom::Start(p + 8))
                .map_err(|e| e.to_string())?;
            src.read_exact(&mut hdr[8..16]).map_err(|e| e.to_string())?;
            size = u64_at(&hdr, 8);
            hs = 16;
        } else if size == 0 {
            size = file_len - p;
        }
        if size < hs || size > file_len - p {
            return Ok(false);
        }
        if p == 0 {
            if box_type != "ftyp" {
                return Ok(false);
            }
            ftyp_first = true;
        }
        if box_type == "moov" {
            if moov_start >= 0 {
                return Ok(false);
            }
            moov_start = p as i64;
            moov_end = (p + size) as i64;
        } else if box_type == "mdat" {
            mdat_start = p as i64;
            mdat_header_size = hs;
            break;
        }
        p += size;
    }
    if !ftyp_first || moov_start < 0 || mdat_start < 0 || mdat_start < moov_end {
        return Ok(false);
    }
    let moov_end_u = moov_end as u64;
    let mdat_start_u = mdat_start as u64;
    let mut q = moov_end_u;
    while q < mdat_start_u {
        src.seek(SeekFrom::Start(q)).map_err(|e| e.to_string())?;
        src.read_exact(&mut hdr[..8]).map_err(|e| e.to_string())?;
        let mut size = u32_at(&hdr, 0) as u64;
        let box_type = String::from_utf8_lossy(&hdr[4..8]).to_string();
        let mut hs = 8u64;
        if size == 1 {
            src.seek(SeekFrom::Start(q + 8))
                .map_err(|e| e.to_string())?;
            src.read_exact(&mut hdr[8..16]).map_err(|e| e.to_string())?;
            size = u64_at(&hdr, 8);
            hs = 16;
        } else if size == 0 {
            return Ok(false);
        }
        if size < hs || size > mdat_start_u.saturating_sub(q) {
            return Ok(false);
        }
        if box_type != "free" && box_type != "skip" {
            return Ok(false);
        }
        q += size;
    }

    let head_len = mdat_start_u + mdat_header_size;
    if head_len > 64 * 1024 * 1024 {
        return Ok(false);
    }
    let mut head = vec![0u8; head_len as usize];
    src.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    src.read_exact(&mut head).map_err(|e| e.to_string())?;

    let parse_end = mdat_start_u;
    let top = {
        let view = View::new(&head, 0);
        parse_boxes(&view, 0, parse_end)
    };
    let Some(moov) = top.iter().find(|b| b.box_type == "moov").cloned() else {
        return Ok(false);
    };
    match top.last() {
        Some(last) if last.end() == parse_end => {}
        _ => return Ok(false),
    }

    let mut removals: Vec<(u64, u64)> = Vec::new();
    let delta = prune_encryption(&mut head, &moov, &mut removals)?;
    if delta == 0 {
        return Ok(false);
    }

    for trak in moov.children_of("trak") {
        let Some(mdia) = trak.child("mdia") else {
            continue;
        };
        let Some(minf) = mdia.child("minf") else {
            continue;
        };
        let Some(stbl) = minf.child("stbl") else {
            continue;
        };
        patch_chunk_offsets(&mut head, stbl, "stco", 4, delta, moov_end_u)?;
        patch_chunk_offsets(&mut head, stbl, "co64", 8, delta, moov_end_u)?;
    }

    removals.sort_by_key(|r| r.0);
    for i in 1..removals.len() {
        if removals[i].0 < removals[i - 1].1 {
            return Ok(false);
        }
    }

    let mdat_payload = mdat_start_u + mdat_header_size;
    let mut out = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(out_path)
        .map_err(|e| e.to_string())?;
    let mut copied: u64 = 0;
    for r in &removals {
        if r.0 > copied {
            out.write_all(&head[copied as usize..r.0 as usize])
                .map_err(|e| e.to_string())?;
        }
        copied = r.1;
    }
    if (copied as usize) < head.len() {
        out.write_all(&head[copied as usize..])
            .map_err(|e| e.to_string())?;
    }
    let mut buf = vec![0u8; 65536];
    copy_range(
        &mut src,
        mdat_payload,
        &mut out,
        file_len - mdat_payload,
        &mut buf,
    )?;
    out.flush().map_err(|e| e.to_string())?;
    drop(out);

    let out_len = std::fs::metadata(out_path)
        .map_err(|e| e.to_string())?
        .len();
    let Some(out_mdat_start) = mdat_start_u.checked_sub(delta) else {
        return Ok(false);
    };
    if out_len != file_len - delta {
        return Ok(false);
    }
    let verify_len = (out_mdat_start + 8) as usize;
    let mut vhead = vec![0u8; verify_len];
    let mut vf = File::open(out_path).map_err(|e| e.to_string())?;
    vf.read_exact(&mut vhead).map_err(|e| e.to_string())?;
    let chk = {
        let view = View::new(&vhead, 0);
        parse_boxes(&view, 0, out_mdat_start)
    };
    let Some(first) = chk.first() else {
        return Ok(false);
    };
    if first.box_type != "ftyp" {
        return Ok(false);
    }
    let Some(last) = chk.last() else {
        return Ok(false);
    };
    if last.end() != out_mdat_start {
        return Ok(false);
    }
    if u32_at(&vhead, out_mdat_start as usize) as u64 != out_len - out_mdat_start {
        return Ok(false);
    }
    let Some(moov2) = chk.iter().find(|b| b.box_type == "moov") else {
        return Ok(false);
    };
    for trak in moov2.children_of("trak") {
        let Some(mdia) = trak.child("mdia") else {
            continue;
        };
        let Some(minf) = mdia.child("minf") else {
            continue;
        };
        let Some(stbl) = minf.child("stbl") else {
            continue;
        };
        for t in ["senc", "saio", "saiz"] {
            if stbl.child(t).is_some() {
                return Ok(false);
            }
        }
        if let Some(stsd) = stbl.child("stsd") {
            for e in &stsd.children {
                if !is_plain_entry_type(&e.box_type) {
                    return Ok(false);
                }
                let Some(fh) = entry_fixed_header(&e.box_type) else {
                    return Ok(false);
                };
                let kids = {
                    let view = View::new(&vhead, 0);
                    parse_boxes(&view, e.start + 8 + fh as u64, e.end())
                };
                if kids.iter().any(|c| c.box_type == "sinf") {
                    return Ok(false);
                }
            }
        }
    }

    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("hongguo-mp4-{}-{}", name, uuid::Uuid::new_v4()));
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn avcc_self_check_accepts_fixture_nals() {
        let s0 = [0u8, 0, 0, 2, 0x67, 0x42, 0, 0, 0, 3, 0x65, 0x88, 0x84];
        let s1 = [
            0u8, 0, 0, 2, 0x68, 0xCE, 0, 0, 0, 2, 0x06, 0x05, 0, 0, 0, 1, 0x41,
        ];
        assert!(avcc_self_ok(&s0));
        assert!(avcc_self_ok(&s1));
        assert!(!avcc_self_ok(&[1, 2, 3]));
        assert!(!avcc_self_ok(&[0, 0, 0, 0, 0x67]));
    }

    #[test]
    fn strip_fixture_removes_cenc_boxes() {
        let dir = temp_dir("strip");
        let fixture = include_bytes!("../../tests/fixtures/cenc_faststart.mp4");
        let input = dir.join("in.mp4");
        let output = dir.join("out.mp4");
        std::fs::write(&input, fixture).unwrap();
        assert!(strip_encryption(&input, &output));
        let data = std::fs::read(&output).unwrap();
        let view = View::new(&data, 0);
        let top = parse_boxes(&view, 0, data.len() as u64);
        let moov = top.iter().find(|b| b.box_type == "moov").unwrap();
        let trak = moov.child("trak").unwrap();
        let mdia = trak.child("mdia").unwrap();
        let stbl = mdia.child("minf").unwrap().child("stbl").unwrap();
        assert!(stbl.child("senc").is_none());
        let stsd = stbl.child("stsd").unwrap();
        assert_eq!(stsd.children[0].box_type, "hvc1");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
