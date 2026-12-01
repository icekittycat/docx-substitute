# docx-substitute

[![Python Version](https://img.shields.io/badge/python-3.10+-blue)](https://www.python.org/downloads/)

Token substitution and `if`/`elif`/`else` conditional sections for `.docx` templates.

Written in Rust, with Python bindings (a single `abi3` wheel per platform covers every Python 3.10+).
It works on the parsed XML tree rather than regex on raw XML text, so it is immune to Word's
run-splitting behaviour (spell-checker splits, `proofErr` elements, rsid noise, etc.).

## Usage

### Python

```python
from docx_substitute import WordTemplate

template = WordTemplate("Template.docx")
doc = template.open()
doc.add_document_variables({"order.id": "1042", "customer.name": "Acme Ltd"})
doc.save("output/report.docx")
```

`substitute(xml_bytes, variables)` is also exported for working on a single Word XML part.
Errors: `InvalidDocumentError` (a `ValueError`) for files that are not zip archives,
`FileNotFoundError` for a missing template.

### Rust

```rust
use docx_substitute::{Value, Variables, WordTemplate};

let mut doc = WordTemplate::new("Template.docx")?.open()?;
let variables: Variables = [("order.id".to_owned(), Value::from("1042"))].into();
doc.add_document_variables(&variables);
doc.save("output/report.docx")?;
```

The Python bindings are behind the `python` cargo feature and are not compiled by default.

### Pyodide / browser

PyO3 wheels cannot load in Pyodide, so each release also ships `docx_substitute-pyodide-X.Y.Z.zip`:
the `wasm32-unknown-unknown` build (`--features wasm`, bound with `wasm-bindgen --target web`) plus a
pure-Python `docx_substitute` package with the same API. The host page registers the wasm module
before importing it:

```js
const wasm = await import("./docx_substitute.js");
await wasm.default("./docx_substitute_bg.wasm");
pyodide.registerJsModule("docx_substitute_wasm", wasm);
```

## Placeholders

Insert `{{dot.separated.key}}` tokens anywhere in the document body, headers, or
footers. Tokens with no matching key are left unchanged. Multiline values are
expanded into `<w:br/>` line breaks.

## Conditional sections

`{% if cond %} ... {% endif %}` marks a conditional section. Each directive must be the only content
of its paragraph (or of its table row, in which case the whole row is the marker). The content in
between is kept, with the directives stripped, when `cond` holds, and removed otherwise.

```
{% if order.items == 2 and shipping == "express" %}
... shown for two-item express orders ...
{% elif order.items > 2 %}
... shown for larger orders ...
{% else %}
... shown otherwise ...
{% endif %}
```

Any number of `{% elif %}` branches and an optional trailing `{% else %}` may follow; the first branch
whose condition holds is kept. Blocks can be nested.

A condition is a small Jinja-like expression over the same flat dotted keys used by `{{key}}`:

| Form | Meaning |
|------|---------|
| `key` | the value is truthy (a missing key is falsy) |
| `key == 2`, `key != 2` | numeric comparison against a number literal |
| `key == "express"`, `key != "express"` | text comparison against a quoted string (`'...'` also works) |
| `<`, `<=`, `>`, `>=` | numeric ordering; false if either side isn't a number |
| `and`, `or`, `not`, `( )` | combine conditions; `and` binds tighter than `or` |
| `true`, `false` | boolean literals |

A missing key is undefined: `==` with it is false and `!=` with it is true. Curly quotes from Word's
autocorrect are accepted around strings. If an expression doesn't parse, its directive is left in the
document unchanged so the mistake is visible.

Inline conditions inside a paragraph are not supported yet.

## Development

```bash
cargo test                      # Rust unit tests

python3 -m venv .venv
source .venv/bin/activate
pip install maturin
maturin develop --release --extras dev
pytest                          # Python-level tests against the built extension
```

## Releasing

Releases are automated with [release-plz](https://release-plz.dev). Use conventional commit messages
(`feat:`, `fix:`, ...) on `main`; the Release workflow keeps a release PR open that bumps `Cargo.toml`
and the changelog. Merging it tags `vX.Y.Z`, publishes the crate to crates.io and creates the GitHub release,
then dispatches `publish-pypi.yml`, which builds wheels for Linux (x86_64, aarch64), macOS (x86_64, arm64)
and Windows plus an sdist, uploads them to PyPI, and attaches them and the Pyodide bundle to the release.

No tokens are stored. One-time setup:

- GitHub environments `release` and `pypi`, and *Settings -> Actions -> General -> Allow GitHub Actions to
  create and approve pull requests*.
- crates.io Trusted Publisher for `docx_substitute`: repository `icekittycat/docx-substitute`, workflow
  `release-plz.yml`, environment `release`.
- PyPI Trusted Publisher for `docx-substitute`: repository `icekittycat/docx-substitute`, workflow
  `publish-pypi.yml`, environment `pypi`.
