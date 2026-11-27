//! Error type shared by the crate.

use std::path::PathBuf;

/// Errors returned when loading or saving documents.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// A file system operation failed.
    #[error(transparent)]
    Io(#[from] std::io::Error),

    /// The file is not a readable `.docx` (zip) archive.
    #[error("Not a valid .docx file: {}", .0.display())]
    InvalidDocument(PathBuf),

    /// The template path does not exist.
    #[error("Template not found: {}", .0.display())]
    TemplateNotFound(PathBuf),
}

/// Convenience alias for results using [`Error`].
pub type Result<T> = std::result::Result<T, Error>;
