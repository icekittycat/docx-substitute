//! Minimal arena-backed XML tree used to edit Word XML parts.
//!
//! Start tags, comments and processing instructions are kept verbatim and text is kept in its
//! escaped form, so untouched markup round-trips byte-for-byte (including namespace declarations
//! and attribute order). Entities are never expanded beyond the five predefined ones and numeric
//! character references, and DOCTYPE declarations are rejected.

use quick_xml::Reader;
use quick_xml::escape::unescape;
use quick_xml::events::Event;

pub(crate) const W_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

/// Same nesting limit as libxml2, which also keeps recursion in this module bounded.
const MAX_DEPTH: usize = 256;

pub(crate) type NodeId = usize;

#[derive(Debug, Clone)]
enum Kind {
    Document,
    Element {
        /// Everything between `<` and `>` (or `/>`): qualified name followed by raw attributes.
        start: String,
        name_len: usize,
        in_w: bool,
    },
    /// Escaped character data, ready to be written.
    Text(String),
    /// Comment or processing instruction, including its delimiters.
    Raw(String),
}

#[derive(Debug, Clone)]
struct Node {
    kind: Kind,
    parent: Option<NodeId>,
    children: Vec<NodeId>,
}

#[derive(Debug)]
pub(crate) struct Tree {
    nodes: Vec<Node>,
}

pub(crate) const DOCUMENT: NodeId = 0;

impl Tree {
    /// Parse `xml`, returning `None` if it is not well-formed (or uses a DOCTYPE).
    pub(crate) fn parse(xml: &str) -> Option<Tree> {
        let mut tree = Tree {
            nodes: vec![Node {
                kind: Kind::Document,
                parent: None,
                children: Vec::new(),
            }],
        };
        let mut reader = Reader::from_str(xml);
        let mut open: Vec<NodeId> = Vec::new();
        let mut scopes: Vec<Vec<(String, String)>> = Vec::new();
        let mut root_seen = false;

        loop {
            let current = open.last().copied().unwrap_or(DOCUMENT);
            match reader.read_event().ok()? {
                Event::Eof => break,
                Event::Decl(_) => {}
                Event::DocType(_) => return None,
                Event::Start(e) => {
                    if open.is_empty() && std::mem::replace(&mut root_seen, true) {
                        return None;
                    }
                    if open.len() >= MAX_DEPTH {
                        return None;
                    }
                    let (id, scope) = tree.parse_element(current, &e, &scopes)?;
                    scopes.push(scope);
                    open.push(id);
                }
                Event::Empty(e) => {
                    if open.is_empty() && std::mem::replace(&mut root_seen, true) {
                        return None;
                    }
                    tree.parse_element(current, &e, &scopes)?;
                }
                Event::End(_) => {
                    open.pop()?;
                    scopes.pop();
                }
                Event::Text(t) => {
                    if open.is_empty() {
                        if !t.trim().is_empty() {
                            return None;
                        }
                    } else {
                        tree.push_text(current, &t);
                    }
                }
                Event::GeneralRef(r) => {
                    if open.is_empty() {
                        return None;
                    }
                    let reference = format!("&{};", &*r);
                    unescape(&reference).ok()?;
                    tree.push_text(current, &reference);
                }
                Event::CData(c) => {
                    if open.is_empty() {
                        return None;
                    }
                    tree.push_text(current, &escape_text(&c));
                }
                Event::Comment(c) => {
                    tree.push_node(current, Kind::Raw(format!("<!--{}-->", &*c)));
                }
                Event::PI(p) => {
                    tree.push_node(current, Kind::Raw(format!("<?{}?>", &*p)));
                }
            }
        }

        (open.is_empty() && root_seen).then_some(tree)
    }

    fn parse_element(
        &mut self,
        parent: NodeId,
        e: &quick_xml::events::BytesStart<'_>,
        scopes: &[Vec<(String, String)>],
    ) -> Option<(NodeId, Vec<(String, String)>)> {
        let mut scope = Vec::new();
        for attr in e.attributes() {
            let attr = attr.ok()?;
            let key: &str = attr.key.as_ref();
            let prefix = if key == "xmlns" {
                Some("")
            } else {
                key.strip_prefix("xmlns:")
            };
            if let Some(prefix) = prefix {
                let uri = unescape(&attr.value).ok()?.into_owned();
                scope.push((prefix.to_owned(), uri));
            }
        }

        let name = e.name().0;
        let prefix = name.split_once(':').map_or("", |(p, _)| p);
        let uri = std::iter::once(&scope)
            .chain(scopes.iter().rev())
            .find_map(|decls| decls.iter().rev().find(|(p, _)| p == prefix))
            .map(|(_, uri)| uri.as_str());

        let id = self.push_node(
            parent,
            Kind::Element {
                start: (**e).to_owned(),
                name_len: name.len(),
                in_w: uri == Some(W_NS),
            },
        );
        Some((id, scope))
    }

    fn push_node(&mut self, parent: NodeId, kind: Kind) -> NodeId {
        let id = self.nodes.len();
        self.nodes.push(Node {
            kind,
            parent: Some(parent),
            children: Vec::new(),
        });
        self.nodes[parent].children.push(id);
        id
    }

    /// Append escaped text, merging with a preceding text node.
    fn push_text(&mut self, parent: NodeId, escaped: &str) {
        if let Some(&last) = self.nodes[parent].children.last()
            && let Kind::Text(existing) = &mut self.nodes[last].kind
        {
            existing.push_str(escaped);
            return;
        }
        self.push_node(parent, Kind::Text(escaped.to_owned()));
    }

    pub(crate) fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.nodes[id].parent
    }

    /// Whether `id` is a Word-namespace element with the given local name.
    pub(crate) fn is_w(&self, id: NodeId, local: &str) -> bool {
        match &self.nodes[id].kind {
            Kind::Element { in_w: true, .. } => self.local_name(id) == Some(local),
            _ => false,
        }
    }

    fn local_name(&self, id: NodeId) -> Option<&str> {
        match &self.nodes[id].kind {
            Kind::Element { start, name_len, .. } => {
                let name = &start[..*name_len];
                Some(name.split_once(':').map_or(name, |(_, local)| local))
            }
            _ => None,
        }
    }

    /// Namespace prefix of an element including the trailing colon (empty for the default namespace).
    pub(crate) fn prefix_with_colon(&self, id: NodeId) -> String {
        match &self.nodes[id].kind {
            Kind::Element { start, name_len, .. } => {
                let name = &start[..*name_len];
                name.split_once(':').map_or(String::new(), |(p, _)| format!("{p}:"))
            }
            _ => String::new(),
        }
    }

    /// All descendants (excluding `id`) matching a Word-namespace local name, in document order.
    pub(crate) fn descendants_w(&self, id: NodeId, local: &str) -> Vec<NodeId> {
        let mut found = Vec::new();
        self.collect_w(id, local, &mut found);
        found
    }

    fn collect_w(&self, id: NodeId, local: &str, found: &mut Vec<NodeId>) {
        for &child in &self.nodes[id].children {
            if self.is_w(child, local) {
                found.push(child);
            }
            self.collect_w(child, local, found);
        }
    }

    /// Direct children matching a Word-namespace local name.
    pub(crate) fn children_w(&self, id: NodeId, local: &str) -> Vec<NodeId> {
        self.nodes[id]
            .children
            .iter()
            .copied()
            .filter(|&c| self.is_w(c, local))
            .collect()
    }

    pub(crate) fn child_w(&self, id: NodeId, local: &str) -> Option<NodeId> {
        self.nodes[id].children.iter().copied().find(|&c| self.is_w(c, local))
    }

    /// Children that are elements, comments or processing instructions (everything but text).
    pub(crate) fn node_children(&self, id: NodeId) -> Vec<NodeId> {
        self.nodes[id]
            .children
            .iter()
            .copied()
            .filter(|&c| !matches!(self.nodes[c].kind, Kind::Text(_)))
            .collect()
    }

    /// Unescaped text directly inside `id`, up to its first child element.
    pub(crate) fn text_of(&self, id: NodeId) -> String {
        match self.nodes[id].children.first().map(|&c| &self.nodes[c].kind) {
            Some(Kind::Text(raw)) => unescape(raw).map_or_else(|_| raw.clone(), std::borrow::Cow::into_owned),
            _ => String::new(),
        }
    }

    /// Whether `id` is still reachable from the document node.
    pub(crate) fn is_attached(&self, mut id: NodeId) -> bool {
        while let Some(parent) = self.nodes[id].parent {
            id = parent;
        }
        id == DOCUMENT
    }

    /// Detach an element together with the text that follows it (its "tail").
    pub(crate) fn detach_with_tail(&mut self, id: NodeId) {
        let Some(parent) = self.nodes[id].parent else {
            return;
        };
        let siblings = &self.nodes[parent].children;
        let Some(pos) = siblings.iter().position(|&c| c == id) else {
            return;
        };
        let mut removed = vec![id];
        if let Some(&next) = siblings.get(pos + 1)
            && matches!(self.nodes[next].kind, Kind::Text(_))
        {
            removed.push(next);
        }
        self.nodes[parent].children.retain(|c| !removed.contains(c));
        for r in removed {
            self.nodes[r].parent = None;
        }
    }

    /// Create a detached element from a raw start tag (`name` plus optional attributes).
    pub(crate) fn new_element(&mut self, start: String, name_len: usize, in_w: bool) -> NodeId {
        self.nodes.push(Node {
            kind: Kind::Element { start, name_len, in_w },
            parent: None,
            children: Vec::new(),
        });
        self.nodes.len() - 1
    }

    pub(crate) fn append_text(&mut self, parent: NodeId, text: &str) {
        let escaped = escape_text(text);
        if !escaped.is_empty() {
            self.push_text(parent, &escaped);
        }
    }

    pub(crate) fn append_child(&mut self, parent: NodeId, child: NodeId) {
        self.nodes[child].parent = Some(parent);
        self.nodes[parent].children.push(child);
    }

    /// Deep-copy a subtree, returning the detached copy's root.
    pub(crate) fn deep_clone(&mut self, id: NodeId) -> NodeId {
        let node = self.nodes[id].clone();
        let copy = self.nodes.len();
        self.nodes.push(Node {
            kind: node.kind,
            parent: None,
            children: Vec::new(),
        });
        for child in node.children {
            let child_copy = self.deep_clone(child);
            self.append_child(copy, child_copy);
        }
        copy
    }

    /// Serialize the tree as a standalone UTF-8 XML document.
    pub(crate) fn serialize(&self) -> String {
        let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n");
        for &child in &self.nodes[DOCUMENT].children {
            self.write_node(child, &mut out);
        }
        out
    }

    fn write_node(&self, id: NodeId, out: &mut String) {
        let node = &self.nodes[id];
        match &node.kind {
            Kind::Document => {}
            Kind::Text(escaped) | Kind::Raw(escaped) => out.push_str(escaped),
            Kind::Element { start, name_len, .. } => {
                out.push('<');
                out.push_str(start);
                if node.children.is_empty() {
                    out.push_str("/>");
                    return;
                }
                out.push('>');
                for &child in &node.children {
                    self.write_node(child, out);
                }
                out.push_str("</");
                out.push_str(&start[..*name_len]);
                out.push('>');
            }
        }
    }
}

fn is_xml_char(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | '\u{20}'..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..='\u{10FFFF}')
}

/// Escape character data for element content, dropping characters XML 1.0 forbids.
pub(crate) fn escape_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().filter(|&c| is_xml_char(c)) {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\r' => out.push_str("&#13;"),
            _ => out.push(c),
        }
    }
    out
}
