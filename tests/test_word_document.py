"""Tests for docx_substitute.word_document.WordDocument"""

from __future__ import annotations

import zipfile

import pytest

from docx_substitute import InvalidDocumentError, WordDocument, WordTemplate


class TestWordDocument:
    def test_load_missing_template_raises(self, tmp_path):
        with pytest.raises(FileNotFoundError):
            WordDocument.from_file(tmp_path / "missing.docx")

    def test_load_non_zip_file_raises_invalid_document(self, tmp_path):
        not_a_docx = tmp_path / "notes.docx"
        not_a_docx.write_text("this is not a zip archive")
        with pytest.raises(InvalidDocumentError, match=r"Not a valid \.docx file"):
            WordDocument.from_file(not_a_docx)

    def test_accepts_string_path(self, make_minimal_docx):
        WordDocument.from_file(str(make_minimal_docx()))  # should not raise

    def test_save_creates_valid_zip(self, tmp_path, make_minimal_docx):
        out = tmp_path / "out.docx"
        WordDocument.from_file(make_minimal_docx()).save(out)
        assert zipfile.is_zipfile(out)

    def test_save_creates_parent_dirs(self, tmp_path, make_minimal_docx):
        out = tmp_path / "deep" / "nested" / "out.docx"
        WordDocument.from_file(make_minimal_docx()).save(out)
        assert out.exists()

    def test_save_preserves_original_parts(self, tmp_path, make_minimal_docx):
        docx = make_minimal_docx()
        out = tmp_path / "out.docx"
        WordDocument.from_file(docx).save(out)
        with zipfile.ZipFile(docx) as orig, zipfile.ZipFile(out) as result:
            assert set(orig.namelist()).issubset(set(result.namelist()))

    def test_add_document_variables_replaces_placeholders(self, tmp_path, make_minimal_docx):
        body = "<w:p><w:r><w:t>Order: {{order.id}}</w:t></w:r></w:p>"
        out = tmp_path / "out.docx"
        doc = WordDocument.from_file(make_minimal_docx(body))
        doc.add_document_variables({"order.id": "1042"})
        doc.save(out)
        with zipfile.ZipFile(out) as zf:
            doc_xml = zf.read("word/document.xml").decode()
        assert "1042" in doc_xml
        assert "{{order.id}}" not in doc_xml

    def test_add_document_variables_can_be_called_multiple_times(self, tmp_path, make_minimal_docx):
        body = "<w:p><w:r><w:t>{{order_id}} {{customer}}</w:t></w:r></w:p>"
        out = tmp_path / "out.docx"
        doc = WordDocument.from_file(make_minimal_docx(body))
        doc.add_document_variables({"order_id": "1042"})
        doc.add_document_variables({"customer": "Acme Ltd"})
        doc.save(out)
        with zipfile.ZipFile(out) as zf:
            doc_xml = zf.read("word/document.xml").decode()
        assert "1042" in doc_xml
        assert "Acme Ltd" in doc_xml

    def test_copy_is_independent(self, tmp_path, make_minimal_docx):
        body = "<w:p><w:r><w:t>{{order_id}}</w:t></w:r></w:p>"
        docx = make_minimal_docx(body)
        out_a = tmp_path / "a.docx"
        out_b = tmp_path / "b.docx"
        doc = WordDocument.from_file(docx)
        a = doc.copy()
        b = doc.copy()
        a.add_document_variables({"order_id": "AAA"})
        b.add_document_variables({"order_id": "BBB"})
        a.save(out_a)
        b.save(out_b)
        with zipfile.ZipFile(out_a) as zf:
            assert "AAA" in zf.read("word/document.xml").decode()
        with zipfile.ZipFile(out_b) as zf:
            assert "BBB" in zf.read("word/document.xml").decode()


class TestWordTemplate:
    def test_open_creates_word_document(self, tmp_path, make_minimal_docx):
        out = tmp_path / "out.docx"
        doc = WordTemplate(make_minimal_docx()).open()
        doc.add_document_variables({"order_id": "12345"})
        doc.save(out)
        assert out.exists()

    def test_missing_template_raises(self, tmp_path):
        with pytest.raises(FileNotFoundError):
            WordTemplate(tmp_path / "missing.docx")
