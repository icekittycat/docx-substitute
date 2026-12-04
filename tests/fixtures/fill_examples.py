"""Fill the example templates with design_variables.json so the before/after can be opened in Word.

Usage (after `maturin develop`):

    python tests/fixtures/fill_examples.py [output_dir]

Writes `<name>_filled.docx` to `tests/fixtures/output/` by default (git-ignored).
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

from docx_substitute import WordTemplate

FIXTURES = Path(__file__).parent
NAMES = ("design_report", "design_summary")


def fill(name: str, output_dir: Path, overrides: dict | None = None) -> Path:
    """Fills `<name>_template.docx` and returns the path of the written document."""
    variables = json.loads((FIXTURES / "design_variables.json").read_text(encoding="utf-8"))
    variables.update(overrides or {})
    document = WordTemplate(FIXTURES / f"{name}_template.docx").open()
    document.add_document_variables(variables)
    output_dir.mkdir(parents=True, exist_ok=True)
    destination = output_dir / f"{name}_filled.docx"
    document.save(destination)
    return destination


if __name__ == "__main__":
    target = Path(sys.argv[1]) if len(sys.argv) > 1 else FIXTURES / "output"
    for fixture in NAMES:
        print(fill(fixture, target))
