//! Small helpers: hashing, path text, Windows-safe names.

use anyhow::{Context, Result};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

/// SHA-256 of a file's bytes, as lowercase hex.
pub fn sha256_file(path: &Path) -> Result<String> {
    let mut f = fs::File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf).with_context(|| format!("read {}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

pub fn sha256_str(s: &str) -> String {
    hex::encode(Sha256::digest(s.as_bytes()))
}

/// Turn a relative path into text with `/` separators.
pub fn rel_to_string(rel: &Path) -> String {
    rel.components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// Join a `/`-separated relative path onto a base folder. Refuses anything that could
/// escape the base folder (`..`, absolute paths, drive letters).
pub fn safe_join(base: &Path, rel: &str) -> Result<PathBuf> {
    let mut out = base.to_path_buf();
    for part in rel.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." || part.contains('\\') || part.contains(':') {
            anyhow::bail!("unsafe path segment {part:?} in {rel:?}");
        }
        out.push(part);
    }
    Ok(out)
}

pub fn lower(s: &str) -> String {
    s.to_lowercase()
}

/// Lowercase letters and digits only. Used to compare plugin names loosely.
pub fn normalize_name(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

const RESERVED: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Make one folder or file name safe for Windows. Returns the safe name and whether it changed.
pub fn sanitize_segment(name: &str) -> (String, bool) {
    let mut s: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '-',
            c if (c as u32) < 32 => '-',
            c => c,
        })
        .collect();
    // Windows drops trailing dots and spaces silently, which causes surprises.
    while s.ends_with('.') || s.ends_with(' ') {
        s.pop();
    }
    let trimmed = s.trim_start().to_string();
    s = trimmed;
    if s.is_empty() || s == "." || s == ".." {
        s = "Unnamed".to_string();
    }
    let base = s.split('.').next().unwrap_or("").to_uppercase();
    if RESERVED.contains(&base.as_str()) {
        s = format!("{s}_");
    }
    if s.chars().count() > 120 {
        s = s.chars().take(120).collect::<String>().trim_end().to_string();
    }
    let changed = s != name;
    (s, changed)
}

pub fn now_iso() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H:%M:%S%z").to_string()
}

pub fn stamp() -> String {
    chrono::Local::now().format("%Y-%m-%d_%H-%M-%S-%3f").to_string()
}

/// Delete a folder tree, clearing read-only flags first (Windows refuses to delete
/// read-only files otherwise).
pub fn remove_dir_all_force(path: &Path) -> Result<()> {
    if !path.exists() {
        return Ok(());
    }
    clear_readonly(path)?;
    fs::remove_dir_all(path).with_context(|| format!("remove {}", path.display()))
}

fn clear_readonly(path: &Path) -> Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() {
        return Ok(());
    }
    let mut perms = meta.permissions();
    if perms.readonly() {
        #[allow(clippy::permissions_set_readonly_false)]
        perms.set_readonly(false);
        let _ = fs::set_permissions(path, perms);
    }
    if meta.is_dir() {
        for e in fs::read_dir(path)? {
            clear_readonly(&e?.path())?;
        }
    }
    Ok(())
}

/// Copy one file, keeping its contents byte for byte and its read-only flag.
pub fn copy_file(src: &Path, dst: &Path) -> Result<()> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
    }
    if dst.exists() {
        anyhow::bail!("refusing to overwrite existing file {}", dst.display());
    }
    fs::copy(src, dst).with_context(|| format!("copy {} -> {}", src.display(), dst.display()))?;
    Ok(())
}

/// Write a file through a temporary name and rename, so a crash never leaves half a file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("tmp-write");
    {
        use std::io::Write;
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_windows_names() {
        assert_eq!(sanitize_segment("EQ / Filters").0, "EQ - Filters");
        assert_eq!(sanitize_segment("CON").0, "CON_");
        assert_eq!(sanitize_segment("com1.txt").0, "com1.txt_");
        assert_eq!(sanitize_segment("Reverb...").0, "Reverb");
        assert_eq!(sanitize_segment("   ").0, "Unnamed");
        assert_eq!(sanitize_segment("What?*").0, "What--");
        assert!(!sanitize_segment("01 - EQ").1);
    }

    #[test]
    fn safe_join_blocks_traversal() {
        let b = Path::new("/base");
        assert!(safe_join(b, "Effects/../../x").is_err());
        assert!(safe_join(b, "C:evil").is_err());
        assert_eq!(safe_join(b, "Effects/EQ").unwrap(), Path::new("/base/Effects/EQ"));
    }

    #[test]
    fn normalizes_names() {
        assert_eq!(normalize_name("Pro-Q 4"), "proq4");
        assert_eq!(normalize_name("Ünïcode Verb"), "ünïcodeverb");
    }
}
