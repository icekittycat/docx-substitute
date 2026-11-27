"""Shared pytest fixtures."""

from __future__ import annotations

import zipfile
from pathlib import Path

import pytest

_W = "http://schemas.openxmlformats.org/wordprocessingml/2006/main"

_MINIMAL_DOCUMENT = (
    '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
    f'<w:document xmlns:w="{_W}"><w:body>{{body}}</w:body></w:document>'
)


@pytest.fixture()
def make_minimal_docx(tmp_path):
    """Return a factory that creates a minimal valid .docx file."""

    def _make(body: str = "") -> Path:
        path = tmp_path / "template.docx"
        doc_xml = _MINIMAL_DOCUMENT.format(body=body).encode("utf-8")
        with zipfile.ZipFile(path, "w") as zf:
            zf.writestr("word/document.xml", doc_xml)
            zf.writestr(
                "[Content_Types].xml",
                (
                    '<?xml version="1.0" encoding="UTF-8"?>'
                    '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
                    '<Default Extension="xml" ContentType="application/xml"/>'
                    "</Types>"
                ),
            )
        return path

    return _make
