//! Lexical Windows path helpers shared by the guard, SafeFs and the scanner.

use std::path::{Path, PathBuf};

/// Splits "C:\\abc" into ("C:\\", "abc"). Returns None for relative or drive-relative paths.
pub fn split_root(s: &str) -> Option<(&str, &str)> {
    let b = s.as_bytes();
    if b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
        if b.len() == 2 {
            return Some((&s[..2], ""));
        }
        if b[2] == b'\\' {
            return Some((&s[..3], &s[3..]));
        }
    }
    None
}

/// True for "C:\\..." and UNC paths ("\\\\server\\share...").
pub fn is_fully_qualified(target: &str) -> bool {
    let s = target.replace('/', "\\");
    let b = s.as_bytes();
    (b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\') || s.starts_with("\\\\")
}

/// Lexically normalises a fully qualified path: "/" becomes "\\", "." and ".." are resolved and
/// redundant separators are dropped. The drive root keeps its trailing backslash ("C:\\").
pub fn full_path(input: &str) -> Option<String> {
    if input.trim().is_empty() {
        return None;
    }
    let s = input.trim().replace('/', "\\");
    // Strip the extended-length prefix for drive paths; keep it for UNC.
    let s = match s.strip_prefix("\\\\?\\") {
        Some(rest) if rest.len() >= 3 && rest.as_bytes()[1] == b':' && rest.as_bytes()[2] == b'\\' => rest.to_string(),
        Some(rest) if rest.starts_with("UNC\\") => format!("\\\\{}", &rest[4..]),
        _ => s,
    };

    if let Some(rest) = s.strip_prefix("\\\\") {
        let mut parts = rest.split('\\').filter(|p| !p.is_empty());
        let server = parts.next()?;
        let share = parts.next()?;
        let mut out = format!("\\\\{server}\\{share}");
        for part in parts {
            match part {
                "." | ".." => {} // cannot climb above the share
                x => {
                    out.push('\\');
                    out.push_str(x);
                }
            }
        }
        return Some(out);
    }

    let (root, rest) = split_root(&s)?;
    let mut stack: Vec<&str> = Vec::new();
    for part in rest.split('\\') {
        match part {
            "" | "." => {}
            ".." => {
                stack.pop();
            }
            x => stack.push(x),
        }
    }
    let mut out = String::from(root);
    if out.len() == 2 {
        out.push('\\');
    }
    out.push_str(&stack.join("\\"));
    Some(out)
}

/// Normalised form used for comparisons: full path without a trailing separator, except for roots.
/// Returns an empty string when the path cannot be normalised.
pub fn norm(path: &Path) -> String {
    norm_str(&path.to_string_lossy())
}

pub fn norm_str(path: &str) -> String {
    let Some(full) = full_path(path) else { return String::new() };
    if full.starts_with("\\\\") {
        return full.trim_end_matches('\\').to_string();
    }
    match split_root(&full) {
        Some((_, "")) => full, // drive root: "C:\\"
        _ => full.trim_end_matches('\\').to_string(),
    }
}

/// Case-insensitive equality after normalisation.
pub fn same_path(a: &str, b: &str) -> bool {
    norm_str(a).eq_ignore_ascii_case(&norm_str(b)) || norm_str(a).to_lowercase() == norm_str(b).to_lowercase()
}

/// Joins a relative pattern (backslash separated) onto a base folder.
pub fn join(base: &Path, rel: &str) -> PathBuf {
    let mut p = base.to_path_buf();
    for part in rel.split('\\').filter(|s| !s.is_empty()) {
        p.push(part);
    }
    p
}

/// The folder that contains `path`, or None for a drive root.
pub fn parent(path: &str) -> Option<String> {
    let n = norm_str(path);
    let (root, rest) = split_root(&n)?;
    if rest.is_empty() {
        return None;
    }
    match rest.rfind('\\') {
        Some(i) => Some(n[..root.len() + i].to_string()),
        None => Some(root.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_path_resolves_dots_and_separators() {
        assert_eq!(full_path("C:/Users//a/./b/../c").as_deref(), Some("C:\\Users\\a\\c"));
        assert_eq!(full_path("C:\\").as_deref(), Some("C:\\"));
        assert_eq!(full_path("C:\\..\\..\\x").as_deref(), Some("C:\\x"));
        assert_eq!(full_path("relative\\x"), None);
        assert_eq!(full_path("C:relative"), None);
        assert_eq!(full_path("\\\\?\\C:\\Users\\a").as_deref(), Some("C:\\Users\\a"));
    }

    #[test]
    fn is_fully_qualified_checks_shape() {
        assert!(is_fully_qualified("C:\\x"));
        assert!(is_fully_qualified("C:/x"));
        assert!(is_fully_qualified("\\\\server\\share"));
        assert!(!is_fully_qualified("C:x"));
        assert!(!is_fully_qualified("x\\y"));
    }

    #[test]
    fn norm_trims_trailing_separators_but_not_roots() {
        assert_eq!(norm_str("C:\\Users\\"), "C:\\Users");
        assert_eq!(norm_str("C:\\"), "C:\\");
        assert_eq!(norm_str("C:"), "C:\\");
        assert_eq!(norm_str("not a path"), "");
    }

    #[test]
    fn parent_walks_up_to_the_root() {
        assert_eq!(parent("C:\\Users\\a").as_deref(), Some("C:\\Users"));
        assert_eq!(parent("C:\\Users").as_deref(), Some("C:\\"));
        assert_eq!(parent("C:\\"), None);
    }
}
