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

`{{ if [ key ]; then }} ... {{ fi }}` paragraph pairs mark a conditional section
using bash `test`-style syntax. The enclosed content (or the enclosing table rows,
if the markers are each the sole content of their row) is kept, with the markers
stripped, when `variables[key]` is truthy, and removed entirely otherwise.

```
{{ if [ order.items == 2 ]; then }}
... content shown only for two items ...
{{ fi }}
```

`{{ if [ key OP value ]; then }}` compares the stringified variable against
`value` using `==`/`!=`, or numerically using `-eq`/`-ne`/`-gt`/`-ge`/`-lt`/`-le`
(e.g. `{{ if [ order.items -ge 2 ]; then }}`).

Multiple `[ ... ]` tests may be combined in one marker with `&&` or `||` (not
both), e.g. `{{ if [ a -eq 2 ] && [ b == express ]; then }}`.

Any number of `{{ elif [ ... ]; then }}` branches and an optional trailing
`{{ else }}` branch may follow; the first branch whose condition holds is kept,
falling back to `{{ else }}` if none do.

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
