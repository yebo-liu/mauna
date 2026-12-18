//! The files mauna can open, by extension. The loader and the file finder
//! both ask here, so a new format shows up in the finder by itself.

use std::path::Path;

/// Extensions of readable files, lower case.
pub const EXTENSIONS: &[&str] = &["docx", "doc", "docm", "dotx", "dotm"];

/// Whether mauna opens files named like `path`. Word's lock files
/// (`~$paper.docx`) are not documents.
pub fn is_readable(path: &Path) -> bool {
    if path
        .file_name()
        .is_none_or(|n| n.to_string_lossy().starts_with("~$"))
    {
        return false;
    }
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONS.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readable_by_extension_whatever_the_case() {
        for name in ["a.docx", "A.DOCX", "x/板块 1.doc", "t.dotm"] {
            assert!(is_readable(Path::new(name)), "{name}");
        }
        for name in ["~$a.docx", "a.pdf", "docx", ".docx", "a.docx.bak", ""] {
            assert!(!is_readable(Path::new(name)), "{name}");
        }
    }
}
