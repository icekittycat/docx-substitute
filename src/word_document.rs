//! `WordDocument`: load, populate and save a `.docx` file.

use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::Path;

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::error::{Error, Result};
use crate::substitute::{Variables, substitute_if_changed};

/// An in-memory `.docx` file ready to be populated with variables.
///
/// ```no_run
/// use docx_substitute::{Value, Variables, WordDocument};
///
/// let mut doc = WordDocument::from_file("template.docx")?;
/// let variables: Variables = [("order.id".to_owned(), Value::from("1042"))].into();
/// doc.add_document_variables(&variables);
/// doc.save("output/report.docx")?;
/// # Ok::<(), docx_substitute::Error>(())
/// ```
#[derive(Debug, Clone)]
pub struct WordDocument {
    parts: Vec<(String, Vec<u8>)>,
}

impl WordDocument {
    /// Load a `.docx` file.
    ///
    /// Returns [`Error::Io`] if the file cannot be opened and [`Error::InvalidDocument`] if it is
    /// not a readable zip archive.
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let file = File::open(path)?;
        Self::read_parts(BufReader::new(file)).ok_or_else(|| Error::InvalidDocument(path.to_owned()))
    }

    fn read_parts(reader: BufReader<File>) -> Option<Self> {
        let mut archive = ZipArchive::new(reader).ok()?;
        let mut parts: Vec<(String, Vec<u8>)> = Vec::with_capacity(archive.len());
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).ok()?;
            let name = entry.name().ok()?.into_owned();
            let mut data = Vec::new();
            if !entry.is_dir() {
                entry.read_to_end(&mut data).ok()?;
            }
            // Duplicate names collapse to the last entry, as when reading into a dict.
            match parts.iter_mut().find(|(n, _)| *n == name) {
                Some(existing) => existing.1 = data,
                None => parts.push((name, data)),
            }
        }
        Some(Self { parts })
    }

    /// Names of the archive entries, in archive order.
    pub fn part_names(&self) -> impl Iterator<Item = &str> {
        self.parts.iter().map(|(name, _)| name.as_str())
    }

    /// Raw bytes of an archive entry.
    pub fn part(&self, name: &str) -> Option<&[u8]> {
        self.parts
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, data)| data.as_slice())
    }

    /// Replace `{{key}}` tokens (and resolve conditional sections) in the document body, headers,
    /// footers and every other `word/*.xml` part. May be called repeatedly.
    pub fn add_document_variables(&mut self, variables: &Variables) {
        for (name, data) in &mut self.parts {
            if name.starts_with("word/")
                && name.ends_with(".xml")
                && let Some(updated) = substitute_if_changed(data, variables)
            {
                *data = updated;
            }
        }
    }

    /// Write the document to `output_path`, creating parent directories as needed.
    pub fn save(&self, output_path: impl AsRef<Path>) -> Result<()> {
        let output_path = output_path.as_ref();
        if let Some(parent) = output_path.parent() {
            fs::create_dir_all(parent)?;
        }

        let mut writer = ZipWriter::new(BufWriter::new(File::create(output_path)?));
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (name, data) in &self.parts {
            if name.ends_with('/') {
                writer.add_directory(name.as_str(), options).map_err(zip_to_io)?;
            } else {
                writer.start_file(name.as_str(), options).map_err(zip_to_io)?;
                writer.write_all(data)?;
            }
        }
        writer.finish().map_err(zip_to_io)?.flush()?;
        Ok(())
    }
}

fn zip_to_io(err: zip::result::ZipError) -> Error {
    match err {
        zip::result::ZipError::Io(e) => Error::Io(e),
        other => Error::Io(std::io::Error::other(other)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Value, WordTemplate};

    const W: &str = crate::dom::W_NS;

    /// Write a minimal `.docx` with the given `word/document.xml` body into `dir`.
    fn make_docx(dir: &Path, body: &str) -> std::path::PathBuf {
        let path = dir.join("template.docx");
        let mut zip = ZipWriter::new(File::create(&path).unwrap());
        let options = SimpleFileOptions::default();
        zip.start_file("[Content_Types].xml", options).unwrap();
        zip.write_all(b"<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"/>")
            .unwrap();
        zip.add_directory("word/", options).unwrap();
        zip.start_file("word/document.xml", options).unwrap();
        write!(zip, r#"<w:document xmlns:w="{W}"><w:body>{body}</w:body></w:document>"#).unwrap();
        zip.start_file("word/media/blob.bin", options).unwrap();
        zip.write_all(b"\xff\xfe{{not-xml}}").unwrap();
        zip.finish().unwrap();
        path
    }

    fn vars(pairs: &[(&str, &str)]) -> Variables {
        pairs.iter().map(|&(k, v)| (k.to_owned(), Value::from(v))).collect()
    }

    fn document_xml(path: &Path) -> String {
        let doc = WordDocument::from_file(path).unwrap();
        String::from_utf8(doc.part("word/document.xml").unwrap().to_vec()).unwrap()
    }

    #[test]
    fn missing_file_is_an_io_error() {
        let dir = tempdir();
        let err = WordDocument::from_file(dir.join("missing.docx")).unwrap_err();
        assert!(matches!(err, Error::Io(e) if e.kind() == std::io::ErrorKind::NotFound));
    }

    #[test]
    fn non_zip_file_is_an_invalid_document() {
        let dir = tempdir();
        let path = dir.join("notes.docx");
        fs::write(&path, "this is not a zip archive").unwrap();
        let err = WordDocument::from_file(&path).unwrap_err();
        assert!(matches!(err, Error::InvalidDocument(_)));
        assert!(err.to_string().starts_with("Not a valid .docx file: "));
    }

    #[test]
    fn save_creates_parent_dirs_and_preserves_every_part() {
        let dir = tempdir();
        let src = make_docx(&dir, "");
        let out = dir.join("deep/nested/out.docx");
        WordDocument::from_file(&src).unwrap().save(&out).unwrap();

        let (a, b) = (
            WordDocument::from_file(&src).unwrap(),
            WordDocument::from_file(&out).unwrap(),
        );
        assert_eq!(a.part_names().collect::<Vec<_>>(), b.part_names().collect::<Vec<_>>());
        assert_eq!(a.part("word/media/blob.bin"), b.part("word/media/blob.bin"));
        assert_eq!(b.part_names().next(), Some("[Content_Types].xml"));
    }

    #[test]
    fn variables_are_applied_to_xml_parts_only() {
        let dir = tempdir();
        let src = make_docx(&dir, "<w:p><w:r><w:t>Order: {{order.id}}</w:t></w:r></w:p>");
        let out = dir.join("out.docx");
        let mut doc = WordDocument::from_file(&src).unwrap();
        doc.add_document_variables(&vars(&[("order.id", "1042")]));
        doc.save(&out).unwrap();

        assert!(document_xml(&out).contains("Order: 1042"));
        let saved = WordDocument::from_file(&out).unwrap();
        assert_eq!(saved.part("word/media/blob.bin").unwrap(), b"\xff\xfe{{not-xml}}");
    }

    #[test]
    fn add_document_variables_can_be_called_repeatedly() {
        let dir = tempdir();
        let src = make_docx(&dir, "<w:p><w:r><w:t>{{order_id}} {{customer}}</w:t></w:r></w:p>");
        let mut doc = WordDocument::from_file(&src).unwrap();
        doc.add_document_variables(&vars(&[("order_id", "1042")]));
        doc.add_document_variables(&vars(&[("customer", "Acme Ltd")]));
        let xml = String::from_utf8(doc.part("word/document.xml").unwrap().to_vec()).unwrap();
        assert!(xml.contains("1042 Acme Ltd"), "{xml}");
    }

    #[test]
    fn clones_are_independent() {
        let dir = tempdir();
        let src = make_docx(&dir, "<w:p><w:r><w:t>{{order_id}}</w:t></w:r></w:p>");
        let doc = WordDocument::from_file(&src).unwrap();
        let (mut a, mut b) = (doc.clone(), doc.clone());
        a.add_document_variables(&vars(&[("order_id", "AAA")]));
        b.add_document_variables(&vars(&[("order_id", "BBB")]));
        assert!(String::from_utf8_lossy(a.part("word/document.xml").unwrap()).contains("AAA"));
        assert!(String::from_utf8_lossy(b.part("word/document.xml").unwrap()).contains("BBB"));
        assert!(String::from_utf8_lossy(doc.part("word/document.xml").unwrap()).contains("{{order_id}}"));
    }

    #[test]
    fn template_opens_fresh_documents() {
        let dir = tempdir();
        let src = make_docx(&dir, "");
        let template = WordTemplate::new(&src).unwrap();
        let out = dir.join("out.docx");
        let mut doc = template.open().unwrap();
        doc.add_document_variables(&vars(&[("order_id", "12345")]));
        doc.save(&out).unwrap();
        assert!(out.exists());
        assert_eq!(template.path(), src.as_path());
    }

    #[test]
    fn missing_template_is_reported() {
        let dir = tempdir();
        let err = WordTemplate::new(dir.join("missing.docx")).unwrap_err();
        assert!(matches!(err, Error::TemplateNotFound(_)));
        assert!(err.to_string().starts_with("Template not found: "));
    }

    fn tempdir() -> std::path::PathBuf {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "docx-substitute-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }
}
