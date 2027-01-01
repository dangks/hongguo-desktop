use crate::hongguo::client::clean_url;

pub fn normalize_cover_url(raw: &str) -> Option<String> {
    let mut cleaned = clean_url(raw);
    if let Some(rest) = cleaned.strip_prefix("http://") {
        cleaned = format!("https://{rest}");
    }
    if cleaned.is_empty()
        || cleaned.len() > 2048
        || !cleaned.starts_with("https://")
        || cleaned.contains('#')
        || cleaned.contains('\\')
        || cleaned.bytes().any(|b| b <= 0x20 || b == 0x7f)
    {
        return None;
    }
    let after_scheme = &cleaned["https://".len()..];
    let (host, path_and_query) = match after_scheme.find('/') {
        Some(idx) => (&after_scheme[..idx], &after_scheme[idx..]),
        None => return Some(cleaned),
    };
    let host_lower = host.to_ascii_lowercase();
    let is_bytedance_pic = host_lower.ends_with(".fqnovelpic.com")
        || host_lower == "fqnovelpic.com"
        || host_lower.ends_with(".byteimg.com")
        || host_lower == "byteimg.com";
    let path_only = path_and_query.split('?').next().unwrap_or(path_and_query);
    if is_bytedance_pic
        && (host_lower.contains("sign") || path_only.to_ascii_lowercase().ends_with(".heic"))
    {
        if let Some(idx) = path_only.find("/novel-pic/") {
            let after = &path_only[idx + "/novel-pic/".len()..];
            let key = after.split(['~', '/', '.']).next().unwrap_or("").trim();
            if key.len() >= 8
                && key.len() <= 128
                && key
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            {
                return Some(format!(
                    "https://p3-novel.byteimg.com/novel-pic/{key}~tplv-shrink:640:0.image"
                ));
            }
        }
    }
    Some(cleaned)
}

#[cfg(test)]
mod tests {
    use super::normalize_cover_url;

    #[test]
    fn converts_signed_heic_cover_to_public_image() {
        let raw = "https://p3-reading-sign.fqnovelpic.com/novel-pic/a316a85007de06165e04feb098bfad41~tplv-noop.heic?lk3s=45961287&x-expires=1800687117&x-signature=FN3ivFqzYoXkXMOAHgp2vbjfZio%3D";
        assert_eq!(
            normalize_cover_url(raw).as_deref(),
            Some(
                "https://p3-novel.byteimg.com/novel-pic/a316a85007de06165e04feb098bfad41~tplv-shrink:640:0.image"
            )
        );
    }

    #[test]
    fn upgrades_http_and_rejects_invalid_cover_urls() {
        assert_eq!(
            normalize_cover_url("http://p3-novel.byteimg.com/a.jpg").as_deref(),
            Some("https://p3-novel.byteimg.com/a.jpg")
        );
        assert_eq!(normalize_cover_url("javascript:alert(1)"), None);
        assert_eq!(normalize_cover_url("https://example.com/a b.jpg"), None);
    }
}
