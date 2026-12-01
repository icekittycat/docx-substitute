"""Unit tests for docx_substitute.placeholder_replacer"""

from __future__ import annotations

from lxml import etree

from docx_substitute import substitute

_W = "http://schemas.openxmlformats.org/wordprocessingml/2006/main"


def _doc(*para_texts: str) -> bytes:
    """Build minimal Word XML bytes with one run per paragraph."""
    paras = "".join(f"<w:p><w:r><w:t>{t}</w:t></w:r></w:p>" for t in para_texts)
    return (
        f'<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
        f'<w:document xmlns:w="{_W}"><w:body>{paras}</w:body></w:document>'
    ).encode()


def _texts(result: bytes) -> list[str]:
    """Extract all <w:t> text values from a result document."""
    root = etree.fromstring(result)
    return [t.text or "" for t in root.iter(f"{{{_W}}}t")]


def _brs(result: bytes) -> int:
    """Count <w:br/> elements in a result document."""
    root = etree.fromstring(result)
    return sum(1 for _ in root.iter(f"{{{_W}}}br"))


class TestSubstitute:
    def test_replaces_known_placeholder(self):
        result = substitute(_doc("Hello {{name}}"), {"name": "World"})
        assert _texts(result) == ["Hello World"]

    def test_leaves_unknown_placeholder_unchanged(self):
        result = substitute(_doc("{{unknown}}"), {})
        assert _texts(result) == ["{{unknown}}"]

    def test_replaces_multiple_placeholders(self):
        result = substitute(_doc("{{a}} and {{b}}"), {"a": "foo", "b": "bar"})
        assert _texts(result) == ["foo and bar"]

    def test_dot_separated_key(self):
        result = substitute(_doc("{{order.id}}"), {"order.id": "1042"})
        assert _texts(result) == ["1042"]

    def test_non_xml_bytes_returned_unchanged(self):
        raw = b"\xff\xfe binary content"
        assert substitute(raw, {"key": "val"}) == raw

    def test_no_placeholders_unchanged(self):
        doc = _doc("No placeholders here")
        assert _texts(substitute(doc, {"key": "val"})) == ["No placeholders here"]

    def test_numeric_value_inserted(self):
        result = substitute(_doc("Count: {{count}}"), {"count": 7})
        assert _texts(result) == ["Count: 7"]

    def test_multiline_value_produces_br_elements(self):
        result = substitute(_doc("{{config}}"), {"config": "line1\nline2\nline3"})
        assert _texts(result) == ["line1", "line2", "line3"]
        assert _brs(result) == 2

    def test_split_run_placeholder_is_merged_and_substituted(self):
        """Placeholder split across multiple runs by Word is still substituted."""
        xml = (
            f'<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
            f'<w:document xmlns:w="{_W}"><w:body><w:p>'
            f'<w:r><w:rPr><w:rFonts w:ascii="Consolas"/></w:rPr><w:t>{{{{doc.section.</w:t></w:r>'
            f'<w:r><w:rPr><w:rFonts w:ascii="Consolas"/></w:rPr><w:t>title}}}}</w:t></w:r>'
            f"</w:p></w:body></w:document>"
        ).encode()
        result = substitute(xml, {"doc.section.title": "config-content"})
        assert _texts(result) == ["config-content"]

    def test_proof_err_between_runs_is_handled(self):
        """Word spell-check markers between runs do not block substitution."""
        xml = (
            f'<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
            f'<w:document xmlns:w="{_W}"><w:body><w:p>'
            f"<w:r><w:t>{{{{doc.section.</w:t></w:r>"
            f'<w:proofErr w:type="gramStart"/>'
            f"<w:r><w:t>address}}}}</w:t></w:r>"
            f"</w:p></w:body></w:document>"
        ).encode()
        result = substitute(xml, {"doc.section.address": "config"})
        assert _texts(result) == ["config"]

    def test_malformed_xml_returned_unchanged(self):
        malformed = b"<w:document><w:body><w:p></w:document>"
        assert substitute(malformed, {"key": "val"}) == malformed

    def test_multiline_value_with_run_formatting_preserved_on_break(self):
        """Line-break runs copy the first run's rPr formatting."""
        xml = (
            f'<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
            f'<w:document xmlns:w="{_W}"><w:body><w:p>'
            f'<w:r><w:rPr><w:rFonts w:ascii="Consolas"/></w:rPr><w:t>{{{{config}}}}</w:t></w:r>'
            f"</w:p></w:body></w:document>"
        ).encode()
        result = substitute(xml, {"config": "line1\nline2"})
        assert _texts(result) == ["line1", "line2"]
        assert _brs(result) == 1
        root = etree.fromstring(result)
        r_pr_elements = list(root.iter(f"{{{_W}}}rPr"))
        assert len(r_pr_elements) == 3  # break run, plus one per text run

    def test_leading_or_trailing_space_preserved(self):
        result = substitute(_doc("{{config}}"), {"config": " padded "})
        root = etree.fromstring(result)
        t = next(root.iter(f"{{{_W}}}t"))
        assert t.get("{http://www.w3.org/XML/1998/namespace}space") == "preserve"


class TestConditionalBlocks:
    def test_truthy_condition_keeps_content_and_strips_markers(self):
        doc = _doc("{% if enabled %}", "Section body {{name}}", "{% endif %}")
        result = substitute(doc, {"enabled": True, "name": "World"})
        assert _texts(result) == ["Section body World"]

    def test_falsy_condition_removes_whole_block(self):
        doc = _doc("Before", "{% if enabled %}", "Section body", "{% endif %}", "After")
        result = substitute(doc, {"enabled": False})
        assert _texts(result) == ["Before", "After"]

    def test_missing_condition_key_is_falsy(self):
        doc = _doc("{% if missing %}", "Section body", "{% endif %}")
        result = substitute(doc, {})
        assert _texts(result) == []

    def test_equality_condition_true(self):
        doc = _doc("{% if order.items == 2 %}", "Two-item content", "{% endif %}")
        result = substitute(doc, {"order.items": 2})
        assert _texts(result) == ["Two-item content"]

    def test_equality_condition_false(self):
        doc = _doc("{% if order.items == 2 %}", "Two-item content", "{% endif %}")
        result = substitute(doc, {"order.items": 1})
        assert _texts(result) == []

    def test_not_equal_condition(self):
        doc = _doc("{% if order.items != 2 %}", "Not two", "{% endif %}")
        result = substitute(doc, {"order.items": 1})
        assert _texts(result) == ["Not two"]

    def test_ge_condition_true(self):
        doc = _doc("{% if score &gt;= 90 %}", "Grade: A", "{% endif %}")
        result = substitute(doc, {"score": 95})
        assert _texts(result) == ["Grade: A"]

    def test_ge_condition_false(self):
        doc = _doc("{% if score &gt;= 90 %}", "Grade: A", "{% endif %}")
        result = substitute(doc, {"score": 85})
        assert _texts(result) == []

    def test_eq_condition(self):
        doc = _doc("{% if items == 2 %}", "Two", "{% endif %}")
        assert _texts(substitute(doc, {"items": 2})) == ["Two"]
        assert _texts(substitute(doc, {"items": 1})) == []

    def test_ne_condition(self):
        doc = _doc("{% if items != 2 %}", "Not two", "{% endif %}")
        assert _texts(substitute(doc, {"items": 1})) == ["Not two"]
        assert _texts(substitute(doc, {"items": 2})) == []

    def test_gt_condition(self):
        doc = _doc("{% if score &gt; 90 %}", "Above 90", "{% endif %}")
        assert _texts(substitute(doc, {"score": 91})) == ["Above 90"]
        assert _texts(substitute(doc, {"score": 90})) == []

    def test_lt_condition(self):
        doc = _doc("{% if score &lt; 90 %}", "Below 90", "{% endif %}")
        assert _texts(substitute(doc, {"score": 89})) == ["Below 90"]
        assert _texts(substitute(doc, {"score": 90})) == []

    def test_numeric_operator_with_non_numeric_value_is_false(self):
        doc = _doc("{% if score &gt;= 90 %}", "Grade: A", "{% endif %}")
        result = substitute(doc, {"score": "not-a-number"})
        assert _texts(result) == []

    def test_unmatched_start_marker_left_in_place(self):
        doc = _doc("{% if enabled %}", "Section body")
        result = substitute(doc, {"enabled": True})
        assert _texts(result) == ["{% if enabled %}", "Section body"]

    def test_conditional_table_row_kept_strips_row_markers(self):
        xml = (
            f'<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
            f'<w:document xmlns:w="{_W}"><w:body><w:tbl>'
            f"<w:tr><w:tc><w:p><w:r><w:t>{{% if enabled %}}</w:t></w:r></w:p></w:tc></w:tr>"
            f"<w:tr><w:tc><w:p><w:r><w:t>Row content</w:t></w:r></w:p></w:tc></w:tr>"
            f"<w:tr><w:tc><w:p><w:r><w:t>{{% endif %}}</w:t></w:r></w:p></w:tc></w:tr>"
            f"</w:tbl></w:body></w:document>"
        ).encode()
        result = substitute(xml, {"enabled": True})
        root = etree.fromstring(result)
        rows = list(root.iter(f"{{{_W}}}tr"))
        assert len(rows) == 1
        assert _texts(result) == ["Row content"]

    def test_conditional_table_row_removed_when_falsy(self):
        xml = (
            f'<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
            f'<w:document xmlns:w="{_W}"><w:body><w:tbl>'
            f"<w:tr><w:tc><w:p><w:r><w:t>Keep me</w:t></w:r></w:p></w:tc></w:tr>"
            f"<w:tr><w:tc><w:p><w:r><w:t>{{% if enabled %}}</w:t></w:r></w:p></w:tc></w:tr>"
            f"<w:tr><w:tc><w:p><w:r><w:t>Row content</w:t></w:r></w:p></w:tc></w:tr>"
            f"<w:tr><w:tc><w:p><w:r><w:t>{{% endif %}}</w:t></w:r></w:p></w:tc></w:tr>"
            f"</w:tbl></w:body></w:document>"
        ).encode()
        result = substitute(xml, {"enabled": False})
        root = etree.fromstring(result)
        rows = list(root.iter(f"{{{_W}}}tr"))
        assert len(rows) == 1
        assert _texts(result) == ["Keep me"]

    def test_else_branch_used_when_condition_true(self):
        doc = _doc("{% if enabled %}", "If content {{name}}", "{% else %}", "Else content", "{% endif %}")
        result = substitute(doc, {"enabled": True, "name": "World"})
        assert _texts(result) == ["If content World"]

    def test_else_branch_used_when_condition_false(self):
        doc = _doc("{% if enabled %}", "If content", "{% else %}", "Else content {{name}}", "{% endif %}")
        result = substitute(doc, {"enabled": False, "name": "World"})
        assert _texts(result) == ["Else content World"]

    def test_else_branch_with_equality_condition(self):
        doc = _doc(
            "{% if order.items == 2 %}",
            "Two-item content",
            "{% else %}",
            "One-item content",
            "{% endif %}",
        )
        result = substitute(doc, {"order.items": 1})
        assert _texts(result) == ["One-item content"]

    def test_else_branch_table_row_kept(self):
        xml = (
            f'<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
            f'<w:document xmlns:w="{_W}"><w:body><w:tbl>'
            f"<w:tr><w:tc><w:p><w:r><w:t>{{% if enabled %}}</w:t></w:r></w:p></w:tc></w:tr>"
            f"<w:tr><w:tc><w:p><w:r><w:t>If row</w:t></w:r></w:p></w:tc></w:tr>"
            f"<w:tr><w:tc><w:p><w:r><w:t>{{% else %}}</w:t></w:r></w:p></w:tc></w:tr>"
            f"<w:tr><w:tc><w:p><w:r><w:t>Else row</w:t></w:r></w:p></w:tc></w:tr>"
            f"<w:tr><w:tc><w:p><w:r><w:t>{{% endif %}}</w:t></w:r></w:p></w:tc></w:tr>"
            f"</w:tbl></w:body></w:document>"
        ).encode()
        result = substitute(xml, {"enabled": False})
        root = etree.fromstring(result)
        rows = list(root.iter(f"{{{_W}}}tr"))
        assert len(rows) == 1
        assert _texts(result) == ["Else row"]

    def test_elif_branch_selected_when_if_false(self):
        doc = _doc(
            "{% if order.items == 1 %}",
            "One-item content",
            "{% elif order.items == 2 %}",
            "Two-item content",
            "{% else %}",
            "Other content",
            "{% endif %}",
        )
        result = substitute(doc, {"order.items": 2})
        assert _texts(result) == ["Two-item content"]

    def test_elif_branch_falls_through_to_else(self):
        doc = _doc(
            "{% if order.items == 1 %}",
            "One-item content",
            "{% elif order.items == 2 %}",
            "Two-item content",
            "{% else %}",
            "Other content",
            "{% endif %}",
        )
        result = substitute(doc, {"order.items": 3})
        assert _texts(result) == ["Other content"]

    def test_first_matching_branch_wins(self):
        """If the first branch's condition holds, later elif/else branches are ignored."""
        doc = _doc(
            "{% if enabled %}",
            "If content",
            "{% elif enabled %}",
            "Elif content",
            "{% endif %}",
        )
        result = substitute(doc, {"enabled": True})
        assert _texts(result) == ["If content"]

    def test_no_branch_matches_and_no_else_removes_everything(self):
        doc = _doc(
            "Before",
            "{% if order.items == 1 %}",
            "One-item content",
            "{% elif order.items == 2 %}",
            "Two-item content",
            "{% endif %}",
            "After",
        )
        result = substitute(doc, {"order.items": 3})
        assert _texts(result) == ["Before", "After"]

    def test_multiple_elif_branches(self):
        doc = _doc(
            "{% if order.items == 1 %}",
            "One",
            "{% elif order.items == 2 %}",
            "Two",
            "{% elif order.items == 3 %}",
            "Three",
            "{% else %}",
            "Other",
            "{% endif %}",
        )
        result = substitute(doc, {"order.items": 3})
        assert _texts(result) == ["Three"]

    def test_elif_table_rows(self):
        xml = (
            f'<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
            f'<w:document xmlns:w="{_W}"><w:body><w:tbl>'
            f"<w:tr><w:tc><w:p><w:r><w:t>{{% if items == 1 %}}</w:t></w:r></w:p></w:tc></w:tr>"
            f"<w:tr><w:tc><w:p><w:r><w:t>One row</w:t></w:r></w:p></w:tc></w:tr>"
            f"<w:tr><w:tc><w:p><w:r><w:t>{{% elif items == 2 %}}</w:t></w:r></w:p></w:tc></w:tr>"
            f"<w:tr><w:tc><w:p><w:r><w:t>Two row</w:t></w:r></w:p></w:tc></w:tr>"
            f"<w:tr><w:tc><w:p><w:r><w:t>{{% endif %}}</w:t></w:r></w:p></w:tc></w:tr>"
            f"</w:tbl></w:body></w:document>"
        ).encode()
        result = substitute(xml, {"items": 2})
        root = etree.fromstring(result)
        rows = list(root.iter(f"{{{_W}}}tr"))
        assert len(rows) == 1
        assert _texts(result) == ["Two row"]


class TestConditionExpressions:
    def test_string_literal_compares_against_python_str(self):
        doc = _doc("{% if shipping == 'express' %}", "Fast", "{% endif %}")
        assert _texts(substitute(doc, {"shipping": "express"})) == ["Fast"]
        assert _texts(substitute(doc, {"shipping": "standard"})) == []

    def test_python_truthiness_is_used_for_bare_keys(self):
        doc = _doc("{% if flag %}", "On", "{% endif %}")
        for falsy in (None, False, 0, "", [], {}):
            assert _texts(substitute(doc, {"flag": falsy})) == []
        for truthy in (True, 1, "0", [0], {"a": 1}):
            assert _texts(substitute(doc, {"flag": truthy})) == ["On"]

    def test_numeric_literal_matches_ints_floats_and_numeric_strings(self):
        doc = _doc("{% if n == 2 %}", "Two", "{% endif %}")
        for value in (2, 2.0, "2"):
            assert _texts(substitute(doc, {"n": value})) == ["Two"]
        assert _texts(substitute(doc, {"n": "two"})) == []

    def test_boolean_operators_and_parentheses(self):
        doc = _doc("{% if (a == 1 or a == 2) and not b %}", "Hit", "{% endif %}")
        assert _texts(substitute(doc, {"a": 2, "b": False})) == ["Hit"]
        assert _texts(substitute(doc, {"a": 2, "b": True})) == []
        assert _texts(substitute(doc, {"a": 3, "b": False})) == []

    def test_nested_blocks(self):
        doc = _doc("{% if outer %}", "A", "{% if inner %}", "B", "{% endif %}", "C", "{% endif %}")
        assert _texts(substitute(doc, {"outer": True, "inner": True})) == ["A", "B", "C"]
        assert _texts(substitute(doc, {"outer": True, "inner": False})) == ["A", "C"]
        assert _texts(substitute(doc, {"outer": False, "inner": True})) == []

    def test_invalid_expression_is_left_in_place(self):
        doc = _doc("{% if a == %}", "Body", "{% endif %}")
        assert _texts(substitute(doc, {"a": 1})) == ["{% if a == %}", "Body", "{% endif %}"]

    def test_old_bash_style_markers_are_plain_text(self):
        doc = _doc("{{ if [ enabled ]; then }}", "Body", "{{ fi }}")
        assert _texts(substitute(doc, {"enabled": True})) == ["{{ if [ enabled ]; then }}", "Body", "{{ fi }}"]
