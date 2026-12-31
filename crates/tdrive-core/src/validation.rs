use crate::error::{CoreError, CoreResult};

/// Windows reserved device base names (case-insensitive, with or without extensions).
const RESERVED_WINDOWS_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Explorer / OS metadata probes that should short-circuit without network downloads.
const IGNORED_EXPLORER_PROBES: &[&str] = &[
    "desktop.ini",
    "thumbs.db",
    "autorun.inf",
    "folder.jpg",
    "folder.gif",
    "albumartsmall.jpg",
    "iconcache.db",
];

/// Maximum component length in UTF-16 code units (NTFS / WinFsp standard).
pub const MAX_COMPONENT_UTF16: usize = 255;

/// Validate a single file or folder name for Windows 10/11 compatibility.
pub fn validate_component_name(name: &str) -> CoreResult<()> {
    if name.is_empty() {
        return Err(CoreError::InvalidName("name cannot be empty".into()));
    }
    if name == "." || name == ".." {
        return Err(CoreError::InvalidName("'.' and '..' are reserved".into()));
    }
    if name.encode_utf16().count() > MAX_COMPONENT_UTF16 {
        return Err(CoreError::InvalidName(
            "name exceeds 255 UTF-16 code units".into(),
        ));
    }
    if name.ends_with('.') || name.ends_with(' ') {
        return Err(CoreError::InvalidName(
            "name cannot end with a dot or space on Windows".into(),
        ));
    }
    for ch in name.chars() {
        if matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || (ch as u32) <= 0x1F
        {
            return Err(CoreError::InvalidName(format!(
                "name contains forbidden character {:?}",
                ch
            )));
        }
    }
    let stem = name.split('.').next().unwrap_or(name).to_ascii_uppercase();
    if RESERVED_WINDOWS_NAMES.contains(&stem.as_str()) {
        return Err(CoreError::InvalidName(format!(
            "'{name}' is a reserved Windows device name"
        )));
    }
    Ok(())
}

/// Sanitize a foreign filename (e.g., from existing Saved Messages shown in `/Inbox`)
/// into a safe Windows filename without mutating the original message on Telegram.
pub fn sanitize_foreign_filename(raw: &str, fallback_id: i32) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return format!("message_{fallback_id}");
    }
    let mut cleaned: String = trimmed
        .chars()
        .map(|ch| {
            if matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
                || (ch as u32) <= 0x1F
            {
                '_'
            } else {
                ch
            }
        })
        .collect();
    while cleaned.ends_with('.') || cleaned.ends_with(' ') {
        cleaned.pop();
    }
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        return format!("message_{fallback_id}");
    }
    let stem = cleaned
        .split('.')
        .next()
        .unwrap_or(&cleaned)
        .to_ascii_uppercase();
    if RESERVED_WINDOWS_NAMES.contains(&stem.as_str()) {
        cleaned = format!("_{cleaned}");
    }
    // Truncate on char boundary to respect 255 UTF-16 code units.
    let mut utf16_len = 0usize;
    let mut end_idx = 0usize;
    for (idx, ch) in cleaned.char_indices() {
        let ch_len = ch.len_utf16();
        if utf16_len + ch_len > MAX_COMPONENT_UTF16 {
            break;
        }
        utf16_len += ch_len;
        end_idx = idx + ch.len_utf8();
    }
    cleaned.truncate(end_idx);
    if cleaned.is_empty() {
        format!("message_{fallback_id}")
    } else {
        cleaned
    }
}

/// Normalize a virtual path using `/` separators and a leading `/`.
/// Rejects traversal (`..`), empty segments, and Alternate Data Streams (`:`).
pub fn normalize_virtual_path(raw: &str) -> CoreResult<String> {
    let replaced = raw.replace('\\', "/");
    if replaced.contains('\0') {
        return Err(CoreError::InvalidName("path contains NUL byte".into()));
    }
    let mut parts = Vec::new();
    for seg in replaced.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            return Err(CoreError::InvalidName(
                "parent traversal '..' is not allowed".into(),
            ));
        }
        if seg.contains(':') {
            return Err(CoreError::InvalidName(
                "alternate data streams are not allowed".into(),
            ));
        }
        validate_component_name(seg)?;
        parts.push(seg);
    }
    if parts.is_empty() {
        Ok("/".to_string())
    } else {
        Ok(format!("/{}", parts.join("/")))
    }
}

/// Split a normalized virtual path into `(parent_path, base_name)`.
/// Returns `None` for root `"/"`.
pub fn split_virtual_path(path: &str) -> Option<(String, String)> {
    let trimmed = path.trim_matches('/');
    if trimmed.is_empty() {
        return None;
    }
    match trimmed.rsplit_once('/') {
        Some((parent, name)) => Some((format!("/{parent}"), name.to_string())),
        None => Some(("/".to_string(), trimmed.to_string())),
    }
}

/// True when a path targets an NTFS Alternate Data Stream such as `file.txt:Zone.Identifier`.
pub fn is_alternate_data_stream(raw_path: &str) -> bool {
    let stripped = raw_path
        .strip_prefix("\\\\?\\")
        .or_else(|| raw_path.strip_prefix("\\??\\"))
        .unwrap_or(raw_path);
    // Allow leading drive letter `T:` only.
    let after_drive = if stripped.len() >= 2
        && stripped.as_bytes()[0].is_ascii_alphabetic()
        && stripped.as_bytes()[1] == b':'
    {
        &stripped[2..]
    } else {
        stripped
    };
    after_drive.contains(':')
}

/// True when a filename is an Explorer metadata probe that must never trigger a remote download.
pub fn is_explorer_metadata_probe(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    IGNORED_EXPLORER_PROBES.contains(&lower.as_str())
        || lower.starts_with("._")
        || lower.ends_with(".tmp")
}

/// Validate a user-supplied Telegram `api_id`.
pub fn validate_api_id(raw: &str) -> CoreResult<i32> {
    let cleaned = raw.trim();
    if cleaned.is_empty() {
        return Err(CoreError::Validation("API ID is required".into()));
    }
    if !cleaned.chars().all(|c| c.is_ascii_digit()) {
        return Err(CoreError::Validation(
            "API ID must contain digits only".into(),
        ));
    }
    let parsed: i32 = cleaned
        .parse()
        .map_err(|_| CoreError::Validation("API ID is out of range".into()))?;
    if parsed <= 0 {
        return Err(CoreError::Validation(
            "API ID must be a positive integer".into(),
        ));
    }
    Ok(parsed)
}

/// Validate a user-supplied Telegram `api_hash` (32 hexadecimal characters).
pub fn validate_api_hash(raw: &str) -> CoreResult<String> {
    let cleaned = raw.trim().to_ascii_lowercase();
    if cleaned.len() != 32 {
        return Err(CoreError::Validation(
            "API hash must be exactly 32 hexadecimal characters".into(),
        ));
    }
    if !cleaned.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(CoreError::Validation(
            "API hash must contain hexadecimal characters (0-9, a-f) only".into(),
        ));
    }
    Ok(cleaned)
}

/// Validate and normalize an international phone number (e.g. `+989121234567`).
pub fn validate_phone_number(raw: &str) -> CoreResult<String> {
    let cleaned: String = raw
        .chars()
        .filter(|c| !matches!(c, ' ' | '-' | '(' | ')'))
        .collect();
    if cleaned.is_empty() {
        return Err(CoreError::Validation("Phone number is required".into()));
    }
    let normalized = if cleaned.starts_with('+') {
        cleaned
    } else {
        format!("+{cleaned}")
    };
    let digits = &normalized[1..];
    if digits.len() < 7 || digits.len() > 15 || !digits.chars().all(|c| c.is_ascii_digit()) {
        return Err(CoreError::Validation(
            "Enter a valid international phone number (7-15 digits, e.g. +989121234567)".into(),
        ));
    }
    Ok(normalized)
}

/// Validate a Windows drive letter (`D:`..=`Z:`, disallowing `A:`..=`C:`).
pub fn validate_drive_letter(raw: &str) -> CoreResult<String> {
    let trimmed = raw.trim().to_ascii_uppercase();
    let ch = trimmed
        .chars()
        .next()
        .ok_or_else(|| CoreError::Validation("Drive letter is required".into()))?;
    if !('D'..='Z').contains(&ch) {
        return Err(CoreError::Validation(
            "Choose a drive letter between D: and Z:".into(),
        ));
    }
    if trimmed.len() == 1 || (trimmed.len() == 2 && trimmed.ends_with(':')) {
        Ok(format!("{ch}:"))
    } else {
        Err(CoreError::Validation(format!(
            "Invalid drive letter format: '{raw}'"
        )))
    }
}

/// Validate a SOCKS5 proxy URL (`socks5://host:port` or `socks5://user:pass@host:port`).
pub fn validate_socks5_url(raw: &str) -> CoreResult<String> {
    let trimmed = raw.trim();
    let rest = trimmed
        .strip_prefix("socks5://")
        .or_else(|| trimmed.strip_prefix("socks5h://"))
        .ok_or_else(|| {
            CoreError::Validation("Proxy URL must start with socks5:// or socks5h://".into())
        })?;
    if rest.is_empty() || rest.contains(' ') {
        return Err(CoreError::Validation("Invalid proxy URL".into()));
    }
    let host_port = rest.rsplit_once('@').map_or(rest, |(_, hp)| hp);
    let (host, port_str) = if host_port.starts_with('[') {
        let end = host_port
            .find(']')
            .ok_or_else(|| CoreError::Validation("Invalid IPv6 host in proxy URL".into()))?;
        let h = &host_port[1..end];
        let p = host_port[end + 1..]
            .strip_prefix(':')
            .ok_or_else(|| CoreError::Validation("Proxy port is required".into()))?;
        (h, p)
    } else {
        host_port
            .rsplit_once(':')
            .ok_or_else(|| CoreError::Validation("Proxy host and port are required".into()))?
    };
    if host.is_empty() {
        return Err(CoreError::Validation("Proxy host cannot be empty".into()));
    }
    let port: u16 = port_str
        .parse()
        .map_err(|_| CoreError::Validation("Proxy port must be 1-65535".into()))?;
    if port == 0 {
        return Err(CoreError::Validation("Proxy port must be 1-65535".into()));
    }
    Ok(trimmed.to_string())
}

/// Return a masked phone display string for logs and UI previews.
pub fn mask_phone(phone: &str) -> String {
    let chars: Vec<char> = phone.chars().collect();
    if chars.len() <= 5 {
        return "***".into();
    }
    let head: String = chars[..chars.len().min(4)].iter().collect();
    let tail: String = chars[chars.len() - 2..].iter().collect();
    format!("{head}••••{tail}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_name_validation_rejects_bad_names() {
        assert!(validate_component_name("report.pdf").is_ok());
        assert!(validate_component_name("گزارش مالی.docx").is_ok());
        assert!(validate_component_name("CON").is_err());
        assert!(validate_component_name("nul.txt").is_err());
        assert!(validate_component_name("COM9").is_err());
        assert!(validate_component_name("bad.").is_err());
        assert!(validate_component_name("bad ").is_err());
        assert!(validate_component_name("a:b").is_err());
        assert!(validate_component_name("a/b").is_err());
        assert!(validate_component_name("..").is_err());
    }

    #[test]
    fn sanitize_foreign_handles_invalid_and_reserved() {
        assert_eq!(sanitize_foreign_filename("CON", 7), "_CON");
        assert_eq!(sanitize_foreign_filename("a:b*c?.txt ", 7), "a_b_c_.txt");
        assert_eq!(sanitize_foreign_filename("", 42), "message_42");
    }

    #[test]
    fn virtual_path_and_ads() {
        assert_eq!(
            normalize_virtual_path("\\Docs\\a.txt").unwrap(),
            "/Docs/a.txt"
        );
        assert!(normalize_virtual_path("/a/../b").is_err());
        assert!(normalize_virtual_path("/a.txt:Zone.Identifier").is_err());
        assert!(is_alternate_data_stream("T:\\a.txt:Zone.Identifier"));
        assert!(!is_alternate_data_stream("T:\\Docs\\a.txt"));
        assert!(is_explorer_metadata_probe("Desktop.ini"));
        assert!(is_explorer_metadata_probe("thumbs.db"));
    }

    #[test]
    fn credentials_and_proxy_validation() {
        assert_eq!(validate_api_id(" 123456 ").unwrap(), 123456);
        assert!(validate_api_id("0").is_err());
        assert!(validate_api_id("abc").is_err());

        let hash = "0123456789ABCDEF0123456789abcdef";
        assert_eq!(validate_api_hash(hash).unwrap(), hash.to_ascii_lowercase());
        assert!(validate_api_hash("short").is_err());

        assert_eq!(validate_drive_letter("t").unwrap(), "T:");
        assert_eq!(validate_drive_letter("u:").unwrap(), "U:");
        assert!(validate_drive_letter("C:").is_err());

        assert_eq!(
            validate_socks5_url("socks5://127.0.0.1:1080").unwrap(),
            "socks5://127.0.0.1:1080"
        );
        assert!(validate_socks5_url("http://127.0.0.1:8080").is_err());
        assert!(validate_socks5_url("socks5://[::1]:1080").is_ok());
    }
}
