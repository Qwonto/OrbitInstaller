use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Package {
    pub id: &'static str,
    pub name: &'static str,
    pub version: &'static str,
    pub filename: &'static str,
    pub digest: [u8; 32],
    pub icon: &'static str,
    pub description: &'static str,
    pub bytes: &'static [u8],
}

fn hex_to_sha(s: &str) -> Result<[u8; 32], &'static str> {
    if s.len() != 64 || !s.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("invalid SHA-256");
    }
    let mut sha = [0; 32];
    for (i, p) in sha.iter_mut().enumerate() {
        *p = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).map_err(|_| "invalid digest")?;
    }
    Ok(sha)
}

pub fn parse(input: &'static str) -> Result<Vec<Package>, &'static str> {
    let mut entries = Vec::new();
    let mut ids = BTreeSet::new();
    let mut files = BTreeSet::new();
    for line in input
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let cols: Vec<_> = line.split('\t').collect();
        let [id, name, version, file, digest, icon, desc] = cols.as_slice() else {
            return Err("catalog columns");
        };
        if !(3..=40).contains(&id.len())
            || !id
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
            || !ids.insert(*id)
        {
            return Err("invalid or duplicate identifier");
        }
        if name.trim().is_empty()
            || name.chars().count() > 26
            || name.chars().any(|c| c.is_control())
            || desc.trim().is_empty()
            || desc.chars().count() > 65
            || desc.chars().any(|c| c.is_control())
        {
            return Err("catalog text");
        }
        if version.split('.').count() != 3
            || !version
                .split('.')
                .all(|c| !c.is_empty() && c.len() <= 3 && c.bytes().all(|v| v.is_ascii_digit()))
        {
            return Err("invalid version");
        }
        let suffix = format!("-{version}-Setup.exe");
        let stem = file
            .strip_suffix(&suffix)
            .ok_or("installer filename/version mismatch")?;
        if !stem.bytes().all(|c| c.is_ascii_alphanumeric())
            || stem.to_ascii_lowercase() != *id
            || !files.insert(file.to_ascii_lowercase())
        {
            return Err("installer filename");
        }
        if !matches!(*icon, "desk" | "pulse" | "vpn" | "browser" | "app")
            || (*icon == "vpn") != (*id == "orbitvpn")
        {
            return Err("bad icon or missing VPN advisory");
        }
        entries.push(Package {
            id,
            name,
            version,
            filename: file,
            digest: hex_to_sha(digest)?,
            icon,
            description: desc,
            bytes: &[],
        });
    }
    if entries.is_empty() || entries.len() > 64 {
        return Err("empty or oversized catalog");
    }
    Ok(entries)
}

pub fn matches_payload(data: &[u8], expected: &[u8; 32]) -> bool {
    is_windows_gui(data) && Sha256::digest(data).as_slice() == expected
}

pub fn is_windows_gui(data: &[u8]) -> bool {
    if data.len() < 1024 || data.len() > 350 * 1024 * 1024 || !data.starts_with(b"MZ") {
        return false;
    }
    let start = u32::from_le_bytes(data[60..64].try_into().unwrap()) as usize;
    if start < 64 || start > data.len() - 96 {
        return false;
    }
    let h = &data[start..];
    h.starts_with(b"PE\0\0\x64\x86") && h[24..26] == [11, 2] && h[92..94] == [2, 0]
}

#[cfg(test)]
mod tests {
    use super::*;
    const LINE: &str = "orbitvpn\tOrbitVPN\t0.3.8\tOrbitVPN-0.3.8-Setup.exe\t72340aaccc8548db52723f32de1e7121ef72b6f530d5ea2aa1f8d8e0336bb99a\tvpn\tНастоящий мастер.";
    #[test]
    fn catalog() {
        assert_eq!(parse(LINE).unwrap()[0].name, "OrbitVPN");
        assert!(parse("").is_err());
        assert!(parse(Box::leak(format!("{LINE}\n{LINE}").into_boxed_str())).is_err());
        for (from, to) in [
            ("OrbitVPN-", "../OrbitVPN-"),
            ("OrbitVPN-", "D:\\OrbitVPN-"),
            ("OrbitVPN-", "OrbitVPN..-"),
            ("-0.3.8-", "-0.3.7-"),
            ("Setup.exe", "Setup.cmd"),
            ("72340a", "!2340a"),
            ("\tvpn\t", "\tapp\t"),
            ("\tvpn\t", "\t???\t"),
        ] {
            assert!(parse(Box::leak(LINE.replace(from, to).into_boxed_str())).is_err());
        }
    }
    #[test]
    fn pe_malformed() {
        let mut bytes = vec![0u8; 1024];
        assert!(!is_windows_gui(&bytes));
        bytes[..2].copy_from_slice(b"MZ");
        bytes[60..64].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(!is_windows_gui(&bytes));
        bytes[60] = 64;
        bytes[61..64].fill(0);
        bytes[64..70].copy_from_slice(b"PE\0\0\x64\x86");
        bytes[88..90].copy_from_slice(&[11, 2]);
        bytes[156] = 2;
        assert!(is_windows_gui(&bytes));
        let digest: [u8; 32] = Sha256::digest(&bytes).into();
        assert!(matches_payload(&bytes, &digest));
        bytes[1023] ^= 1;
        assert!(!matches_payload(&bytes, &digest));
        bytes[156] = 3;
        assert!(!is_windows_gui(&bytes));
    }
}
