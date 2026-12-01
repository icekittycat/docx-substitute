//! Condition expressions for `{% if %}` / `{% elif %}` directives.
//!
//! The grammar is a small Jinja-like subset, kept separate from how directives are placed in a
//! document so it can also drive inline conditions later:
//!
//! ```text
//! expr    := or
//! or      := and ("or" and)*
//! and     := not ("and" not)*
//! not     := "not" not | cmp
//! cmp     := primary (("==" | "!=" | "<" | "<=" | ">" | ">=") primary)?
//! primary := "(" expr ")" | key | number | string | "true" | "false"
//! ```
//!
//! Keys are dotted names looked up as-is in the flat variable table. A number literal compares
//! numerically, a quoted string compares as text, and a bare key is a truthiness test. A missing
//! key is undefined: it is falsy, `==` with it is false and `!=` with it is true. Curly quotes are
//! accepted for strings because Word's autocorrect produces them.

use crate::substitute::{Value, Variables, parse_number};

/// Bounds recursion on untrusted input (nested parentheses or `not`).
const MAX_DEPTH: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq)]
enum CmpOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Key(String),
    Str(String),
    Num(f64),
    Bool(bool),
    Cmp(CmpOp),
    And,
    Or,
    Not,
    LParen,
    RParen,
}

#[derive(Debug, Clone, PartialEq)]
enum Operand {
    Key(String),
    Str(String),
    Num(f64),
    Bool(bool),
}

#[derive(Debug, Clone, PartialEq)]
enum Node {
    Or(Box<Node>, Box<Node>),
    And(Box<Node>, Box<Node>),
    Not(Box<Node>),
    Cmp(Operand, CmpOp, Operand),
    Truthy(Operand),
}

/// A parsed condition, ready to evaluate against any number of variable tables.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Expr(Node);

impl Expr {
    /// Parses `source`, returning `None` if it is not a valid expression.
    pub(crate) fn parse(source: &str) -> Option<Expr> {
        let mut parser = Parser {
            tokens: tokenize(source)?,
            pos: 0,
        };
        let node = parser.expr(0)?;
        (parser.pos == parser.tokens.len()).then_some(Expr(node))
    }

    pub(crate) fn evaluate(&self, variables: &Variables) -> bool {
        eval(&self.0, variables)
    }
}

fn is_key_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

fn is_key_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '.'
}

/// The closing characters that match an opening quote, treating curly quotes like straight ones.
fn closing_quotes(open: char) -> Option<&'static [char]> {
    match open {
        '"' | '\u{201c}' | '\u{201d}' => Some(&['"', '\u{201c}', '\u{201d}']),
        '\'' | '\u{2018}' | '\u{2019}' => Some(&['\'', '\u{2018}', '\u{2019}']),
        _ => None,
    }
}

fn tokenize(source: &str) -> Option<Vec<Token>> {
    let chars: Vec<char> = source.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();

        if c.is_whitespace() {
            i += 1;
        } else if c == '(' || c == ')' {
            tokens.push(if c == '(' { Token::LParen } else { Token::RParen });
            i += 1;
        } else if let Some(closers) = closing_quotes(c) {
            let end = chars[i + 1..].iter().position(|q| closers.contains(q))? + i + 1;
            tokens.push(Token::Str(chars[i + 1..end].iter().collect()));
            i = end + 1;
        } else if c.is_ascii_digit() || (c == '-' && next.is_some_and(|n| n.is_ascii_digit())) {
            let start = i;
            i += 1;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            let literal: String = chars[start..i].iter().collect();
            tokens.push(Token::Num(literal.parse().ok()?));
        } else if c == '=' && next == Some('=') {
            tokens.push(Token::Cmp(CmpOp::Eq));
            i += 2;
        } else if c == '!' && next == Some('=') {
            tokens.push(Token::Cmp(CmpOp::Ne));
            i += 2;
        } else if c == '<' || c == '>' {
            let or_equal = next == Some('=');
            tokens.push(Token::Cmp(match (c, or_equal) {
                ('<', false) => CmpOp::Lt,
                ('<', true) => CmpOp::Le,
                (_, false) => CmpOp::Gt,
                (_, true) => CmpOp::Ge,
            }));
            i += if or_equal { 2 } else { 1 };
        } else if is_key_start(c) {
            let start = i;
            while i < chars.len() && is_key_char(chars[i]) {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            tokens.push(match word.as_str() {
                "and" => Token::And,
                "or" => Token::Or,
                "not" => Token::Not,
                "true" | "True" => Token::Bool(true),
                "false" | "False" => Token::Bool(false),
                _ => Token::Key(word),
            });
        } else {
            return None;
        }
    }

    Some(tokens)
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn eat(&mut self, token: &Token) -> bool {
        let found = self.peek() == Some(token);
        if found {
            self.pos += 1;
        }
        found
    }

    fn expr(&mut self, depth: usize) -> Option<Node> {
        if depth > MAX_DEPTH {
            return None;
        }
        let mut node = self.and(depth)?;
        while self.eat(&Token::Or) {
            node = Node::Or(Box::new(node), Box::new(self.and(depth)?));
        }
        Some(node)
    }

    fn and(&mut self, depth: usize) -> Option<Node> {
        let mut node = self.not(depth)?;
        while self.eat(&Token::And) {
            node = Node::And(Box::new(node), Box::new(self.not(depth)?));
        }
        Some(node)
    }

    fn not(&mut self, depth: usize) -> Option<Node> {
        if depth > MAX_DEPTH {
            return None;
        }
        if self.eat(&Token::Not) {
            return Some(Node::Not(Box::new(self.not(depth + 1)?)));
        }
        if self.eat(&Token::LParen) {
            let inner = self.expr(depth + 1)?;
            return self.eat(&Token::RParen).then_some(inner);
        }

        let left = self.operand()?;
        if let Some(&Token::Cmp(op)) = self.peek() {
            self.pos += 1;
            return Some(Node::Cmp(left, op, self.operand()?));
        }
        Some(Node::Truthy(left))
    }

    fn operand(&mut self) -> Option<Operand> {
        let operand = match self.peek()? {
            Token::Key(k) => Operand::Key(k.clone()),
            Token::Str(s) => Operand::Str(s.clone()),
            Token::Num(n) => Operand::Num(*n),
            Token::Bool(b) => Operand::Bool(*b),
            _ => return None,
        };
        self.pos += 1;
        Some(operand)
    }
}

/// An operand with variables looked up.
enum Resolved<'a> {
    Undefined,
    Var(&'a Value),
    Str(&'a str),
    Num(f64),
    Bool(bool),
}

fn resolve<'a>(operand: &'a Operand, variables: &'a Variables) -> Resolved<'a> {
    match operand {
        Operand::Key(k) => variables.get(k).map_or(Resolved::Undefined, Resolved::Var),
        Operand::Str(s) => Resolved::Str(s),
        Operand::Num(n) => Resolved::Num(*n),
        Operand::Bool(b) => Resolved::Bool(*b),
    }
}

impl Resolved<'_> {
    fn truthy(&self) -> bool {
        match self {
            Resolved::Undefined => false,
            Resolved::Var(v) => v.truthy,
            Resolved::Str(s) => !s.is_empty(),
            Resolved::Num(n) => *n != 0.0,
            Resolved::Bool(b) => *b,
        }
    }

    /// The value as a number for ordering comparisons; string literals are parsed leniently.
    fn number(&self) -> Option<f64> {
        match self {
            Resolved::Var(v) => v.number,
            Resolved::Str(s) => parse_number(s),
            Resolved::Num(n) => Some(*n),
            Resolved::Undefined | Resolved::Bool(_) => None,
        }
    }

    fn text(&self) -> Option<&str> {
        match self {
            Resolved::Var(v) => Some(v.text.as_str()),
            Resolved::Str(s) => Some(*s),
            _ => None,
        }
    }
}

fn equals(left: &Resolved<'_>, right: &Resolved<'_>) -> bool {
    use Resolved::{Bool, Num, Undefined, Var};

    match (left, right) {
        (Undefined, _) | (_, Undefined) => false,
        (Num(a), Num(b)) => a == b,
        (Num(n), Var(v)) | (Var(v), Num(n)) => v.number == Some(*n),
        (Num(_), _) | (_, Num(_)) => false,
        (Bool(b), other) | (other, Bool(b)) => other.truthy() == *b,
        _ => left.text() == right.text(),
    }
}

fn compare(left: &Resolved<'_>, op: CmpOp, right: &Resolved<'_>) -> bool {
    match op {
        CmpOp::Eq => return equals(left, right),
        CmpOp::Ne => return !equals(left, right),
        _ => {}
    }
    let (Some(a), Some(b)) = (left.number(), right.number()) else {
        return false;
    };
    match op {
        CmpOp::Lt => a < b,
        CmpOp::Le => a <= b,
        CmpOp::Gt => a > b,
        _ => a >= b,
    }
}

fn eval(node: &Node, variables: &Variables) -> bool {
    match node {
        Node::Or(a, b) => eval(a, variables) || eval(b, variables),
        Node::And(a, b) => eval(a, variables) && eval(b, variables),
        Node::Not(inner) => !eval(inner, variables),
        Node::Truthy(operand) => resolve(operand, variables).truthy(),
        Node::Cmp(left, op, right) => compare(&resolve(left, variables), *op, &resolve(right, variables)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars<const N: usize>(entries: [(&str, Value); N]) -> Variables {
        entries.into_iter().map(|(k, v)| (k.to_owned(), v)).collect()
    }

    fn holds(source: &str, variables: &Variables) -> bool {
        Expr::parse(source)
            .unwrap_or_else(|| panic!("{source} should parse"))
            .evaluate(variables)
    }

    #[test]
    fn bare_key_tests_truthiness() {
        let v = vars([
            ("on", true.into()),
            ("off", false.into()),
            ("empty", "".into()),
            ("name", "x".into()),
        ]);
        assert!(holds("on", &v));
        assert!(!holds("off", &v));
        assert!(!holds("empty", &v));
        assert!(holds("name", &v));
        assert!(!holds("missing", &v));
        assert!(holds("not missing", &v));
    }

    #[test]
    fn number_literal_compares_numerically_and_string_literal_as_text() {
        let v = vars([("n", 2.into()), ("s", "2".into()), ("word", "express".into())]);
        assert!(holds("n == 2", &v));
        assert!(holds("s == 2", &v));
        assert!(holds("s == \"2\"", &v));
        assert!(!holds("n == \"3\"", &v));
        assert!(holds("word == \"express\"", &v));
        assert!(holds("word == 'express'", &v));
        assert!(holds("word != \"standard\"", &v));
        assert!(!holds("word == 2", &v));
    }

    #[test]
    fn string_and_number_literals_never_equal_each_other() {
        assert!(!holds("\"2\" == 2", &Variables::new()));
        assert!(holds("2 == 2", &Variables::new()));
    }

    #[test]
    fn ordering_operators() {
        let v = vars([("n", 90.into()), ("text", "abc".into())]);
        assert!(holds("n >= 90", &v));
        assert!(holds("n > 89", &v));
        assert!(!holds("n > 90", &v));
        assert!(holds("n <= 90", &v));
        assert!(holds("n < 91", &v));
        assert!(holds("n < 100.5", &v));
        assert!(holds("n > -1", &v));
        assert!(!holds("text > 1", &v));
        assert!(!holds("missing >= 0", &v));
    }

    #[test]
    fn undefined_is_not_equal_to_anything() {
        let v = Variables::new();
        assert!(!holds("missing == 1", &v));
        assert!(!holds("missing == \"None\"", &v));
        assert!(holds("missing != 1", &v));
    }

    #[test]
    fn boolean_literals_compare_truthiness() {
        let v = vars([("flag", true.into())]);
        assert!(holds("flag == true", &v));
        assert!(holds("flag == True", &v));
        assert!(!holds("flag == false", &v));
        assert!(holds("flag != false", &v));
    }

    #[test]
    fn and_binds_tighter_than_or_and_parentheses_override() {
        let v = vars([("a", 1.into()), ("b", 0.into()), ("c", 1.into())]);
        assert!(holds("a or b and not c", &v));
        assert!(!holds("(a or b) and not c", &v));
        assert!(holds("not (a and b)", &v));
        assert!(holds("a and c", &v));
        assert!(!holds("a and b", &v));
    }

    #[test]
    fn curly_quotes_from_word_autocorrect_are_accepted() {
        let v = vars([("site", "express".into()), ("note", "it's".into())]);
        assert!(holds("site == \u{201c}express\u{201d}", &v));
        assert!(holds("site == \u{2018}express\u{2019}", &v));
        assert!(holds("note == \"it's\"", &v));
    }

    #[test]
    fn dotted_unicode_and_digit_keys_are_single_lookups() {
        let v = vars([("order.items", 2.into()), ("naïve.k1", "v".into())]);
        assert!(holds("order.items == 2", &v));
        assert!(holds("naïve.k1 == 'v'", &v));
    }

    #[test]
    fn invalid_expressions_do_not_parse() {
        for source in [
            "",
            "a ==",
            "== 1",
            "a = 1",
            "a & b",
            "a && b",
            "(a",
            "a)",
            "a b",
            "not",
            "a == == b",
            "\"open",
            "a == 1 == 2",
            "1.2.3 == a",
            "a ! b",
        ] {
            assert!(Expr::parse(source).is_none(), "{source:?} should not parse");
        }
    }

    #[test]
    fn deep_nesting_is_rejected() {
        let nested = format!("{}a{}", "(".repeat(200), ")".repeat(200));
        assert!(Expr::parse(&nested).is_none());
        let nots = format!("{}a", "not ".repeat(200));
        assert!(Expr::parse(&nots).is_none());
        assert!(Expr::parse(&format!("{}a{}", "(".repeat(10), ")".repeat(10))).is_some());
    }
}
