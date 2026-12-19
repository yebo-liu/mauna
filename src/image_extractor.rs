use anyhow::Result;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use zip::ZipArchive;

// Type aliases to simplify complex return types
type ImageList<'a> = Vec<(&'a String, &'a PathBuf)>;
type ExtractedImages = Vec<(String, PathBuf)>;

/// Manages extraction of images from DOCX files
#[derive(Debug)]
pub struct ImageExtractor {
    temp_dir: PathBuf,
    extracted_images: HashMap<String, PathBuf>, // relationship_id -> temp_file_path
}

#[derive(Debug, Clone)]
pub enum ImageFormat {
    Png,
    Jpeg,
    Gif,
    Bmp,
    Tiff,
}

impl ImageFormat {
    pub fn from_filename(filename: &str) -> Option<Self> {
        let extension = Path::new(filename).extension()?.to_str()?.to_lowercase();

        match extension.as_str() {
            "png" => Some(Self::Png),
            "jpg" | "jpeg" => Some(Self::Jpeg),
            "gif" => Some(Self::Gif),
            "bmp" => Some(Self::Bmp),
            "tiff" | "tif" => Some(Self::Tiff),
            _ => None,
        }
    }

    pub fn to_extension(&self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Gif => "gif",
            Self::Bmp => "bmp",
            Self::Tiff => "tiff",
        }
    }
}

impl ImageExtractor {
    /// Create a new image extractor with a temporary directory of its own:
    /// two Word files both name a picture `rId5.png`.
    pub fn new() -> Result<Self> {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let temp_dir = run_dir().join(n.to_string());
        fs::create_dir_all(&temp_dir)?;

        Ok(Self {
            temp_dir,
            extracted_images: HashMap::new(),
        })
    }

    /// Extract all images from a DOCX file
    pub fn extract_images_from_docx(&mut self, docx_path: &Path) -> Result<()> {
        let file = File::open(docx_path)?;
        let mut archive = ZipArchive::new(file)?;

        // Look for images in the word/media/ folder
        for i in 0..archive.len() {
            let mut file = archive.by_index(i)?;
            // A name that cannot be read is no picture's.
            let Ok(outpath) = file.name().map(|n| n.into_owned()) else {
                continue;
            };

            // Check if this is an image file in the media folder
            if outpath.starts_with("word/media/") && self.is_image_file(&outpath) {
                let filename = Path::new(&outpath)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("unknown");

                // Create a unique temp file path
                let temp_file_path = self.temp_dir.join(filename);

                // Read the image data
                let mut buffer = Vec::new();
                file.read_to_end(&mut buffer)?;

                // Write to temp file
                let mut temp_file = File::create(&temp_file_path)?;
                temp_file.write_all(&buffer)?;

                // Store the mapping (we'll enhance this with proper relationship parsing later)
                let rel_id = filename.to_string(); // Simplified for now
                self.extracted_images.insert(rel_id, temp_file_path);
            }
        }

        println!(
            "Extracted {} images to {}",
            self.extracted_images.len(),
            self.temp_dir.display()
        );
        Ok(())
    }

    /// Get image data by relationship ID
    pub fn get_image_data(&self, rel_id: &str) -> Result<Vec<u8>> {
        if let Some(path) = self.extracted_images.get(rel_id) {
            Ok(fs::read(path)?)
        } else {
            anyhow::bail!("Image not found: {}", rel_id)
        }
    }

    /// Extract every figure the main document links to, keyed by relationship
    /// id. Reads word/_rels/document.xml.rels itself because docx-rs drops any
    /// media it can't decode (PDF figures, for one).
    pub fn extract_by_relationship(&mut self, docx_path: &Path) -> Result<()> {
        let mut archive = ZipArchive::new(File::open(docx_path)?)?;
        let rels = match read_zip_part(&mut archive, "word/_rels/document.xml.rels") {
            Some(bytes) => image_relationships(&bytes),
            None => return Ok(()),
        };
        let mut parts = Vec::new();
        for (rel_id, target) in rels {
            let part = resolve_target(&target);
            if let Some(data) = read_zip_part(&mut archive, &part) {
                parts.push((rel_id, part, data));
            }
        }
        self.extract_from_parts(
            parts
                .iter()
                .map(|(id, part, data)| (id.as_str(), part.as_str(), data.as_slice())),
        )
    }

    /// Write figures (relationship id, part path, bytes) (relationship id, part path, bytes)
    /// to this run's temp folder, keyed by relationship id so each drawing's
    /// `r:embed` finds its own figure. PDF figures (common in documents made
    /// from LaTeX) are rasterised to PNG; formats nothing here can draw are skipped.
    pub fn extract_from_parts<'a, I>(&mut self, parts: I) -> Result<()>
    where
        I: IntoIterator<Item = (&'a str, &'a str, &'a [u8])>,
    {
        let mut pdfs = Vec::new();
        for (rel_id, part_path, data) in parts {
            let ext = Path::new(part_path)
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_lowercase();
            let stem = sanitize(rel_id);
            match ext.as_str() {
                "png" | "jpg" | "jpeg" | "gif" | "bmp" | "tif" | "tiff" | "webp" => {
                    let out = self.temp_dir.join(format!("{stem}.{ext}"));
                    fs::write(&out, data)?;
                    self.extracted_images.insert(rel_id.to_string(), out);
                }
                "pdf" => {
                    let pdf = self.temp_dir.join(format!("{stem}.pdf"));
                    fs::write(&pdf, data)?;
                    let png = self.temp_dir.join(format!("{stem}.png"));
                    pdfs.push((rel_id.to_string(), pdf, png));
                }
                _ => {}
            }
        }

        // Rasterise PDF figures in parallel: one external process each
        let done: Vec<bool> = std::thread::scope(|s| {
            let jobs: Vec<_> = pdfs
                .iter()
                .map(|(_, pdf, png)| s.spawn(move || rasterize_pdf(pdf, png)))
                .collect();
            jobs.into_iter()
                .map(|j| j.join().unwrap_or(false))
                .collect()
        });
        for ((rel_id, pdf, png), ok) in pdfs.into_iter().zip(done) {
            let _ = fs::remove_file(&pdf);
            if ok {
                self.extracted_images.insert(rel_id, png);
            }
        }
        Ok(())
    }

    /// Get the path to an extracted image
    pub fn get_image_path(&self, rel_id: &str) -> Option<&PathBuf> {
        self.extracted_images.get(rel_id)
    }

    /// List all extracted images
    pub fn list_images(&self) -> ImageList<'_> {
        self.extracted_images.iter().collect()
    }

    /// Get all extracted images as a vector of (rel_id, path) pairs
    pub fn get_extracted_images(&self) -> ExtractedImages {
        self.extracted_images
            .iter()
            .map(|(rel_id, path)| (rel_id.clone(), path.clone()))
            .collect()
    }

    /// Get all extracted images sorted by filename for consistent ordering
    pub fn get_extracted_images_sorted(&self) -> ExtractedImages {
        let mut images: ExtractedImages = self
            .extracted_images
            .iter()
            .map(|(rel_id, path)| (rel_id.clone(), path.clone()))
            .collect();

        // Sort by filename to ensure consistent ordering
        images.sort_by(|a, b| a.0.cmp(&b.0));
        images
    }

    /// Clean up temporary files
    pub fn cleanup(&self) -> Result<()> {
        if self.temp_dir.exists() {
            fs::remove_dir_all(&self.temp_dir)?;
        }
        Ok(())
    }

    /// Check if a file is an image based on its extension
    fn is_image_file(&self, filename: &str) -> bool {
        ImageFormat::from_filename(filename).is_some()
    }
}

/// This process's folder for extracted figures, so two wodu windows never
/// overwrite each other's files. Each extractor has its own folder inside.
pub fn run_dir() -> PathBuf {
    std::env::temp_dir()
        .join("wodu_images")
        .join(std::process::id().to_string())
}

/// Remove this process's figure folder (call when the viewer exits).
pub fn remove_run_dir() {
    let _ = fs::remove_dir_all(run_dir());
}

fn read_zip_part(archive: &mut ZipArchive<File>, name: &str) -> Option<Vec<u8>> {
    let mut file = archive.by_name(name).ok()?;
    let mut buf = Vec::new();
    file.read_to_end(&mut buf).ok()?;
    Some(buf)
}

/// (Id, Target) of each internal image relationship in a .rels part
fn image_relationships(xml: &[u8]) -> Vec<(String, String)> {
    use quick_xml::events::Event;
    let mut reader = quick_xml::Reader::from_reader(xml);
    let mut out = Vec::new();
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Empty(e)) | Ok(Event::Start(e))
                if e.local_name().as_ref() == b"Relationship" =>
            {
                let (mut id, mut kind, mut target, mut external) = (None, None, None, false);
                for attr in e.attributes().flatten() {
                    let value = attr
                        .decode_and_unescape_value(reader.decoder())
                        .map(|v| v.into_owned())
                        .unwrap_or_default();
                    match attr.key.as_ref() {
                        b"Id" => id = Some(value),
                        b"Type" => kind = Some(value),
                        b"Target" => target = Some(value),
                        b"TargetMode" => external = value == "External",
                        _ => {}
                    }
                }
                if let (Some(id), Some(kind), Some(target)) = (id, kind, target) {
                    if kind.ends_with("/image") && !external {
                        out.push((id, target));
                    }
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    out
}

/// Zip path of a relationship target from word/document.xml ("media/x.png"
/// → "word/media/x.png"; "/word/media/x.png" and "../media/x.png" handled).
fn resolve_target(target: &str) -> String {
    if let Some(abs) = target.strip_prefix('/') {
        return abs.to_string();
    }
    let mut parts: Vec<&str> = vec!["word"];
    for seg in target.split('/') {
        match seg {
            ".." => {
                parts.pop();
            }
            "." | "" => {}
            s => parts.push(s),
        }
    }
    parts.join("/")
}

fn sanitize(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Render page 1 of a PDF figure to PNG: poppler's pdftoppm if installed,
/// otherwise macOS's built-in sips. Returns false if neither worked.
fn rasterize_pdf(pdf: &Path, png: &Path) -> bool {
    use std::process::{Command, Stdio};
    let prefix = png.with_extension("");
    let pdftoppm = Command::new("pdftoppm")
        .args(["-png", "-r", "200", "-singlefile", "-f", "1", "-l", "1"])
        .arg(pdf)
        .arg(&prefix)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    if matches!(pdftoppm, Ok(s) if s.success()) && png.exists() {
        return true;
    }
    let sips = Command::new("sips")
        .args(["-s", "format", "png"])
        .arg(pdf)
        .arg("--out")
        .arg(png)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    matches!(sips, Ok(s) if s.success()) && png.exists()
}

impl Drop for ImageExtractor {
    fn drop(&mut self) {
        // Don't automatically clean up temp files - let them persist
        // for the lifetime of the application. The OS will clean them up
        // when the temp directory is cleared, or users can manually clean up.
        // let _ = self.cleanup();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn documents_do_not_share_pictures() {
        let mut a = ImageExtractor::new().unwrap();
        let mut b = ImageExtractor::new().unwrap();
        for (x, bytes) in [(&mut a, b"one"), (&mut b, b"two")] {
            x.extract_from_parts([("rId5", "word/media/image1.png", &bytes[..])])
                .unwrap();
        }
        assert_eq!(a.get_image_data("rId5").unwrap(), b"one");
        assert_eq!(b.get_image_data("rId5").unwrap(), b"two");
        a.cleanup().unwrap();
        b.cleanup().unwrap();
    }

    #[test]
    fn test_image_relationships_and_targets() {
        let rels = br#"<Relationships xmlns="x">
            <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
            <Relationship Id="rId9" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/rId9.pdf"/>
            <Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="https://e.com/a.png" TargetMode="External"/>
        </Relationships>"#;
        assert_eq!(
            image_relationships(rels),
            vec![("rId9".to_string(), "media/rId9.pdf".to_string())]
        );
        assert_eq!(resolve_target("media/a.png"), "word/media/a.png");
        assert_eq!(resolve_target("/word/media/a.png"), "word/media/a.png");
        assert_eq!(resolve_target("../media/a.png"), "media/a.png");
    }

    #[test]
    fn test_image_format_detection() {
        assert!(matches!(
            ImageFormat::from_filename("image.png"),
            Some(ImageFormat::Png)
        ));
        assert!(matches!(
            ImageFormat::from_filename("photo.jpg"),
            Some(ImageFormat::Jpeg)
        ));
        assert!(matches!(
            ImageFormat::from_filename("photo.jpeg"),
            Some(ImageFormat::Jpeg)
        ));
        assert!(matches!(
            ImageFormat::from_filename("animation.gif"),
            Some(ImageFormat::Gif)
        ));
        assert!(matches!(
            ImageFormat::from_filename("bitmap.bmp"),
            Some(ImageFormat::Bmp)
        ));
        assert!(matches!(
            ImageFormat::from_filename("scan.tiff"),
            Some(ImageFormat::Tiff)
        ));
        assert!(ImageFormat::from_filename("document.txt").is_none());
    }

    #[test]
    fn test_image_extractor_creation() {
        let extractor = ImageExtractor::new().unwrap();
        assert!(extractor.temp_dir.exists());
        assert!(extractor.extracted_images.is_empty());
    }
}
