# Agent Guidelines for docx-substitute

`docx-substitute` fills `{{key}}` tokens and `{% if %}`/`{% elif %}`/`{% else %}`/`{% endif %}` conditional
sections in `.docx` templates. It is a Rust library with three front-ends over one core:

- the Rust crate (`docx_substitute`, `src/`), the only place behavior is implemented;
- Python bindings (`src/python.rs`, feature `python`, built with maturin into an `abi3` wheel; the Python
  package lives in `python/docx_substitute/`);
- a WebAssembly build (`src/wasm.rs`, feature `wasm`) plus a pure-Python Pyodide shim (`pyodide/`) for
  browsers.

It is a general-purpose library for anyone with a Word template. Nothing in it may be specific to one
organization, product or network.

## Core Principle

Write clear, correct, idiomatic Rust. Prioritize clarity and maintainability over cleverness: other
code depends on this, so predictable, well-tested behavior matters more than micro-optimization. Behavior
must be identical across the Rust, Python and Pyodide front-ends.

## Generic Examples and Test Data

This is a hard rule. Docs, doc comments, doctests, test fixtures, commit messages, PR text and changelogs
must use neutral, invented data (orders, customers, invoices, `Acme Ltd`, `order.id`, `1042`).

- Never use real hostnames, site or customer identifiers, internal product or project names, employer or
  client names, real people, or any scenario lifted from a real deployment, even "just as an example".
- Don't name template variables or branches after a specific domain or deployment. Keep keys generic
  (`order.items`, `customer.name`, `shipping == express`).
- Anything published (crates.io, PyPI, GitHub releases, wheels, sdists) is permanent, so check before
  merging, not after. Grep your diff for identifiers that came from a real project.

## Code Style and Formatting

- Use `rustfmt` (`rustfmt.toml`, `max_width = 120`). Python is formatted and linted with `ruff`
  (`line-length = 120`, config in `pyproject.toml`).
- Use meaningful, descriptive names. `snake_case` for functions/variables/modules, `PascalCase` for
  types/traits, `SCREAMING_SNAKE_CASE` for constants.
- Follow idiomatic Rust and the Rust API Guidelines.
- No emoji or unicode that emulates emoji, except in a test that specifically exercises multibyte handling.
- Avoid comments that restate the next line. A comment explains *why* when the code can't, in one short
  line.

## Documentation

- Public items get `///` doc comments (`//!` for modules): purpose, non-obvious parameters and return
  value. Most items need one to three lines, not full `# Arguments`/`# Returns` sections. Match the style
  in `src/substitute.rs` and `src/word_document.rs`.
- Third-person summaries ("Returns ..."), prose wrapped near 100 columns, intra-doc links for crate items.
  Put `# Examples` doctests on public entry points, not every item, and keep them compiling (`no_run` when
  they touch the file system).
- Keep `README.md` and `python/docx_substitute/docx_substitute.pyi` in step with the public API. Stale
  docs are worse than none.

## Error Handling

- Use `Option<T>` for "didn't match" cases and the crate's `Error`/`Result` (`src/error.rs`, `thiserror`)
  for real I/O or archive failures.
- Malformed input is data, not a bug: `substitute` returns non-UTF-8 or non-well-formed XML unchanged
  rather than failing. Preserve that contract.
- Never `.unwrap()` on anything derived from caller-supplied input. `.unwrap()` is fine on a
  compile-time-constant invariant (a hardcoded `Regex::new`); prefer `.expect("why this can't fail")` in
  new code.
- No panics from untrusted documents: bound recursion and nesting (see `MAX_DEPTH` in `src/dom.rs`), and
  never expand entities or resolve external resources. DOCTYPE declarations are rejected on purpose.

## Function and Type Design

- Keep functions focused on one responsibility, return early, and prefer borrowing (`&T`, `&str`) over
  ownership when ownership isn't needed.
- Prefer iterator adapters where at least as clear as a loop.
- Derive `Debug`, `Clone` and `PartialEq` where appropriate.
- Untouched markup must round-trip unchanged (start tags, namespaces, attribute order and text are kept
  verbatim in `src/dom.rs`). Don't introduce serialization that reformats parts of the document that a
  substitution didn't change.
- Front-end code (`python.rs`, `wasm.rs`, `pyodide/`) only converts types and maps errors. Any change to
  behavior belongs in the core, and a core change that affects the API must be mirrored in all three
  front-ends and the `.pyi` stub.

## Testing

- Unit tests: inline `#[cfg(test)] mod tests` next to the code, including everything that needs private
  helpers. Most tests live in `src/substitute.rs` and `src/word_document.rs`.
- Python tests in `tests/` run against the built extension (`maturin develop`) and check the Python-visible
  contract: path handling, exception types, mapping inputs, and Python truthiness/stringification.
- New behavior needs a test with a realistic (but invented) Word XML snippet, including Word's run
  splitting, not only a one-line happy path. Cover the failure path too (malformed XML, missing keys).
- If you change substitution logic, compare output against a real template where you can: canonicalize both
  documents' XML and diff.
- Don't commit commented-out or skipped tests.

## Imports and Dependencies

- No wildcard imports except `use super::*;` in test modules and `wasm_bindgen`/`pyo3` preludes.
- Keep dependencies minimal and justify new ones in the PR. Each crate needs a version constraint in
  `Cargo.toml`. Default-feature bloat matters here (`zip` is built with `default-features = false`), as
  does anything that would break the `wasm32-unknown-unknown` build.
- PyO3 and wasm-bindgen code stays behind the `python` and `wasm` features. A plain `cargo build` must not
  need Python.

## Version Control and Releases

- Clear commit messages that explain *why*. Never commit commented-out code, debug `println!`/`dbg!`
  calls, or credentials.
- Use conventional commit prefixes (`feat:`, `fix:`, `feat!:` or a `BREAKING CHANGE:` footer, plus
  `docs:`/`ci:`/`test:`/`chore:`). release-plz reads them to choose the next version and write the
  changelog, so the prefix must match the change.
- Work on a branch named for the change (`feat/`, `fix/`, `refactor/`, `ci/`, ...) and open a PR. One
  logical change per branch.
- Don't bump `version` in `Cargo.toml`, edit `CHANGELOG.md`, or create tags by hand. release-plz opens a
  release PR on `main`; merging it tags `vX.Y.Z`, publishes to crates.io, creates the GitHub release and
  dispatches `publish-pypi.yml`, which uploads wheels and the sdist to PyPI and attaches the Pyodide bundle.
- Publishing uses Trusted Publishing (GitHub environments `release` and `pypi`). Never add API tokens,
  secrets or `cargo login` tokens to the repo, workflows, commands or chat.
- Workflow filenames (`release-plz.yml`, `publish-pypi.yml`) and environment names are registered with
  crates.io and PyPI. Don't rename them without updating those registrations.

## Before Committing

- [ ] `cargo fmt --check` passes
- [ ] `cargo clippy --all-targets --features python -- -D warnings` passes
- [ ] `cargo clippy --lib --features wasm --target wasm32-unknown-unknown -- -D warnings` passes
- [ ] `cargo test` passes
- [ ] `maturin develop --extras dev`, then `ruff check .`, `ruff format --check .` and `pytest` pass
- [ ] `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --features python` passes (not run by CI)
- [ ] New public items have doc comments, and `README.md` and the `.pyi` stub match the API
- [ ] All examples, fixtures and messages use generic data (see above)
- [ ] No commented-out code, debug prints or credentials
- [ ] Commit messages use a conventional prefix matching the change

The first five items are what `.github/workflows/ci.yml` runs. Plain `cargo clippy` without
`--features python` skips the bindings, so keep the flags.
