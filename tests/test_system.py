"""System tests: fill realistic Word templates (cover page, tables, picture, fields, hyperlink)."""

from __future__ import annotations

import html
import json
import re
import sys
import zipfile
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).parent / "fixtures"))

from fill_examples import FIXTURES, NAMES, fill

VARIABLES = json.loads((FIXTURES / "design_variables.json").read_text(encoding="utf-8"))


def read_parts(path: Path) -> dict[str, bytes]:
    with zipfile.ZipFile(path) as archive:
        return {name: archive.read(name) for name in archive.namelist()}


def is_xml_part(name: str) -> bool:
    return name.startswith("word/") and name.endswith(".xml")


def visible_text(parts: dict[str, bytes], name: str) -> str:
    return html.unescape(re.sub(r"<[^>]+>", " ", parts[name].decode("utf-8")))


def all_text(parts: dict[str, bytes]) -> str:
    return " ".join(visible_text(parts, name) for name in parts if is_xml_part(name))


@pytest.fixture(params=NAMES)
def name(request):
    return request.param


def test_nothing_is_left_unresolved(name, tmp_path):
    text = all_text(read_parts(fill(name, tmp_path)))
    assert re.findall(r"\{\{[^}]*\}\}", text) == []
    assert "{%" not in text


def test_images_and_relationships_are_untouched(name, tmp_path):
    before = read_parts(FIXTURES / f"{name}_template.docx")
    after = read_parts(fill(name, tmp_path))
    assert set(before) == set(after)
    untouched = [part for part in before if not is_xml_part(part)]
    assert any(part.startswith("word/media/") for part in untouched)
    assert all(before[part] == after[part] for part in untouched)


def test_fields_and_hyperlink_survive(name, tmp_path):
    before = read_parts(FIXTURES / f"{name}_template.docx")
    after = read_parts(fill(name, tmp_path))
    for marker in (b"SEQ Figure", b"<w:drawing>", b"<w:hyperlink "):
        assert after["word/document.xml"].count(marker) == before["word/document.xml"].count(marker)
    assert b"PAGE" in after["word/footer1.xml"]


def test_header_and_footer_are_filled(name, tmp_path):
    parts = read_parts(fill(name, tmp_path))
    assert VARIABLES["project.name"] in visible_text(parts, "word/header1.xml")
    assert VARIABLES["project.code"] in visible_text(parts, "word/footer1.xml")


def test_multiline_value_becomes_line_breaks(tmp_path):
    parts = read_parts(fill("design_report", tmp_path))
    snippet = VARIABLES["config.snippet"]
    assert parts["word/document.xml"].count(b"<w:br/>") >= snippet.count("\n")
    assert "rollback_on_failure: true" in visible_text(parts, "word/document.xml")


@pytest.mark.parametrize(
    ("overrides", "present", "absent"),
    [
        (
            {"environment": "production", "ha.enabled": True},
            ["Production is deployed only from main", "active-passive pair", "Approval gate", "Controller failover"],
            ["Staging mirrors production", "Development runs a single controller"],
        ),
        (
            {"environment": "production", "ha.enabled": False},
            ["Production is deployed only from main", "Approval gate"],
            ["active-passive pair", "Controller failover"],
        ),
        (
            {"environment": "staging", "ha.enabled": True},
            ["Staging mirrors production", "Controller failover"],
            ["Production is deployed only from main", "Approval gate", "5. Approval", "Development runs"],
        ),
        (
            {"environment": "development", "ha.enabled": False},
            ["Development runs a single controller"],
            ["Staging mirrors production", "Production is deployed only from main", "Controller failover"],
        ),
    ],
)
def test_conditional_branches(overrides, present, absent, tmp_path):
    text = visible_text(read_parts(fill("design_report", tmp_path, overrides)), "word/document.xml")
    for fragment in present:
        assert fragment in text
    for fragment in absent:
        assert fragment not in text


def test_summary_follows_the_environment(tmp_path):
    production = all_text(read_parts(fill("design_summary", tmp_path / "a", {"environment": "production"})))
    development = all_text(read_parts(fill("design_summary", tmp_path / "b", {"environment": "development"})))
    assert production != development
