//! Word 97-2003 `.doc` files, read by converting them to `.docx` first.
//!
//! The binary format is converted with LibreOffice when it is installed
//! (`soffice`; it keeps tables, pictures, comments, tracked changes and
//! notes), else with macOS's built-in `textutil` (text, headings, lists and
//! formatting only). The `.docx` lives in a temporary folder removed when the
//! [`Converted`] is dropped.

use anyhow::{bail, Context, Result};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// What a file holds, by its first bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// A zip package: `.docx` (or a `.docx` named `.doc`).
    Docx,
    /// Anything else Word saves as `.doc`: the binary format, or RTF or
    /// HTML under a `.doc` name.
    Legacy,
}

const OLE_MAGIC: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];

/// The format of `path`: a zip package is `.docx` whatever its name; an OLE
/// compound file, or any `.doc`/`.rtf` that is not a zip, needs converting.
pub fn format(path: &Path) -> Result<Format> {
    let mut head = [0u8; 8];
    let n = fs::File::open(path)
        .with_context(|| format!("cannot open {}", path.display()))?
        .read(&mut head)?;
    let head = &head[..n];
    if head.starts_with(b"PK") {
        return Ok(Format::Docx);
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if head == OLE_MAGIC || matches!(ext.as_str(), "doc" | "rtf" | "dot") {
        return Ok(Format::Legacy);
    }
    Ok(Format::Docx)
}

/// A `.docx` made from a `.doc`, removed with this value.
#[derive(Debug)]
pub struct Converted {
    pub path: PathBuf,
    dir: PathBuf,
}

impl Drop for Converted {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// The converters mauna knows, best first.
#[derive(Debug, Clone, PartialEq)]
enum Converter {
    LibreOffice(PathBuf),
    TextUtil(PathBuf),
}

fn on_path(names: &[&str]) -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    for dir in std::env::split_paths(&path) {
        for name in names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn converters() -> Vec<Converter> {
    let mut found = Vec::new();
    // MAUNA_SOFFICE (or the older DOXX_SOFFICE) points at LibreOffice when it
    // is somewhere unusual.
    let soffice = std::env::var_os("MAUNA_SOFFICE")
        .or_else(|| std::env::var_os("DOXX_SOFFICE"))
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .or_else(|| on_path(&["soffice", "libreoffice", "soffice.exe"]))
        .or_else(|| {
            [
                "/Applications/LibreOffice.app/Contents/MacOS/soffice",
                "C:\\Program Files\\LibreOffice\\program\\soffice.exe",
                "C:\\Program Files (x86)\\LibreOffice\\program\\soffice.exe",
            ]
            .iter()
            .map(PathBuf::from)
            .find(|p| p.is_file())
        });
    if let Some(p) = soffice {
        found.push(Converter::LibreOffice(p));
    }
    if let Some(p) = on_path(&["textutil"]) {
        found.push(Converter::TextUtil(p));
    }
    found
}

/// A fresh folder for one conversion.
fn work_dir() -> Result<PathBuf> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let dir = std::env::temp_dir().join(format!("mauna-doc-{}-{stamp}", std::process::id()));
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn run(mut cmd: Command, what: &str) -> Result<()> {
    let out = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .with_context(|| format!("cannot run {what}"))?;
    if !out.status.success() {
        bail!(
            "{what} could not convert the file: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(())
}

fn convert_with(converter: &Converter, input: &Path, dir: &Path) -> Result<PathBuf> {
    let stem = input
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "document".into());
    let output = dir.join(format!("{stem}.docx"));
    match converter {
        Converter::LibreOffice(soffice) => {
            // Its own profile, so a LibreOffice already open does not swallow
            // the request.
            let profile = dir.join("profile");
            let mut cmd = Command::new(soffice);
            cmd.arg(format!(
                "-env:UserInstallation=file://{}",
                profile.to_string_lossy().replace('\\', "/")
            ))
            .args([
                "--headless",
                "--norestore",
                "--convert-to",
                "docx",
                "--outdir",
            ])
            .arg(dir)
            .arg(input);
            run(cmd, "LibreOffice")?;
        }
        Converter::TextUtil(textutil) => {
            let mut cmd = Command::new(textutil);
            cmd.args(["-convert", "docx", "-output"])
                .arg(&output)
                .arg(input);
            run(cmd, "textutil")?;
        }
    }
    if !output.is_file() {
        bail!("the converter wrote no .docx");
    }
    Ok(output)
}

/// Convert a `.doc` to a temporary `.docx`.
pub fn to_docx(input: &Path) -> Result<Converted> {
    let converters = converters();
    if converters.is_empty() {
        bail!(
            "{} is a Word 97-2003 document (.doc). mauna reads it by converting it \
             to .docx, which needs LibreOffice (https://www.libreoffice.org; \
             `brew install --cask libreoffice` on macOS). Or save it as .docx in Word.",
            input.display()
        );
    }
    let dir = work_dir()?;
    let mut errors = Vec::new();
    for converter in &converters {
        match convert_with(converter, input, &dir) {
            Ok(path) => return Ok(Converted { path, dir }),
            Err(e) => errors.push(e.to_string()),
        }
    }
    let _ = fs::remove_dir_all(&dir);
    bail!("cannot read {}: {}", input.display(), errors.join("; "))
}

/// A note for the reader when `path` was converted by textutil, which keeps
/// only the text, headings, lists and formatting.
pub fn notice(path: &Path) -> Option<String> {
    if format(path).ok()? != Format::Legacy {
        return None;
    }
    match converters().first()? {
        Converter::LibreOffice(_) => None,
        Converter::TextUtil(_) => Some(
            "Read this .doc with macOS textutil: tables, pictures, comments and tracked \
             changes are missing. Install LibreOffice to keep them."
                .into(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder for test inputs, removed when dropped.
    struct Inputs(PathBuf);

    impl Inputs {
        fn new() -> Self {
            Inputs(work_dir().unwrap())
        }

        fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
            let path = self.0.join(name);
            fs::write(&path, bytes).unwrap();
            path
        }
    }

    impl Drop for Inputs {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn formats_follow_the_bytes_then_the_name() {
        let inputs = Inputs::new();
        let format_of = |name: &str, bytes: &[u8]| format(&inputs.write(name, bytes)).unwrap();
        let mut ole = OLE_MAGIC.to_vec();
        ole.extend_from_slice(&[0; 32]);
        assert_eq!(format_of("a.doc", &ole), Format::Legacy);
        assert_eq!(format_of("b.docx", &ole), Format::Legacy);
        assert_eq!(format_of("c.doc", b"PK\x03\x04rest"), Format::Docx);
        assert_eq!(format_of("d.doc", b"{\\rtf1 hello}"), Format::Legacy);
        assert_eq!(format_of("e.docx", b"PK\x03\x04"), Format::Docx);
    }

    #[test]
    fn converting_rtf_named_doc_when_a_converter_exists() {
        if converters().is_empty() {
            return;
        }
        let inputs = Inputs::new();
        let input = inputs.write(
            "note.doc",
            b"{\\rtf1\\ansi{\\fonttbl\\f0 Times;}\\f0\\pard Hello from a doc file.\\par}",
        );
        let converted = to_docx(&input).unwrap();
        assert!(converted.path.is_file());
        let dir = converted.dir.clone();
        drop(converted);
        assert!(!dir.exists(), "the temporary folder is removed");
    }
}
