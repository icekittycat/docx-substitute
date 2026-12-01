//! `{{key}}` substitution and `{% if %}` / `{% elif %}` / `{% else %}` / `{% endif %}` conditional sections
//! for Word XML parts.

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;

use crate::dom::{DOCUMENT, NodeId, Tree};
use crate::expr::Expr;

static PLACEHOLDER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{\{(\w[\w.]*)\}\}").unwrap());
static IF_TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\{%\s*if\b\s*(.+?)\s*%\}$").unwrap());
static ELIF_TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\{%\s*elif\b\s*(.+?)\s*%\}$").unwrap());
static ELSE_TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\{%\s*else\s*%\}$").unwrap());
static ENDIF_TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\{%\s*endif\s*%\}$").unwrap());

/// A template variable.
///
/// Carries the three views that substitution and conditions need, so front-ends with their own
/// type system (such as the Python bindings) can decide how a value stringifies, whether it is
/// truthy, and whether it is numeric.
#[derive(Debug, Clone, PartialEq)]
pub struct Value {
    /// Text inserted for `{{key}}` and compared with string literals.
    pub text: String,
    /// Result of a bare `{% if key %}` test.
    pub truthy: bool,
    /// Operand for number literals and `<`, `<=`, `>`, `>=`; `None` makes those comparisons false.
    pub number: Option<f64>,
}

impl Value {
    pub fn new(text: impl Into<String>, truthy: bool, number: Option<f64>) -> Self {
        Self {
            text: text.into(),
            truthy,
            number,
        }
    }
}

pub(crate) fn parse_number(text: &str) -> Option<f64> {
    text.trim().parse().ok()
}

impl From<&str> for Value {
    fn from(text: &str) -> Self {
        Self::new(text, !text.is_empty(), parse_number(text))
    }
}

impl From<String> for Value {
    fn from(text: String) -> Self {
        let (truthy, number) = (!text.is_empty(), parse_number(&text));
        Self::new(text, truthy, number)
    }
}

impl From<i64> for Value {
    fn from(n: i64) -> Self {
        Self::new(n.to_string(), n != 0, Some(n as f64))
    }
}

/// Booleans render as `True` / `False` so templates behave the same as with the Python bindings.
impl From<bool> for Value {
    fn from(b: bool) -> Self {
        Self::new(if b { "True" } else { "False" }, b, Some(f64::from(u8::from(b))))
    }
}

/// Flat mapping of token keys to values.
pub type Variables = HashMap<String, Value>;

/// Replace all `{{key}}` tokens in `xml` using `variables`.
///
/// Works on the parsed XML tree rather than on raw text, so it is unaffected by Word splitting a
/// token across runs (spell-check splits, `proofErr` elements, rsid noise, etc.). In each
/// paragraph that contains a token, the text of all runs is joined, substituted and written back
/// as a single run (copying the first run's formatting); other paragraphs are untouched.
/// Multiline values become `<w:br/>` line breaks, tokens without a matching key are left
/// unchanged, and characters that XML 1.0 forbids are dropped from inserted values.
///
/// Input that is not UTF-8 or not well-formed XML is returned unchanged.
///
/// `{% if cond %} ... {% endif %}` paragraph pairs mark a conditional section: the enclosed content
/// (or the enclosing table rows, if each directive is the sole content of its row) is kept, with
/// the directives stripped, when `cond` holds, and removed otherwise. Any number of
/// `{% elif cond %}` branches and an optional trailing `{% else %}` may follow, the first branch
/// whose condition holds is kept, and blocks may be nested. A condition is a Jinja-like expression
/// over flat dotted keys: a bare key tests truthiness, `==` and `!=` compare (a number literal
/// numerically, a quoted string as text), `<`, `<=`, `>` and `>=` compare numbers, and `and`, `or`,
/// `not` and parentheses combine them. A directive whose expression doesn't parse is left in place.
pub fn substitute(xml: &[u8], variables: &Variables) -> Vec<u8> {
    substitute_if_changed(xml, variables).unwrap_or_else(|| xml.to_vec())
}

/// Like [`substitute`], but returns `None` when `xml` would come back unchanged.
pub(crate) fn substitute_if_changed(xml: &[u8], variables: &Variables) -> Option<Vec<u8>> {
    // Every token or marker contains a brace, so parts without one need no parsing at all.
    if !xml.contains(&b'{') {
        return None;
    }
    let text = std::str::from_utf8(xml).ok()?;
    let mut tree = Tree::parse(text.strip_prefix('\u{feff}').unwrap_or(text))?;

    let mut changed = process_conditional_blocks(&mut tree, variables);
    for para in tree.descendants_w(DOCUMENT, "p") {
        if tree.is_attached(para) {
            changed |= substitute_paragraph(&mut tree, para, variables);
        }
    }

    changed.then(|| tree.serialize().into_bytes())
}

/// Concatenated, trimmed text of a paragraph's runs.
fn paragraph_text(tree: &Tree, para: NodeId) -> String {
    let mut text = String::new();
    for run in tree.descendants_w(para, "r") {
        for t in tree.children_w(run, "t") {
            text.push_str(&tree.text_of(t));
        }
    }
    text.trim().to_owned()
}

/// A conditional directive that is the only content of a paragraph.
enum Directive {
    If(Expr),
    Elif(Expr),
    Else,
    Endif,
}

fn parse_directive(text: &str) -> Option<Directive> {
    if let Some(caps) = IF_TAG.captures(text) {
        return Expr::parse(&caps[1]).map(Directive::If);
    }
    if let Some(caps) = ELIF_TAG.captures(text) {
        return Expr::parse(&caps[1]).map(Directive::Elif);
    }
    if ELSE_TAG.is_match(text) {
        return Some(Directive::Else);
    }
    ENDIF_TAG.is_match(text).then_some(Directive::Endif)
}

fn process_conditional_blocks(tree: &mut Tree, variables: &Variables) -> bool {
    let paragraphs = tree.descendants_w(DOCUMENT, "p");
    let directives: Vec<Option<Directive>> = paragraphs
        .iter()
        .map(|&p| parse_directive(&paragraph_text(tree, p)))
        .collect();
    let mut changed = false;

    // Outer blocks are resolved before the nested ones inside their kept branch; directives that
    // an outer block already removed are detached and skipped.
    for (index, directive) in directives.iter().enumerate() {
        let Some(Directive::If(condition)) = directive else {
            continue;
        };
        if !tree.is_attached(paragraphs[index]) {
            continue;
        }

        let mut branches = vec![(index, condition)];
        let mut else_index = None;
        let mut end_index = None;
        let mut depth = 0usize;

        for (i, candidate) in directives.iter().enumerate().skip(index + 1) {
            if !tree.is_attached(paragraphs[i]) {
                continue;
            }
            match candidate {
                Some(Directive::If(_)) => depth += 1,
                Some(Directive::Endif) if depth == 0 => {
                    end_index = Some(i);
                    break;
                }
                Some(Directive::Endif) => depth -= 1,
                Some(Directive::Elif(expr)) if depth == 0 && else_index.is_none() => branches.push((i, expr)),
                Some(Directive::Else) if depth == 0 && else_index.is_none() => else_index = Some(i),
                _ => {}
            }
        }

        let Some(end_index) = end_index else {
            continue;
        };

        let mut marker_indices: Vec<usize> = branches.iter().map(|&(i, _)| i).collect();
        marker_indices.extend(else_index);
        marker_indices.push(end_index);

        let selected = branches
            .iter()
            .position(|(_, expr)| expr.evaluate(variables))
            .or_else(|| else_index.map(|_| branches.len()));

        let markers: Vec<NodeId> = marker_indices.iter().map(|&i| paragraphs[i]).collect();
        changed |= apply_conditional_chain(tree, &markers, selected);
    }

    changed
}

/// The element that stands for a marker: its table row if the marker is the row's only content.
fn block_element(tree: &Tree, para: NodeId) -> NodeId {
    if let Some(cell) = tree.parent(para)
        && tree.is_w(cell, "tc")
        && let Some(row) = tree.parent(cell)
        && tree.is_w(row, "tr")
    {
        let row_text: String = tree
            .descendants_w(row, "p")
            .into_iter()
            .map(|p| paragraph_text(tree, p))
            .collect();
        if row_text == paragraph_text(tree, para) {
            return row;
        }
    }
    para
}

/// Resolve markers to a shared parent and its sibling elements, preferring table rows.
fn resolve_block_parent(tree: &Tree, markers: &[NodeId]) -> Option<(NodeId, Vec<NodeId>)> {
    let rows: Vec<NodeId> = markers.iter().map(|&m| block_element(tree, m)).collect();
    let shared = |elements: &[NodeId]| {
        let parent = tree.parent(elements[0])?;
        elements
            .iter()
            .all(|&e| tree.parent(e) == Some(parent))
            .then_some(parent)
    };
    shared(&rows)
        .map(|parent| (parent, rows))
        .or_else(|| shared(markers).map(|parent| (parent, markers.to_vec())))
}

/// Keep only the content after `markers[selected]` (or nothing if `None`), dropping all markers.
fn apply_conditional_chain(tree: &mut Tree, markers: &[NodeId], selected: Option<usize>) -> bool {
    let Some((parent, elements)) = resolve_block_parent(tree, markers) else {
        return false;
    };

    let siblings = tree.node_children(parent);
    let Some(positions) = elements
        .iter()
        .map(|e| siblings.iter().position(|s| s == e))
        .collect::<Option<Vec<usize>>>()
    else {
        return false;
    };

    let inclusive = |from: usize, to: usize| -> Vec<NodeId> {
        if from <= to {
            siblings[from..=to].to_vec()
        } else {
            Vec::new()
        }
    };
    let first = positions[0];
    let last = positions[positions.len() - 1];

    let doomed = match selected {
        None => inclusive(first, last),
        Some(selected) => {
            let mut doomed = inclusive(first, positions[selected]);
            doomed.extend(inclusive(positions[selected + 1], last));
            doomed
        }
    };
    for element in doomed {
        tree.detach_with_tail(element);
    }
    true
}

fn substitute_paragraph(tree: &mut Tree, para: NodeId, variables: &Variables) -> bool {
    let runs = tree.descendants_w(para, "r");
    let full_text: String = runs
        .iter()
        .flat_map(|&r| tree.children_w(r, "t"))
        .map(|t| tree.text_of(t))
        .collect();

    if !full_text.contains("{{") {
        return false;
    }

    let substituted = PLACEHOLDER.replace_all(&full_text, |caps: &regex::Captures<'_>| {
        variables
            .get(&caps[1])
            .map_or_else(|| caps[0].to_owned(), |v| v.text.clone())
    });

    let rpr = runs.first().and_then(|&r| tree.child_w(r, "rPr"));
    for &run in &runs {
        tree.detach_with_tail(run);
    }

    let prefix = tree.prefix_with_colon(para);
    for (i, line) in substituted.split('\n').enumerate() {
        if i > 0 {
            let br_run = new_run(tree, &prefix, rpr);
            let br = tree.new_element(format!("{prefix}br"), prefix.len() + 2, true);
            tree.append_child(br_run, br);
            tree.append_child(para, br_run);
        }
        let run = new_run(tree, &prefix, rpr);
        let start = if line.starts_with(' ') || line.ends_with(' ') {
            format!("{prefix}t xml:space=\"preserve\"")
        } else {
            format!("{prefix}t")
        };
        let t = tree.new_element(start, prefix.len() + 1, true);
        tree.append_text(t, line);
        tree.append_child(run, t);
        tree.append_child(para, run);
    }
    true
}

fn new_run(tree: &mut Tree, prefix: &str, rpr: Option<NodeId>) -> NodeId {
    let run = tree.new_element(format!("{prefix}r"), prefix.len() + 1, true);
    if let Some(rpr) = rpr {
        let copy = tree.deep_clone(rpr);
        tree.append_child(run, copy);
    }
    run
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: &str = crate::dom::W_NS;

    fn vars<const N: usize>(entries: [(&str, Value); N]) -> Variables {
        entries.into_iter().map(|(k, v)| (k.to_owned(), v)).collect()
    }

    fn wrap(body: &str) -> Vec<u8> {
        format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="{W}"><w:body>{body}</w:body></w:document>"#)
            .into_bytes()
    }

    fn doc(paras: &[&str]) -> Vec<u8> {
        wrap(
            &paras
                .iter()
                .map(|t| format!("<w:p><w:r><w:t>{t}</w:t></w:r></w:p>"))
                .collect::<String>(),
        )
    }

    fn texts(result: &[u8]) -> Vec<String> {
        let tree = Tree::parse(std::str::from_utf8(result).unwrap()).unwrap();
        tree.descendants_w(DOCUMENT, "t")
            .into_iter()
            .map(|t| tree.text_of(t))
            .collect()
    }

    fn count(result: &[u8], local: &str) -> usize {
        let tree = Tree::parse(std::str::from_utf8(result).unwrap()).unwrap();
        tree.descendants_w(DOCUMENT, local).len()
    }

    fn run(paras: &[&str], variables: &Variables) -> Vec<String> {
        texts(&substitute(&doc(paras), variables))
    }

    fn no_vars() -> Variables {
        Variables::new()
    }

    #[test]
    fn replaces_known_placeholder() {
        let v = vars([("name", "World".into())]);
        assert_eq!(run(&["Hello {{name}}"], &v), ["Hello World"]);
    }

    #[test]
    fn leaves_unknown_placeholder_unchanged() {
        assert_eq!(run(&["{{unknown}}"], &no_vars()), ["{{unknown}}"]);
    }

    #[test]
    fn replaces_multiple_and_dotted_placeholders() {
        let v = vars([("a", "foo".into()), ("b", "bar".into()), ("order.id", "1042".into())]);
        assert_eq!(run(&["{{a}} and {{b}}"], &v), ["foo and bar"]);
        assert_eq!(run(&["{{order.id}}"], &v), ["1042"]);
    }

    #[test]
    fn non_utf8_and_malformed_input_returned_unchanged() {
        let v = vars([("key", "val".into())]);
        let binary = b"\xff\xfe binary content";
        assert_eq!(substitute(binary, &v), binary);
        let malformed = b"<w:document><w:body><w:p></w:document> {{key}}";
        assert_eq!(substitute(malformed, &v), malformed);
    }

    #[test]
    fn doctype_is_rejected() {
        let xml = format!("<!DOCTYPE x [<!ENTITY e \"{{{{key}}}}\">]><w:document xmlns:w=\"{W}\"/>");
        let v = vars([("key", "val".into())]);
        assert_eq!(substitute(xml.as_bytes(), &v), xml.as_bytes());
    }

    #[test]
    fn document_without_braces_is_returned_verbatim() {
        let xml = doc(&["plain"]);
        assert_eq!(substitute(&xml, &no_vars()), xml);
    }

    #[test]
    fn numeric_and_bool_values_are_inserted() {
        let v = vars([("count", 7.into()), ("flag", true.into())]);
        assert_eq!(run(&["Count: {{count}} {{flag}}"], &v), ["Count: 7 True"]);
    }

    #[test]
    fn multiline_value_produces_br_elements() {
        let v = vars([("config", "line1\nline2\nline3".into())]);
        let out = substitute(&doc(&["{{config}}"]), &v);
        assert_eq!(texts(&out), ["line1", "line2", "line3"]);
        assert_eq!(count(&out, "br"), 2);
    }

    #[test]
    fn placeholder_split_across_runs_is_substituted() {
        let xml = wrap(concat!(
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Consolas"/></w:rPr><w:t>{{doc.section.</w:t></w:r>"#,
            r#"<w:proofErr w:type="gramStart"/>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Consolas"/></w:rPr><w:t>title}}</w:t></w:r></w:p>"#,
        ));
        let v = vars([("doc.section.title", "config-content".into())]);
        let out = substitute(&xml, &v);
        assert_eq!(texts(&out), ["config-content"]);
        assert!(
            String::from_utf8(out)
                .unwrap()
                .contains(r#"<w:proofErr w:type="gramStart"/>"#)
        );
    }

    #[test]
    fn line_break_runs_copy_first_run_formatting() {
        let xml = wrap(r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Consolas"/></w:rPr><w:t>{{config}}</w:t></w:r></w:p>"#);
        let out = substitute(&xml, &vars([("config", "line1\nline2".into())]));
        assert_eq!(texts(&out), ["line1", "line2"]);
        assert_eq!(count(&out, "br"), 1);
        assert_eq!(count(&out, "rPr"), 3);
    }

    #[test]
    fn leading_or_trailing_space_is_preserved() {
        let out = substitute(&doc(&["{{config}}"]), &vars([("config", " padded ".into())]));
        let s = String::from_utf8(out).unwrap();
        assert!(s.contains(r#"<w:t xml:space="preserve"> padded </w:t>"#), "{s}");
    }

    #[test]
    fn values_are_escaped_and_invalid_xml_chars_dropped() {
        let out = substitute(&doc(&["{{v}}"]), &vars([("v", "a<b>&c\u{1b}d\re".into())]));
        let s = String::from_utf8(out.clone()).unwrap();
        assert!(s.contains("a&lt;b&gt;&amp;cd&#13;e"), "{s}");
        assert_eq!(texts(&out), ["a<b>&cd\re"]);
    }

    #[test]
    fn existing_entities_survive_a_round_trip() {
        let v = vars([("n", "x".into())]);
        let out = substitute(&doc(&["R&amp;D &#x41; {{n}}", "plain &lt;tag&gt;"]), &v);
        assert_eq!(texts(&out), ["R&D A x", "plain <tag>"]);
        assert!(String::from_utf8(out).unwrap().contains("plain &lt;tag&gt;"));
    }

    #[test]
    fn unbalanced_markup_and_unknown_entities_are_rejected() {
        let v = vars([("k", "v".into())]);
        for body in [
            "<w:p><w:r><w:t>{{k}}&nbsp;</w:t></w:r></w:p>",
            "<w:p>{{k}}",
            "<w:p/></w:body></w:document><x/>",
        ] {
            let xml = wrap(body);
            assert_eq!(substitute(&xml, &v), xml, "{body}");
        }
    }

    #[test]
    fn other_prefixes_and_default_namespace_are_recognised() {
        let xml = format!(r#"<doc xmlns="{W}"><body><p><r><t>{{{{k}}}}</t></r></p></body></doc>"#);
        let out = substitute(xml.as_bytes(), &vars([("k", "v".into())]));
        let s = String::from_utf8(out).unwrap();
        assert!(s.contains("<r><t>v</t></r>"), "{s}");
    }

    #[test]
    fn declarations_attributes_and_comments_round_trip() {
        let xml = format!(
            r#"<w:document xmlns:w="{W}" xmlns:x="urn:x" x:a="1&amp;2"><!-- note --><w:body><w:p w:rsidR="00AB"><w:r><w:t>{{{{k}}}}</w:t></w:r></w:p></w:body></w:document>"#
        );
        let out = String::from_utf8(substitute(xml.as_bytes(), &vars([("k", "v".into())]))).unwrap();
        assert!(out.contains(&format!(
            r#"<w:document xmlns:w="{W}" xmlns:x="urn:x" x:a="1&amp;2"><!-- note -->"#
        )));
        assert!(out.contains(r#"<w:p w:rsidR="00AB"><w:r><w:t>v</w:t></w:r></w:p>"#));
    }

    #[test]
    fn deep_nesting_is_rejected() {
        let xml = format!("{}{}", "<a>".repeat(300), "</a>".repeat(300));
        assert!(Tree::parse(&xml).is_none());
    }

    mod conditionals {
        use super::*;

        fn flag(on: bool) -> Variables {
            vars([("enabled", on.into()), ("name", "World".into())])
        }

        fn has_output(paras: &[&str], variables: &Variables) -> bool {
            !run(paras, variables).is_empty()
        }

        #[test]
        fn truthy_keeps_content_and_strips_markers() {
            let paras = ["{% if enabled %}", "Section body {{name}}", "{% endif %}"];
            assert_eq!(run(&paras, &flag(true)), ["Section body World"]);
        }

        #[test]
        fn falsy_removes_whole_block() {
            let paras = ["Before", "{% if enabled %}", "Section body", "{% endif %}", "After"];
            assert_eq!(run(&paras, &flag(false)), ["Before", "After"]);
        }

        #[test]
        fn missing_key_is_falsy() {
            let paras = ["{% if missing %}", "Section body", "{% endif %}"];
            assert!(run(&paras, &no_vars()).is_empty());
            let negated = ["{% if not missing %}", "Section body", "{% endif %}"];
            assert_eq!(run(&negated, &no_vars()), ["Section body"]);
        }

        #[test]
        fn equality_and_inequality() {
            let paras = ["{% if order.items == 2 %}", "Two-item content", "{% endif %}"];
            assert_eq!(run(&paras, &vars([("order.items", 2.into())])), ["Two-item content"]);
            assert!(run(&paras, &vars([("order.items", 1.into())])).is_empty());
            let ne = ["{% if order.items != 2 %}", "Not two", "{% endif %}"];
            assert_eq!(run(&ne, &vars([("order.items", 1.into())])), ["Not two"]);
        }

        #[test]
        fn quoted_strings_compare_as_text() {
            let paras = ["{% if shipping == 'express' %}", "E", "{% endif %}"];
            assert_eq!(run(&paras, &vars([("shipping", "express".into())])), ["E"]);
            assert!(run(&paras, &vars([("shipping", "standard".into())])).is_empty());
            assert!(run(&paras, &no_vars()).is_empty());
        }

        #[test]
        fn curly_quotes_from_word_autocorrect_are_accepted() {
            let paras = ["{% if shipping == \u{201c}express\u{201d} %}", "E", "{% endif %}"];
            assert_eq!(run(&paras, &vars([("shipping", "express".into())])), ["E"]);
        }

        #[test]
        fn ordering_operators() {
            // Entities, because directive text is XML.
            let check = |op: &str, actual: i64, expected: bool| {
                let marker = format!("{{% if n {op} 90 %}}");
                let paras = [marker.as_str(), "body", "{% endif %}"];
                assert_eq!(
                    has_output(&paras, &vars([("n", actual.into())])),
                    expected,
                    "{op} {actual}"
                );
            };
            check("==", 90, true);
            check("==", 91, false);
            check("!=", 91, true);
            check("!=", 90, false);
            check("&gt;", 91, true);
            check("&gt;", 90, false);
            check("&gt;=", 90, true);
            check("&gt;=", 89, false);
            check("&lt;", 89, true);
            check("&lt;", 90, false);
            check("&lt;=", 90, true);
            check("&lt;=", 91, false);
        }

        #[test]
        fn ordering_with_non_numeric_value_is_false() {
            let paras = ["{% if score &gt;= 90 %}", "Grade: A", "{% endif %}"];
            assert!(run(&paras, &vars([("score", "not-a-number".into())])).is_empty());
            assert!(run(&paras, &no_vars()).is_empty());
        }

        #[test]
        fn string_numbers_compare_numerically_against_number_literals() {
            let paras = ["{% if n &gt;= 2 %}", "yes", "{% endif %}"];
            assert_eq!(run(&paras, &vars([("n", "3".into())])), ["yes"]);
            let eq = ["{% if n == 3 %}", "yes", "{% endif %}"];
            assert_eq!(run(&eq, &vars([("n", "3".into())])), ["yes"]);
        }

        #[test]
        fn combined_conditions() {
            let and = ["{% if a == 2 and b == 'express' %}", "both", "{% endif %}"];
            let v = |a: i64, b: &str| vars([("a", a.into()), ("b", b.into())]);
            assert_eq!(run(&and, &v(2, "express")), ["both"]);
            assert!(run(&and, &v(2, "standard")).is_empty());
            let or = ["{% if a == 2 or b == 'express' %}", "either", "{% endif %}"];
            assert_eq!(run(&or, &v(1, "express")), ["either"]);
            assert!(run(&or, &v(1, "standard")).is_empty());
            let mixed = [
                "{% if (a == 1 or a == 2) and not b == 'standard' %}",
                "mixed",
                "{% endif %}",
            ];
            assert_eq!(run(&mixed, &v(2, "express")), ["mixed"]);
            assert!(run(&mixed, &v(2, "standard")).is_empty());
        }

        #[test]
        fn expression_with_ampersand_entities_is_not_valid_syntax() {
            let paras = ["{% if a &amp;&amp; b %}", "x", "{% endif %}"];
            assert_eq!(
                run(&paras, &vars([("a", true.into()), ("b", true.into())])),
                ["{% if a && b %}", "x", "{% endif %}"]
            );
        }

        #[test]
        fn malformed_expression_leaves_directives_in_place() {
            let paras = ["{% if enabled == %}", "body", "{% endif %}"];
            assert_eq!(run(&paras, &flag(true)), ["{% if enabled == %}", "body", "{% endif %}"]);
        }

        #[test]
        fn unmatched_and_stray_directives_are_left_in_place() {
            let unmatched = ["{% if enabled %}", "Section body"];
            assert_eq!(run(&unmatched, &flag(true)), ["{% if enabled %}", "Section body"]);
            let stray = ["{% else %}", "x", "{% endif %}"];
            assert_eq!(run(&stray, &flag(true)), ["{% else %}", "x", "{% endif %}"]);
        }

        #[test]
        fn directive_split_across_runs_is_recognised() {
            let xml = wrap(concat!(
                "<w:p><w:r><w:t>{% if en</w:t></w:r><w:proofErr w:type=\"spellStart\"/><w:r><w:t>abled %}</w:t></w:r></w:p>",
                "<w:p><w:r><w:t>body</w:t></w:r></w:p>",
                "<w:p><w:r><w:t>{% endif %}</w:t></w:r></w:p>",
            ));
            assert_eq!(texts(&substitute(&xml, &flag(true))), ["body"]);
        }

        #[test]
        fn else_branch() {
            let paras = [
                "{% if enabled %}",
                "If {{name}}",
                "{% else %}",
                "Else {{name}}",
                "{% endif %}",
            ];
            assert_eq!(run(&paras, &flag(true)), ["If World"]);
            assert_eq!(run(&paras, &flag(false)), ["Else World"]);
        }

        #[test]
        fn elif_branches() {
            let paras = [
                "{% if n == 1 %}",
                "One",
                "{% elif n == 2 %}",
                "Two",
                "{% elif n == 3 %}",
                "Three",
                "{% else %}",
                "Other",
                "{% endif %}",
            ];
            let at = |n: i64| run(&paras, &vars([("n", n.into())]));
            assert_eq!(at(1), ["One"]);
            assert_eq!(at(2), ["Two"]);
            assert_eq!(at(3), ["Three"]);
            assert_eq!(at(4), ["Other"]);
        }

        #[test]
        fn no_matching_branch_and_no_else_removes_everything() {
            let paras = [
                "Before",
                "{% if n == 1 %}",
                "One",
                "{% elif n == 2 %}",
                "Two",
                "{% endif %}",
                "After",
            ];
            assert_eq!(run(&paras, &vars([("n", 3.into())])), ["Before", "After"]);
        }

        #[test]
        fn first_matching_branch_wins() {
            let paras = ["{% if enabled %}", "If", "{% elif enabled %}", "Elif", "{% endif %}"];
            assert_eq!(run(&paras, &flag(true)), ["If"]);
        }

        #[test]
        fn nested_blocks_resolve_independently() {
            let paras = [
                "{% if outer %}",
                "A",
                "{% if inner %}",
                "B",
                "{% else %}",
                "C",
                "{% endif %}",
                "D",
                "{% else %}",
                "E",
                "{% endif %}",
            ];
            let at = |outer: bool, inner: bool| run(&paras, &vars([("outer", outer.into()), ("inner", inner.into())]));
            assert_eq!(at(true, true), ["A", "B", "D"]);
            assert_eq!(at(true, false), ["A", "C", "D"]);
            assert_eq!(at(false, true), ["E"]);
            assert_eq!(at(false, false), ["E"]);
        }

        #[test]
        fn nested_block_inside_an_elif_branch() {
            let paras = [
                "{% if n == 1 %}",
                "One",
                "{% elif n == 2 %}",
                "{% if flag %}",
                "Two on",
                "{% endif %}",
                "Two end",
                "{% endif %}",
            ];
            let at = |n: i64, flag: bool| run(&paras, &vars([("n", n.into()), ("flag", flag.into())]));
            assert_eq!(at(2, true), ["Two on", "Two end"]);
            assert_eq!(at(2, false), ["Two end"]);
            assert_eq!(at(1, true), ["One"]);
            assert!(at(3, true).is_empty());
        }

        fn row(text: &str) -> String {
            format!("<w:tr><w:tc><w:p><w:r><w:t>{text}</w:t></w:r></w:p></w:tc></w:tr>")
        }

        fn table(rows: &[&str]) -> Vec<u8> {
            wrap(&format!(
                "<w:tbl>{}</w:tbl>",
                rows.iter().map(|r| row(r)).collect::<String>()
            ))
        }

        #[test]
        fn table_rows_kept_or_removed() {
            let xml = table(&["Keep me", "{% if enabled %}", "Row content", "{% endif %}"]);
            let kept = substitute(&xml, &flag(true));
            assert_eq!(texts(&kept), ["Keep me", "Row content"]);
            assert_eq!(count(&kept, "tr"), 2);
            let removed = substitute(&xml, &flag(false));
            assert_eq!(texts(&removed), ["Keep me"]);
            assert_eq!(count(&removed, "tr"), 1);
        }

        #[test]
        fn table_rows_with_else_and_elif() {
            let xml = table(&[
                "{% if n == 1 %}",
                "One row",
                "{% elif n == 2 %}",
                "Two row",
                "{% else %}",
                "Else row",
                "{% endif %}",
            ]);
            for (n, expected) in [(1, "One row"), (2, "Two row"), (3, "Else row")] {
                let out = substitute(&xml, &vars([("n", n.into())]));
                assert_eq!(texts(&out), [expected]);
                assert_eq!(count(&out, "tr"), 1);
            }
        }

        #[test]
        fn markers_in_different_containers_are_left_alone() {
            let xml = wrap(&format!(
                "<w:p><w:r><w:t>{{% if enabled %}}</w:t></w:r></w:p><w:p><w:r><w:t>body</w:t></w:r></w:p><w:tbl>{}</w:tbl>",
                row("{% endif %}")
            ));
            let expected = ["{% if enabled %}", "body", "{% endif %}"];
            assert_eq!(texts(&substitute(&xml, &flag(true))), expected);
            assert_eq!(texts(&substitute(&xml, &flag(false))), expected);
        }

        #[test]
        fn whitespace_between_removed_siblings_goes_with_them() {
            let xml = wrap(
                "\n<w:p><w:r><w:t>{% if enabled %}</w:t></w:r></w:p>\n<w:p><w:r><w:t>body</w:t></w:r></w:p>\n<w:p><w:r><w:t>{% endif %}</w:t></w:r></w:p>\n",
            );
            let out = String::from_utf8(substitute(&xml, &flag(false))).unwrap();
            assert!(out.contains("<w:body>\n</w:body>"), "{out}");
        }
    }
}
