//! `WordTemplate`: a reusable `.docx` template that produces populated [`WordDocument`]s.

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::word_document::WordDocument;

/// A Word template that hands out a fresh [`WordDocument`] each time it is opened.
#[derive(Debug, Clone)]
pub struct WordTemplate {
    path: PathBuf,
}

impl WordTemplate {
    /// Create a template for `path`, failing with [`Error::TemplateNotFound`] if it does not exist.
    pub fn new(path: impl Into<PathBuf>) -> Result<Self> {
        let path = path.into();
        if !path.exists() {
            return Err(Error::TemplateNotFound(path));
        }
        Ok(Self { path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Load the template into a new, independent [`WordDocument`].
    pub fn open(&self) -> Result<WordDocument> {
        WordDocument::from_file(&self.path)
    }
}
