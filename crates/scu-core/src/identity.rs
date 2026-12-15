/// Normalizes platform-specific raw device paths (Windows `\\.\PhysicalDriveN`,
/// macOS `/dev/diskN`, Linux `/dev/nvmeNnM` or `/dev/sdX`) into a canonical `DriveId`.
pub fn normalize_drive_id(node_id: &str, device_path: &str, serial: &str) -> String {
    let clean_path = normalize_device_path(device_path);
    let clean_serial = serial
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect::<String>()
        .to_lowercase();

    if clean_serial.is_empty() {
        format!("{}:{}", sanitize_segment(node_id), clean_path)
    } else {
        format!("{}:{}:{}", sanitize_segment(node_id), clean_path, clean_serial)
    }
}

pub fn normalize_device_path(raw: &str) -> String {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();

    if let Some(rest) = lower.strip_prefix(r"\\.\physicaldrive") {
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() {
            return format!("win-physicaldrive{}", digits);
        }
    }

    if let Some(rest) = lower.strip_prefix("/dev/") {
        return rest
            .replace('/', "-")
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
    }

    sanitize_segment(&lower)
}

fn sanitize_segment(input: &str) -> String {
    input
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect()
}

pub fn mask_serial(serial: &str) -> String {
    let trimmed = serial.trim();
    if trimmed.is_empty() {
        return "Unavailable".to_string();
    }
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 4 {
        return "****".to_string();
    }
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("****{}", tail)
}

pub fn serial_last4(serial: &str) -> String {
    let trimmed = serial.trim();
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 4 {
        trimmed.to_ascii_uppercase()
    } else {
        chars[chars.len() - 4..]
            .iter()
            .collect::<String>()
            .to_ascii_uppercase()
    }
}
