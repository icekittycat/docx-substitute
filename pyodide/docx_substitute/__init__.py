"""Pyodide stand-in for the native ``docx_substitute`` extension, backed by the WebAssembly build.

The host page must register the wasm-bindgen module as ``docx_substitute_wasm`` before this is imported.
Only XML-part substitution runs in WebAssembly; zip handling uses the standard library.
"""

from __future__ import annotations

import zipfile
from pathlib import Path
from typing import Any

import docx_substitute_wasm as _wasm
from pyodide.ffi import to_js

__all__ = ["InvalidDocumentError", "WordDocument", "WordTemplate", "substitute"]


class InvalidDocumentError(ValueError):
    """Raised when a file is not a valid .docx document."""


def _wasm_variables(variables: Any) -> Any:
    table = _wasm.Variables.new()
    for key, value in variables.items():
        if not isinstance(key, str):
            continue
        try:
            number = float(value)
        except (TypeError, ValueError, OverflowError):
            number = None
        table.set(key, str(value), bool(value), number)
    return table


def substitute(xml_bytes: bytes, variables: Any) -> bytes:
    """Replace ``{{key}}`` tokens and resolve conditional sections in a Word XML part."""
    return bytes(_wasm.substitute(to_js(xml_bytes), _wasm_variables(variables)).to_py())


class WordDocument:
    """An in-memory .docx file ready to be populated with variables."""

    def __init__(self, parts: dict[str, bytes]) -> None:
        self._parts = parts

    @staticmethod
    def from_file(path: str | Path) -> WordDocument:
        path = Path(path)
        try:
            with zipfile.ZipFile(path) as archive:
                return WordDocument({name: archive.read(name) for name in archive.namelist()})
        except zipfile.BadZipFile as exc:
            raise InvalidDocumentError(f"Not a valid .docx file: {path}") from exc

    def copy(self) -> WordDocument:
        return WordDocument(dict(self._parts))

    def add_document_variables(self, variables: Any) -> None:
        table = _wasm_variables(variables)
        for name, data in self._parts.items():
            # Every token and marker contains a brace, so other parts need no parsing.
            if name.startswith("word/") and name.endswith(".xml") and b"{" in data:
                self._parts[name] = bytes(_wasm.substitute(to_js(data), table).to_py())

    def save(self, output_path: str | Path) -> None:
        output_path = Path(output_path)
        output_path.parent.mkdir(parents=True, exist_ok=True)
        with zipfile.ZipFile(output_path, "w", zipfile.ZIP_DEFLATED) as archive:
            for name, data in self._parts.items():
                archive.writestr(name, data)


class WordTemplate:
    """A Word template (.docx) that produces fresh :class:`WordDocument` instances."""

    def __init__(self, path: str | Path) -> None:
        self.path = Path(path)
        if not self.path.exists():
            raise FileNotFoundError(f"Template not found: {self.path}")

    def open(self) -> WordDocument:
        return WordDocument.from_file(self.path)
