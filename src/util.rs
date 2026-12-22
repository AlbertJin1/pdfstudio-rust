//! Small shared helpers: formatting, file names, page ranges and split plans.

use std::path::{Path, PathBuf};

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if value >= 100.0 { format!("{value:.0} {}", UNITS[unit]) } else { format!("{value:.1} {}", UNITS[unit]) }
}

/// Removes characters that Windows does not allow in file names.
pub fn clean_stem(name: &str, fallback: &str) -> String {
    let cleaned: String = name.chars().map(|c| if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() { '-' } else { c }).collect();
    let trimmed = cleaned.trim().trim_end_matches(['.', ' ']).to_string();
    let result: String = trimmed.chars().take(100).collect();
    if result.is_empty() { fallback.to_string() } else { result }
}

pub fn file_stem(path_or_name: &str) -> String {
    Path::new(path_or_name).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| path_or_name.to_string())
}

pub fn extension(name: &str) -> String {
    Path::new(name).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// Returns `dir/name`, or `dir/stem (2).ext` etc. if it already exists.
pub fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let candidate = dir.join(name);
    if !candidate.exists() {
        return candidate;
    }
    let stem = file_stem(name);
    let ext = extension(name);
    for n in 2..10_000 {
        let next = if ext.is_empty() { dir.join(format!("{stem} ({n})")) } else { dir.join(format!("{stem} ({n}).{ext}")) };
        if !next.exists() {
            return next;
        }
    }
    candidate
}

pub fn unique_dir(parent: &Path, name: &str) -> PathBuf {
    let candidate = parent.join(name);
    if !candidate.exists() {
        return candidate;
    }
    for n in 2..10_000 {
        let next = parent.join(format!("{name} ({n})"));
        if !next.exists() {
            return next;
        }
    }
    candidate
}

/// Parses "1-3, 5, 8-" style ranges into zero-based page indexes (in the order written, duplicates removed).
pub fn parse_page_range(text: &str, total: usize) -> Result<Vec<usize>, String> {
    let groups = parse_range_groups(text, total)?;
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for group in groups {
        for index in group {
            if seen.insert(index) {
                out.push(index);
            }
        }
    }
    Ok(out)
}

/// Parses comma-separated ranges, keeping each range as its own group (used by split).
pub fn parse_range_groups(text: &str, total: usize) -> Result<Vec<Vec<usize>>, String> {
    if total == 0 {
        return Err("The document has no pages.".into());
    }
    let mut groups = Vec::new();
    for raw in text.split([',', ';']) {
        let part = raw.trim();
        if part.is_empty() {
            continue;
        }
        let (start, end) = if let Some((a, b)) = part.split_once('-') {
            let a = a.trim();
            let b = b.trim();
            let start = if a.is_empty() { 1 } else { a.parse::<usize>().map_err(|_| format!("\"{part}\" is not a valid range."))? };
            let end = if b.is_empty() { total } else { b.parse::<usize>().map_err(|_| format!("\"{part}\" is not a valid range."))? };
            (start, end)
        } else {
            let n = part.parse::<usize>().map_err(|_| format!("\"{part}\" is not a page number."))?;
            (n, n)
        };
        if start == 0 || end == 0 {
            return Err("Page numbers start at 1.".into());
        }
        if start > total || end > total {
            return Err(format!("\"{part}\" is outside this document (it has {total} page{}).", if total == 1 { "" } else { "s" }));
        }
        if start > end {
            return Err(format!("\"{part}\" runs backwards. Write it as {end}-{start}."));
        }
        groups.push((start - 1..end).collect());
    }
    if groups.is_empty() {
        return Err("Enter at least one page or range, e.g. 1-3, 5.".into());
    }
    Ok(groups)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitMode {
    Each,
    Every,
    Ranges,
}

pub fn build_split_plan(mode: SplitMode, every: usize, ranges: &str, total: usize) -> Result<Vec<Vec<usize>>, String> {
    match mode {
        SplitMode::Each => Ok((0..total).map(|i| vec![i]).collect()),
        SplitMode::Every => {
            if every == 0 {
                return Err("Enter how many pages each file should have.".into());
            }
            Ok((0..total).collect::<Vec<_>>().chunks(every).map(|c| c.to_vec()).collect())
        }
        SplitMode::Ranges => parse_range_groups(ranges, total),
    }
}

pub fn split_file_name(base: &str, group: &[usize], total: usize) -> String {
    let width = total.to_string().len().max(2);
    match (group.first(), group.last()) {
        (Some(a), Some(b)) if a == b => format!("{base}-page-{:0width$}.pdf", a + 1),
        (Some(a), Some(b)) if b > a && b - a + 1 == group.len() => format!("{base}-pages-{:0width$}-{:0width$}.pdf", a + 1, b + 1),
        (Some(a), _) => format!("{base}-part-{:0width$}.pdf", a + 1),
        _ => format!("{base}.pdf"),
    }
}

pub fn parse_hex_color(hex: &str) -> [u8; 3] {
    let h = hex.trim().trim_start_matches('#');
    let parse = |s: &str| u8::from_str_radix(s, 16).unwrap_or(0);
    if h.len() >= 6 {
        [parse(&h[0..2]), parse(&h[2..4]), parse(&h[4..6])]
    } else if h.len() == 3 {
        let e = |i: usize| parse(&h[i..i + 1].repeat(2));
        [e(0), e(1), e(2)]
    } else {
        [0, 0, 0]
    }
}

pub fn to_hex(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

pub fn now_millis() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

pub fn open_path(path: &Path) {
    let _ = open::that_detached(path);
}

/// Opens the folder containing `path` (and selects the file on Windows).
pub fn reveal(path: &Path) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg("/select,").arg(path).spawn();
    }
    #[cfg(not(windows))]
    {
        if let Some(parent) = path.parent() {
            let _ = open::that_detached(parent);
        }
    }
}

/// Runs a helper program without flashing a console window on Windows.
pub fn command(program: impl AsRef<std::ffi::OsStr>) -> std::process::Command {
    #[allow(unused_mut)]
    let mut cmd = std::process::Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd
}

/// Searches PATH (and a few well-known install folders) for an executable.
pub fn find_program(names: &[&str], extra_dirs: &[PathBuf]) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = extra_dirs.to_vec();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            dirs.push(dir.to_path_buf());
            dirs.push(dir.join("resources"));
        }
    }
    if let Some(path) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&path));
    }
    for dir in dirs {
        for name in names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges() {
        assert_eq!(parse_page_range("1-3, 5", 6).unwrap(), vec![0, 1, 2, 4]);
        assert_eq!(parse_page_range("4-", 6).unwrap(), vec![3, 4, 5]);
        assert!(parse_page_range("7", 6).is_err());
        assert!(parse_page_range("3-1", 6).is_err());
        assert!(parse_page_range("", 6).is_err());
    }

    #[test]
    fn split_plans() {
        assert_eq!(build_split_plan(SplitMode::Every, 2, "", 5).unwrap(), vec![vec![0, 1], vec![2, 3], vec![4]]);
        assert_eq!(build_split_plan(SplitMode::Ranges, 0, "1-2,4", 5).unwrap(), vec![vec![0, 1], vec![3]]);
        assert_eq!(split_file_name("doc", &[0, 1], 12), "doc-pages-01-02.pdf");
    }

    #[test]
    fn names() {
        assert_eq!(clean_stem("a/b:c?", "x"), "a-b-c-");
        assert_eq!(format_bytes(1536), "1.5 KB");
        assert_eq!(parse_hex_color("#ff8000"), [255, 128, 0]);
    }
}
