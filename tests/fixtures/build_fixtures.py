"""Generate the Word fixtures used for system tests and the README screenshots.

Run `python tests/fixtures/build_fixtures.py` to rewrite the .docx files next to this script. The
output is deterministic (fixed zip timestamps, no author metadata) and uses invented data only.
"""

from __future__ import annotations

import zipfile
from pathlib import Path
from xml.sax.saxutils import escape

NS = (
    'xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"'
)
IMAGES = Path(__file__).parent / "images"

NAVY = "16264A"
TEAL = "0FA3A3"
SLATE = "5B6B82"
MIST = "F1F4F9"
INK = "2B3445"
RULE = "D5DCE6"
CODE_BG = "F5F7FA"
CHIP = "FFF1BF"
CHIP_INK = "6B4F00"
GREEN = "1F8A5B"
AMBER = "B7791F"
RED = "B93A3A"

SANS = "Arial"
SERIF = "Georgia"
MONO = "Courier New"


def run(
    text: str,
    *,
    bold: bool = False,
    italic: bool = False,
    size: float | None = None,
    color: str | None = None,
    font: str | None = None,
    caps: bool = False,
    tracking: int | None = None,
    underline: bool = False,
) -> str:
    props = ""
    if font:
        props += f'<w:rFonts w:ascii="{font}" w:hAnsi="{font}" w:cs="{font}"/>'
    if bold:
        props += "<w:b/>"
    if italic:
        props += "<w:i/>"
    if caps:
        props += "<w:caps/>"
    if color:
        props += f'<w:color w:val="{color}"/>'
    if tracking is not None:
        props += f'<w:spacing w:val="{tracking}"/>'
    if size:
        props += f'<w:sz w:val="{int(size * 2)}"/><w:szCs w:val="{int(size * 2)}"/>'
    if underline:
        props += '<w:u w:val="single"/>'
    rpr = f"<w:rPr>{props}</w:rPr>" if props else ""
    return f'<w:r>{rpr}<w:t xml:space="preserve">{escape(text)}</w:t></w:r>'


def para(
    runs: str,
    *,
    align: str | None = None,
    before: int = 0,
    after: int = 0,
    line: int | None = None,
    keep_next: bool = False,
    border_bottom: tuple[str, int] | None = None,
    border_left: tuple[str, int] | None = None,
    shade: str | None = None,
    indent: int | None = None,
) -> str:
    props = ""
    if keep_next:
        props += "<w:keepNext/>"
    borders = ""
    if border_left:
        color, size = border_left
        borders += f'<w:left w:val="single" w:sz="{size}" w:space="8" w:color="{color}"/>'
    if border_bottom:
        color, size = border_bottom
        borders += f'<w:bottom w:val="single" w:sz="{size}" w:space="4" w:color="{color}"/>'
    if borders:
        props += f"<w:pBdr>{borders}</w:pBdr>"
    if shade:
        props += f'<w:shd w:val="clear" w:color="auto" w:fill="{shade}"/>'
    line_attr = f' w:line="{line}" w:lineRule="auto"' if line else ""
    props += f'<w:spacing w:before="{before}" w:after="{after}"{line_attr}/>'
    if indent:
        props += f'<w:ind w:left="{indent}"/>'
    if align:
        props += f'<w:jc w:val="{align}"/>'
    return f"<w:p><w:pPr>{props}</w:pPr>{runs}</w:p>"


def page_break() -> str:
    return '<w:p><w:r><w:br w:type="page"/></w:r></w:p>'


def empty(before: int = 0) -> str:
    return para("", before=before)


def body(text: str) -> str:
    return para(run(text, size=10.5, color=INK), after=140, line=288)


def heading(number: str, text: str) -> str:
    numbering = run(f"{number}  ", bold=True, size=15, color=TEAL, font=SERIF) if number else ""
    return para(
        numbering + run(text, bold=True, size=15, color=NAVY, font=SERIF),
        before=360,
        after=140,
        keep_next=True,
        border_bottom=(RULE, 6),
    )


def subheading(text: str) -> str:
    return para(run(text, bold=True, size=11, color=NAVY), before=200, after=80, keep_next=True)


def directive(text: str) -> str:
    """A conditional directive, styled as a visible chip so the template reads clearly."""
    return para(run(text, size=9, color=CHIP_INK, font=MONO), before=30, after=30, shade=CHIP, indent=100)


def code_block(lines: list[str]) -> str:
    """One shaded paragraph per line so the block reads as a single code panel."""
    out = []
    for i, text in enumerate(lines):
        out.append(
            para(
                run(text, size=8.5, color="233044", font=MONO),
                before=60 if i == 0 else 0,
                after=60 if i == len(lines) - 1 else 0,
                shade=CODE_BG,
                border_left=(TEAL, 18),
                indent=160,
            )
        )
    return "".join(out) + empty()


def multiline_code(token: str) -> str:
    """A single code paragraph whose content is a multi-line token, which becomes line breaks."""
    return (
        para(
            run(token, size=8.5, color="233044", font=MONO),
            before=60,
            after=60,
            shade=CODE_BG,
            border_left=(TEAL, 18),
            indent=160,
        )
        + empty()
    )


def cell(content: str, width: int, *, fill: str | None = None, valign: str = "center", span: int = 1) -> str:
    shd = f'<w:shd w:val="clear" w:color="auto" w:fill="{fill}"/>' if fill else ""
    grid = f'<w:gridSpan w:val="{span}"/>' if span > 1 else ""
    return (
        f'<w:tc><w:tcPr><w:tcW w:w="{width}" w:type="dxa"/>{grid}{shd}<w:vAlign w:val="{valign}"/></w:tcPr>'
        f"{content}</w:tc>"
    )


def row(cells: str, *, height: int | None = None, header: bool = False) -> str:
    props = ""
    if height:
        props += f'<w:trHeight w:val="{height}" w:hRule="atLeast"/>'
    if header:
        props += "<w:tblHeader/>"
    trpr = f"<w:trPr>{props}</w:trPr>" if props else ""
    return f"<w:tr>{trpr}{cells}</w:tr>"


def table(
    rows: str, widths: list[int], *, border: str | None = None, margins: tuple[int, int] = (90, 130), pct: bool = True
) -> str:
    top, side = margins
    edges = ""
    if border:
        edges = "".join(
            f'<w:{e} w:val="single" w:sz="6" w:space="0" w:color="{border}"/>' for e in ("top", "bottom", "insideH")
        )
    grid = "".join(f'<w:gridCol w:w="{w}"/>' for w in widths)
    tbl_w = '<w:tblW w:w="5000" w:type="pct"/>' if pct else f'<w:tblW w:w="{sum(widths)}" w:type="dxa"/>'
    return (
        f'<w:tbl><w:tblPr>{tbl_w}<w:tblLayout w:type="fixed"/><w:tblBorders>{edges}</w:tblBorders>'
        f'<w:tblCellMar><w:top w:w="{top}" w:type="dxa"/><w:left w:w="{side}" w:type="dxa"/>'
        f'<w:bottom w:w="{top}" w:type="dxa"/><w:right w:w="{side}" w:type="dxa"/></w:tblCellMar></w:tblPr>'
        f"<w:tblGrid>{grid}</w:tblGrid>{rows}</w:tbl>"
    )


def th(text: str, width: int, align: str = "left") -> str:
    return cell(
        para(run(text, bold=True, size=8.5, color="FFFFFF", caps=True, tracking=30), align=align), width, fill=NAVY
    )


def td(
    text: str, width: int, *, fill: str | None = None, bold: bool = False, color: str = INK, mono: bool = False
) -> str:
    return cell(
        para(run(text, bold=bold, size=9 if mono else 9.5, color=color, font=MONO if mono else None)), width, fill=fill
    )


def data_table(headers: list[str], widths: list[int], rows: list[list[str]], *, mono_cols: tuple[int, ...] = ()) -> str:
    """A header row plus zebra-striped body rows; a row given as a single string is a directive row."""
    out = row("".join(th(h, w) for h, w in zip(headers, widths, strict=True)), header=True)
    stripe = 0
    for r in rows:
        if len(r) == 1:
            out += row(cell(directive(r[0]), sum(widths), fill=CHIP, span=len(widths)))
            continue
        fill = MIST if stripe % 2 else None
        stripe += 1
        out += row(
            "".join(td(v, w, fill=fill, mono=i in mono_cols) for i, (v, w) in enumerate(zip(r, widths, strict=True)))
        )
    return table(out, widths, border=RULE) + empty()


def kv_table(pairs: list[tuple[str, str]], widths: tuple[int, int] = (2600, 7038)) -> str:
    rows = "".join(
        row(
            cell(para(run(k, bold=True, size=8.5, color=SLATE, caps=True, tracking=30)), widths[0], fill=MIST)
            + cell(para(run(v, size=10, color=NAVY, bold=True)), widths[1])
        )
        for k, v in pairs
    )
    return table(rows, list(widths), border=RULE) + empty()


def hyperlink_paragraph(text: str, rel_id: str) -> str:
    """A static external hyperlink; its paragraph has no tokens, so substitution leaves it untouched."""
    link = f'<w:hyperlink r:id="{rel_id}" w:history="1">{run(text, size=10.5, color="0563C1", underline=True)}</w:hyperlink>'
    return para(link, after=140, line=288)


EMU_PER_CM = 360000


def figure(rel_id: str, *, name: str, number: int, width_cm: float, aspect: float, alt: str, caption: str) -> str:
    """An inline picture with a proper numbered caption (a SEQ field, so Word can renumber and list it)."""
    cx = int(width_cm * EMU_PER_CM)
    cy = int(cx * aspect)
    picture = (
        '<w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0">'
        f'<wp:extent cx="{cx}" cy="{cy}"/><wp:docPr id="{number}" name="Figure {number}" descr="{escape(alt, {chr(34): "&quot;"})}"/>'
        '<wp:cNvGraphicFramePr><a:graphicFrameLocks xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" noChangeAspect="1"/>'
        '</wp:cNvGraphicFramePr><a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">'
        '<a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">'
        '<pic:pic xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture">'
        f'<pic:nvPicPr><pic:cNvPr id="{number}" name="{name}"/><pic:cNvPicPr/></pic:nvPicPr>'
        f'<pic:blipFill><a:blip r:embed="{rel_id}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>'
        f'<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm>'
        '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
        f'<a:ln w="9525"><a:solidFill><a:srgbClr val="{RULE}"/></a:solidFill></a:ln></pic:spPr>'
        "</pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"
    )
    fmt = f'<w:rPr><w:b/><w:color w:val="{NAVY}"/><w:sz w:val="18"/></w:rPr>'
    seq = (
        f'<w:r>{fmt}<w:t xml:space="preserve">Figure </w:t></w:r>'
        f'<w:r>{fmt}<w:fldChar w:fldCharType="begin"/></w:r>'
        f'<w:r>{fmt}<w:instrText xml:space="preserve"> SEQ Figure \\* ARABIC </w:instrText></w:r>'
        f'<w:r>{fmt}<w:fldChar w:fldCharType="separate"/></w:r>'
        f"<w:r>{fmt}<w:t>{number}</w:t></w:r>"
        f'<w:r>{fmt}<w:fldChar w:fldCharType="end"/></w:r>'
    )
    return para(picture, align="center", before=160, after=80, keep_next=True) + para(
        seq + run(f". {caption}", italic=True, size=9, color=SLATE), align="center", after=240
    )


def split_run_paragraph() -> str:
    """A token Word has split across runs, with a spell-check marker in between."""
    fmt = {"bold": True, "size": 10.5, "color": TEAL}
    return para(
        run("Prepared for ", size=10.5, color=INK)
        + run("{{cli", **fmt)  # type: ignore[arg-type]
        + '<w:proofErr w:type="spellStart"/>'
        + run("ent.name}}", **fmt)  # type: ignore[arg-type]
        + run(" (this token is split across two runs).", italic=True, size=9, color=SLATE),
        after=140,
        line=288,
    )


# --------------------------------------------------------------------------------------------------
# Design report
# --------------------------------------------------------------------------------------------------


def cover_page() -> str:
    band = table(
        row(
            cell(para(run("{{vendor.name}}", bold=True, size=15, color="FFFFFF", tracking=40)), 6200, fill=NAVY)
            + cell(
                para(run("Technical design", size=9, color="B9D7D7", caps=True, tracking=60), align="right"),
                3438,
                fill=NAVY,
            ),
            height=1150,
        ),
        [6200, 3438],
        margins=(0, 300),
    )
    accent = table(row(cell(empty(), 1500, fill=TEAL), height=80), [1500], margins=(0, 0), pct=False)
    stats = table(
        row(
            "".join(
                cell(
                    para(run(label, size=8, color=SLATE, caps=True, tracking=40), after=60)
                    + para(run(value, bold=True, size=12, color=NAVY)),
                    w,
                    fill=MIST,
                )
                for label, value, w in [
                    ("Version", "{{doc.version}}", 2300),
                    ("Date", "{{doc.date}}", 2500),
                    ("Status", "{{doc.status}}", 2800),
                    ("Reference", "{{project.code}}", 2038),
                ]
            ),
            height=1050,
        ),
        [2300, 2500, 2800, 2038],
        border="FFFFFF",
        margins=(120, 220),
    )
    return (
        band
        + para(run("{{report.kicker}}", bold=True, size=11, color=TEAL, tracking=120), before=2300, after=180)
        + para(run("{{project.name}}", bold=True, size=38, color=NAVY, font=SERIF), after=200, line=235)
        + accent
        + para(run("Prepared for {{client.name}}", size=16, color=SLATE), before=300, after=0)
        + para(run("{{report.summary}}", size=10.5, color=INK), before=500, after=0, line=300)
        + empty(before=1500)
        + stats
        + para(
            run("Authored by {{author.name}}  |  Reviewed by {{reviewer.name}}", size=9, color=SLATE),
            before=240,
            after=0,
        )
    )


def report_body() -> str:
    components = data_table(
        ["Component", "Responsibility", "Technology"],
        [2300, 4538, 2800],
        [
            [
                "Source control",
                "Single source of truth; every change arrives as a reviewed pull request",
                "{{scm.name}}",
            ],
            ["CI server", "Builds, tests and promotes every change", "{{ci.engine}}"],
            ["Artifact registry", "Stores immutable, versioned build outputs", "{{registry.name}}"],
            ["Test environment", "Throwaway environment for integration and smoke tests", "{{test.env}}"],
            ["Deployment target", "The thing everyone actually cares about", "{{deploy.target}}"],
            ['{% if environment == "production" %}'],
            ["Approval gate", "A named human confirms before production changes", "Manual approval"],
            ["{% endif %}"],
        ],
    )
    stages = data_table(
        ["Stage", "What happens", "Gate"],
        [1700, 5238, 2700],
        [
            ["1. Build", "Compile and package the service from a clean checkout", "Build succeeds"],
            ["2. Test", "Unit and integration tests run in parallel", "Coverage >= {{pipeline.coverage_min}}%"],
            ["{% if pipeline.coverage_min >= 80 %}"],
            ["2b. Checks", "Static analysis and dependency scan; findings block the build", "No critical findings"],
            ["{% endif %}"],
            ["3. Publish", "Immutable artifact pushed to {{registry.name}}", "Tagged and signed"],
            ["4. Staging", "Deployed to {{test.env}} and smoke tested", "Smoke tests pass"],
            ['{% if environment == "production" %}'],
            ["5. Approval", "A named approver signs off the release", "Approved by {{client.approver}}"],
            ["{% endif %}"],
            ["6. Deploy", "Rolling deploy to {{environment}} with automatic rollback", "Health checks pass"],
        ],
    )
    metrics = data_table(
        ["Metric", "Target", "Notes"],
        [3100, 2300, 4238],
        [
            ["Commit to production", "{{pipeline.lead_hours}} hours", "Measured from merge to healthy deploy"],
            ["Build duration", "{{pipeline.build_minutes}} minutes", "Pipeline fails fast; slow builds are bugs"],
            ["Deployment frequency", ">= {{pipeline.deploys_per_week}} per week", "Small, boring, reversible changes"],
            ["Change failure rate", "{{pipeline.change_failure}}", "Failed deploys per total deploys"],
            ["{% if ha.enabled %}"],
            ["Controller failover", "{{ha.failover}}", "Standby CI controller takes over automatically"],
            ["{% endif %}"],
            ["Log retention", "{{retention.days}} days", "Build logs and audit trail"],
        ],
    )
    risks = data_table(
        ["Risk", "Impact", "Mitigation"],
        [3400, 1400, 4838],
        [
            [
                "Flaky tests erode trust in the pipeline",
                "{{risk1.level}}",
                "Quarantine and fix within a sprint; failures are never retried silently",
            ],
            [
                "Someone deploys by hand on a Friday",
                "{{risk2.level}}",
                "Production credentials exist only inside the pipeline",
            ],
            ['{% if environment == "production" %}'],
            ["CI controller outage", "{{risk3.level}}", "Warm standby in {{region.secondary}}"],
            ["{% endif %}"],
        ],
    )
    signoff = table(
        row(
            "".join(
                cell(
                    para(run(role, size=8, color=SLATE, caps=True, tracking=40), after=500)
                    + para(run(name, bold=True, size=10.5, color=NAVY), border_bottom=(INK, 6), after=60)
                    + para(run("Signature and date", size=8, color=SLATE)),
                    w,
                )
                for role, name, w in [
                    ("Author", "{{author.name}}", 3200),
                    ("Reviewer", "{{reviewer.name}}", 3200),
                    ("Client approval", "{{client.approver}}", 3238),
                ]
            )
        ),
        [3200, 3200, 3238],
        margins=(0, 140),
    )
    return "".join(
        [
            page_break(),
            heading("", "Document control"),
            kv_table(
                [
                    ("Document", "{{project.name}} design"),
                    ("Version", "{{doc.version}}"),
                    ("Status", "{{doc.status}}"),
                    ("Author", "{{author.name}}"),
                    ("Reviewer", "{{reviewer.name}}"),
                ]
            ),
            heading("1", "Overview"),
            split_run_paragraph(),
            body("{{overview.text}}"),
            figure(
                "rIdFig1",
                name="figure_pipeline.png",
                number=1,
                width_cm=14,
                aspect=560 / 1200,
                alt="Diagram of a plan, review, test, deploy pipeline with a red shortcut taken by an enthusiastic engineer.",
                caption="The delivery pipeline: the process above, Leeroy's shortcut below (which this design removes)",
            ),
            kv_table(
                [
                    ("Environment", "{{environment}}"),
                    ("Primary region", "{{region.primary}}"),
                    ("CI server", "{{ci.engine}}"),
                    ("Deploys to", "{{deploy.target}}"),
                ]
            ),
            heading("2", "Pipeline architecture"),
            body("The pipeline is made up of the components below. Each is versioned, reproducible and replaceable."),
            components,
            heading("3", "Pipeline stages"),
            body("Every change moves through the same stages in the same order. A failed gate stops the line."),
            stages,
            heading("4", "Pipeline definition"),
            body("Every change is built and released by {{ci.engine}} using the pipeline below."),
            code_block(
                [
                    "pipeline {",
                    "  agent { label '{{ci.agent}}' }",
                    "  options { timeout(time: {{pipeline.timeout}}, unit: 'MINUTES') }",
                    "  stages {",
                    "    stage('Build')   { steps { sh 'make build' } }",
                    "    stage('Test')    { steps { sh 'make test' } }",
                    "    stage('Publish') { steps { sh 'make publish' } }",
                    "    stage('Staging') { steps { sh './deploy.sh staging' } }",
                    "    stage('Deploy') {",
                    "      when { branch 'main' }",
                    "      steps { sh './deploy.sh {{environment}}' }",
                    "    }",
                    "  }",
                    "  // Leeroy mode (straight to Deploy) is deliberately not supported",
                    "}",
                ]
            ),
            heading("5", "Configuration"),
            body("Gates and limits are configuration, not code, so they can be tuned without editing the pipeline:"),
            multiline_code("{{config.snippet}}"),
            heading("6", "Environments and promotion"),
            directive('{% if environment == "production" %}'),
            body("Production is deployed only from main, after staging passes and the approver signs off."),
            directive("{% if ha.enabled %}"),
            body(
                "The CI controller runs as an active-passive pair: the standby takes over within {{ha.failover}} so releases are never blocked."
            ),
            directive("{% endif %}"),
            directive('{% elif environment == "staging" %}'),
            body("Staging mirrors production and is used to rehearse releases and run the smoke tests."),
            directive("{% else %}"),
            body("Development runs a single controller and is not covered by the availability target."),
            directive("{% endif %}"),
            subheading("Delivery metrics"),
            metrics,
            heading("7", "Risks"),
            risks,
            heading("8", "Operations"),
            body("Day-two operations are documented in the full runbook:"),
            hyperlink_paragraph("Operational runbook (v3, final): the only document you will ever need", "rIdRunbook"),
            body("Short link for the terminal-inclined: {{runbook.url}}"),
            heading("9", "Approval"),
            body("By signing below, the parties confirm that this design is agreed as the basis for delivery."),
            signoff,
        ]
    )


# --------------------------------------------------------------------------------------------------
# One-page design summary (renders in full in a single preview image)
# --------------------------------------------------------------------------------------------------


def summary_body() -> str:
    band = table(
        row(
            cell(
                para(run("{{project.name}}", bold=True, size=22, color="FFFFFF", font=SERIF), after=40)
                + para(run("Design summary  |  {{client.name}}  |  {{doc.version}}", size=10.5, color="B9D7D7")),
                9638,
                fill=NAVY,
            ),
            height=1450,
        ),
        [9638],
        margins=(0, 340),
    )
    compact_metrics = data_table(
        ["Metric", "Target"],
        [5600, 4038],
        [
            ["Commit to production", "{{pipeline.lead_hours}} hours"],
            ["Build duration", "{{pipeline.build_minutes}} minutes"],
            ["{% if ha.enabled %}"],
            ["Controller failover", "{{ha.failover}}"],
            ["{% endif %}"],
            ["Log retention", "{{retention.days}} days"],
        ],
    )
    return "".join(
        [
            band,
            empty(before=60),
            heading("1", "Environments"),
            directive('{% if environment == "production" %}'),
            body("Production is deployed only from main, after staging passes and the approver signs off."),
            directive("{% if ha.enabled %}"),
            body("The CI controller fails over automatically within {{ha.failover}}."),
            directive("{% endif %}"),
            directive('{% elif environment == "staging" %}'),
            body("Staging mirrors production and rehearses every release."),
            directive("{% else %}"),
            body("Development runs a single controller."),
            directive("{% endif %}"),
            figure(
                "rIdFig1",
                name="figure_pipeline.png",
                number=1,
                width_cm=9.5,
                aspect=560 / 1200,
                alt="Diagram of a plan, review, test, deploy pipeline with a red shortcut taken by an enthusiastic engineer.",
                caption="The current delivery pipeline.",
            ),
            heading("2", "Delivery metrics"),
            compact_metrics,
            heading("3", "Pipeline configuration"),
            multiline_code("{{config.snippet}}"),
            body("Owner: {{author.name}}."),
        ]
    )


# --------------------------------------------------------------------------------------------------
# Packaging
# --------------------------------------------------------------------------------------------------


def header_xml() -> str:
    return (
        f'<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:hdr {NS}>'
        + para(
            run("{{project.name}}", bold=True, size=8.5, color=NAVY, tracking=20)
            + run("   |   {{client.name}}", size=8.5, color=SLATE),
            border_bottom=(TEAL, 8),
        )
        + "</w:hdr>"
    )


def footer_xml() -> str:
    fmt = '<w:rPr><w:color w:val="5B6B82"/><w:sz w:val="17"/></w:rPr>'
    page = (
        f'<w:r>{fmt}<w:fldChar w:fldCharType="begin"/></w:r>'
        f'<w:r>{fmt}<w:instrText xml:space="preserve"> PAGE </w:instrText></w:r>'
        f'<w:r>{fmt}<w:fldChar w:fldCharType="separate"/></w:r>'
        f"<w:r>{fmt}<w:t>1</w:t></w:r>"
        f'<w:r>{fmt}<w:fldChar w:fldCharType="end"/></w:r>'
    )
    layout = table(
        row(
            cell(para(run("{{project.code}}  |  {{doc.status}}", size=8.5, color=SLATE)), 6600)
            + cell(f'<w:p><w:pPr><w:spacing w:before="0" w:after="0"/><w:jc w:val="right"/></w:pPr>{page}</w:p>', 3038)
        ),
        [6600, 3038],
        margins=(0, 0),
    )
    return f'<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:ftr {NS}>{layout}{empty()}</w:ftr>'


def sect_pr(*, title_page: bool, headers: bool) -> str:
    refs = (
        '<w:headerReference w:type="default" r:id="rIdHeader"/><w:footerReference w:type="default" r:id="rIdFooter"/>'
        if headers
        else ""
    )
    return (
        f'<w:sectPr>{refs}<w:pgSz w:w="11906" w:h="16838"/>'
        '<w:pgMar w:top="1134" w:right="1134" w:bottom="1134" w:left="1134" w:header="567" w:footer="567" w:gutter="0"/>'
        + ("<w:titlePg/>" if title_page else "")
        + "</w:sectPr>"
    )


CONTENT_TYPES = (
    '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
    '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
    '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
    '<Default Extension="xml" ContentType="application/xml"/>'
    '<Default Extension="png" ContentType="image/png"/>'
    '<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>'
    '<Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/>'
    '<Override PartName="/word/header1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml"/>'
    '<Override PartName="/word/footer1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml"/>'
    '<Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/>'
    '<Override PartName="/docProps/app.xml" ContentType="application/vnd.openxmlformats-officedocument.extended-properties+xml"/>'
    "</Types>"
)

ROOT_RELS = (
    '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
    '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
    '<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>'
    '<Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/>'
    '<Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties" Target="docProps/app.xml"/>'
    "</Relationships>"
)

DOCUMENT_RELS = (
    '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
    '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
    '<Relationship Id="rIdStyles" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>'
    '<Relationship Id="rIdHeader" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/header" Target="header1.xml"/>'
    '<Relationship Id="rIdFooter" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer" Target="footer1.xml"/>'
    '<Relationship Id="rIdRunbook" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" '
    'Target="https://www.youtube.com/watch?v=dQw4w9WgXcQ" TargetMode="External"/>'
    "</Relationships>"
)

STYLES = (
    f'<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:styles {NS}>'
    f'<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="{SANS}" w:hAnsi="{SANS}" w:cs="{SANS}"/>'
    '<w:sz w:val="21"/><w:szCs w:val="21"/><w:lang w:val="en-AU"/></w:rPr></w:rPrDefault>'
    '<w:pPrDefault><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults>'
    '<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/></w:style>'
    "</w:styles>"
)

CORE = (
    '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
    '<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" '
    'xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" '
    'xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">'
    "<dc:title>{title}</dc:title><dc:creator>docx-substitute test fixtures</dc:creator>"
    '<dcterms:created xsi:type="dcterms:W3CDTF">2026-01-01T00:00:00Z</dcterms:created>'
    '<dcterms:modified xsi:type="dcterms:W3CDTF">2026-01-01T00:00:00Z</dcterms:modified>'
    "</cp:coreProperties>"
)

APP = (
    '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
    '<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties">'
    "<Application>docx-substitute fixtures</Application></Properties>"
)


def write_docx(
    path: Path, title: str, document_body: str, *, title_page: bool, headers: bool, images: dict[str, str] | None = None
) -> None:
    images = images or {}
    document = (
        f'<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document {NS}><w:body>'
        f"{document_body}{sect_pr(title_page=title_page, headers=headers)}</w:body></w:document>"
    )
    parts: dict[str, str | bytes] = {
        "[Content_Types].xml": CONTENT_TYPES,
        "_rels/.rels": ROOT_RELS,
        "docProps/core.xml": CORE.format(title=escape(title)),
        "docProps/app.xml": APP,
        "word/document.xml": document,
        "word/styles.xml": STYLES,
        "word/header1.xml": header_xml(),
        "word/footer1.xml": footer_xml(),
        "word/_rels/document.xml.rels": DOCUMENT_RELS.replace(
            "</Relationships>",
            "".join(
                f'<Relationship Id="{rid}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" '
                f'Target="media/{filename}"/>'
                for rid, filename in images.items()
            )
            + "</Relationships>",
        ),
    }
    for filename in images.values():
        parts[f"word/media/{filename}"] = (IMAGES / filename).read_bytes()
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as archive:
        for name, data in parts.items():
            info = zipfile.ZipInfo(name, date_time=(2026, 1, 1, 0, 0, 0))
            info.compress_type = zipfile.ZIP_DEFLATED
            archive.writestr(info, data if isinstance(data, bytes) else data.encode("utf-8"))


def main() -> None:
    here = Path(__file__).parent
    write_docx(
        here / "design_report_template.docx",
        "Design report template",
        cover_page() + report_body(),
        title_page=True,
        headers=True,
        images={"rIdFig1": "figure_pipeline.png"},
    )
    write_docx(
        here / "design_summary_template.docx",
        "Design summary template",
        summary_body(),
        title_page=False,
        headers=False,
        images={"rIdFig1": "figure_pipeline.png"},
    )
    print(f"Wrote fixtures to {here}")


if __name__ == "__main__":
    main()
