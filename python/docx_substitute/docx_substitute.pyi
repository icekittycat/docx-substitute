from collections.abc import Mapping
from os import PathLike
from pathlib import Path
from typing import Any, final

class InvalidDocumentError(ValueError):
    """Raised when a file is not a valid .docx document."""

def substitute(xml_bytes: bytes, variables: Mapping[str, Any]) -> bytes:
    """Replace ``{{key}}`` tokens and resolve conditional sections in a Word XML part.

    Input that is not UTF-8 or not well-formed XML is returned unchanged.
    """

@final
class WordDocument:
    """An in-memory .docx file ready to be populated with variables.

    Do not instantiate directly; use :meth:`from_file`.
    """

    @staticmethod
    def from_file(path: str | PathLike[str]) -> WordDocument:
        """Load a .docx file, raising :class:`InvalidDocumentError` if it is not a valid zip archive."""

    def copy(self) -> WordDocument:
        """Return an independent copy of this document."""

    def add_document_variables(self, variables: Mapping[str, Any]) -> None:
        """Replace ``{{key}}`` tokens in the document body, headers and footers."""

    def save(self, output_path: str | PathLike[str]) -> None:
        """Write the document to ``output_path``, creating parent directories as needed."""

@final
class WordTemplate:
    """A Word template (.docx) that produces fresh :class:`WordDocument` instances."""

    def __init__(self, path: str | PathLike[str]) -> None:
        """Raise :class:`FileNotFoundError` if ``path`` does not exist."""

    @property
    def path(self) -> Path: ...
    def open(self) -> WordDocument:
        """Load the template into a new :class:`WordDocument`."""
