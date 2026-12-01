//! Token substitution and `if`/`elif`/`else` conditional sections for `.docx` templates.
//!
//! ```no_run
//! use docx_substitute::{Value, Variables, WordTemplate};
//!
//! let mut doc = WordTemplate::new("Template.docx")?.open()?;
//! let variables: Variables = [("order.id".to_owned(), Value::from("1042"))].into();
//! doc.add_document_variables(&variables);
//! doc.save("output/report.docx")?;
//! # Ok::<(), docx_substitute::Error>(())
//! ```

mod dom;
mod error;
mod expr;
#[cfg(feature = "python")]
mod python;
mod substitute;
#[cfg(feature = "wasm")]
mod wasm;
mod word_document;
mod word_template;

pub use error::{Error, Result};
pub use substitute::{Value, Variables, substitute};
pub use word_document::WordDocument;
pub use word_template::WordTemplate;
