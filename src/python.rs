//! Python bindings, exposed as the `docx_substitute.docx_substitute` extension module.

use std::path::PathBuf;

use pyo3::create_exception;
use pyo3::exceptions::{PyFileNotFoundError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyFloat};

use crate::{Error, Value, Variables, WordDocument, WordTemplate};

create_exception!(docx_substitute, InvalidDocumentError, PyValueError);

fn to_py_err(err: Error) -> PyErr {
    match err {
        Error::Io(e) => e.into(),
        Error::InvalidDocument(_) => InvalidDocumentError::new_err(err.to_string()),
        Error::TemplateNotFound(_) => PyFileNotFoundError::new_err(err.to_string()),
    }
}

/// Capture how Python itself stringifies, truth-tests and number-converts a value.
fn to_value(value: &Bound<'_, PyAny>) -> PyResult<Value> {
    let text = value.str()?.to_cow()?.into_owned();
    let truthy = value.is_truthy()?;
    let number = value
        .py()
        .get_type::<PyFloat>()
        .call1((value,))
        .ok()
        .and_then(|n| n.extract::<f64>().ok());
    Ok(Value::new(text, truthy, number))
}

/// Read any mapping; entries with non-string keys can never match a token and are skipped.
fn extract_variables(variables: &Bound<'_, PyAny>) -> PyResult<Variables> {
    let mut out = Variables::new();
    for item in variables.call_method0("items")?.try_iter()? {
        let (key, value): (Bound<'_, PyAny>, Bound<'_, PyAny>) = item?.extract()?;
        if let Ok(key) = key.extract::<String>() {
            out.insert(key, to_value(&value)?);
        }
    }
    Ok(out)
}

/// Replace ``{{key}}`` tokens and resolve conditional sections in the bytes of a Word XML part.
///
/// Input that is not UTF-8 or not well-formed XML is returned unchanged.
#[pyfunction]
#[pyo3(name = "substitute")]
fn py_substitute<'py>(
    py: Python<'py>,
    xml_bytes: &[u8],
    variables: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyBytes>> {
    let variables = extract_variables(variables)?;
    let out = py.detach(|| crate::substitute(xml_bytes, &variables));
    Ok(PyBytes::new(py, &out))
}

/// An in-memory .docx file ready to be populated with variables.
///
/// Do not instantiate directly; use ``WordDocument.from_file``.
#[pyclass(name = "WordDocument", module = "docx_substitute")]
struct PyWordDocument {
    inner: WordDocument,
}

#[pymethods]
impl PyWordDocument {
    /// Load a .docx file from ``path``.
    ///
    /// Raises ``InvalidDocumentError`` if the file is not a valid zip archive.
    #[staticmethod]
    fn from_file(py: Python<'_>, path: PathBuf) -> PyResult<Self> {
        py.detach(|| WordDocument::from_file(&path))
            .map(|inner| Self { inner })
            .map_err(to_py_err)
    }

    /// Return an independent copy of this document.
    fn copy(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }

    /// Replace ``{{key}}`` tokens in the document body, headers and footers.
    fn add_document_variables(&mut self, py: Python<'_>, variables: &Bound<'_, PyAny>) -> PyResult<()> {
        let variables = extract_variables(variables)?;
        py.detach(|| self.inner.add_document_variables(&variables));
        Ok(())
    }

    /// Write the document to ``output_path``, creating parent directories as needed.
    fn save(&self, py: Python<'_>, output_path: PathBuf) -> PyResult<()> {
        py.detach(|| self.inner.save(&output_path)).map_err(to_py_err)
    }
}

/// A Word template (.docx) that produces fresh ``WordDocument`` instances.
#[pyclass(name = "WordTemplate", module = "docx_substitute", frozen)]
struct PyWordTemplate {
    inner: WordTemplate,
}

#[pymethods]
impl PyWordTemplate {
    #[new]
    fn new(path: PathBuf) -> PyResult<Self> {
        WordTemplate::new(path).map(|inner| Self { inner }).map_err(to_py_err)
    }

    /// Path to the source Word document template.
    #[getter]
    fn path<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        py.import("pathlib")?.getattr("Path")?.call1((self.inner.path(),))
    }

    /// Load the template into a new ``WordDocument``.
    fn open(&self, py: Python<'_>) -> PyResult<PyWordDocument> {
        py.detach(|| self.inner.open())
            .map(|inner| PyWordDocument { inner })
            .map_err(to_py_err)
    }
}

#[pymodule(name = "docx_substitute")]
mod module {
    #[pymodule_export]
    use super::{InvalidDocumentError, PyWordDocument, PyWordTemplate, py_substitute};
}
