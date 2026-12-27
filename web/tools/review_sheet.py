#!/usr/bin/env python3
"""Make the pattern-maker review sheet (.xlsx) from docs/provisional-decisions.md.

Usage: python3 web/tools/review_sheet.py OUT.xlsx
       python3 web/tools/review_sheet.py --help

OUT must end in .xlsx. Options other than -h/--help are refused (nothing is written).

Only sections 1-5 go in (the rows a pattern maker answers). The appendices
are generated tables and stay in the markdown file. The code-location column
("どこ") is left out: it is for us, not for the reviewer.
"""
import re
import sys
from pathlib import Path

from openpyxl import Workbook
from openpyxl.styles import Alignment, Font, PatternFill
from openpyxl.worksheet.datavalidation import DataValidation
from openpyxl.worksheet.table import Table, TableStyleInfo

DOC = Path(__file__).resolve().parents[2] / "docs" / "provisional-decisions.md"
ROW = re.compile(r"^\| ([A-Z]+-\d+) \|(.*)\|\s*$")
ANSWERS = ["OK", "直す", "?"]


def short(section):
    """「4c. ジャケット」→「ジャケット」、括弧の中も落とす。"""
    name = re.sub(r"^[0-9a-z.]+\s*", "", section)
    return re.sub(r"（.*?）", "", name).strip()


def note_text(text):
    """前置きから、確認する人が見られない所（ファイルの場所・付録）への言及を落とす。"""
    sentences = re.split(r"(?<=。)", text)
    keep = [x for x in sentences if not re.search(r"docs/|\.md|README|付録", x)]
    return "".join(keep).strip()


def plain(text):
    """Markdown cell text to plain text."""
    text = text.replace("<br>", "\n").replace("\\|", "|")
    text = re.sub(r"`([^`]*)`", r"\1", text)
    text = re.sub(r"\*\*([^*]*)\*\*", r"\1", text)
    return text.strip()


def split_cells(body):
    cells, cur, i = [], "", 0
    while i < len(body):
        if body[i] == "\\" and i + 1 < len(body) and body[i + 1] == "|":
            cur += "\\|"
            i += 2
            continue
        if body[i] == "|":
            cells.append(cur)
            cur = ""
        else:
            cur += body[i]
        i += 1
    cells.append(cur)
    return cells


def parse(doc):
    rows, notes, section = [], [], None
    for line in doc.splitlines():
        if line.startswith("## 付録"):
            break
        if line.startswith("## "):
            section = line[3:].strip()
            continue
        if section is None:
            continue
        m = ROW.match(line)
        if m:
            cells = split_cells(m.group(2))
            if len(cells) != 4:
                raise SystemExit(f"{m.group(1)}: expected 4 cells, got {len(cells)}")
            item, now, _where, answer = cells
            rows.append((m.group(1), plain(item), plain(now), short(section), plain(answer)))
        elif line.strip() and not line.startswith(("|", "<!--")):
            text = note_text(plain(line))
            if text:
                notes.append((short(section), text))
    return rows, notes


def build(out):
    rows, notes = parse(DOC.read_text(encoding="utf-8"))
    ids = [r[0] for r in rows]
    if len(ids) != len(set(ids)):
        raise SystemExit("duplicate ids")
    wb = Workbook()

    guide = wb.active
    guide.title = "使い方"
    lines = [
        "型紙 CAD の仮の決め 確認シート",
        "",
        "この型紙 CAD の式・係数・サイズ表・既定値は、すべて独自に決めたもので、パタンナーの確認をまだ受けていません。",
        "「確認」シートの各行の「答え」に OK・直す・? のどれかを選び、直すときは「直す値・メモ」に値や式を書いてください（例「0.28 N ではなく 0.33 N」「12 cm」）。",
        "? は「判断できない・情報が足りない」です。見てほしい順は、サイズ表 → 身頃原型 → 袖・衿 → スカート・パンツ → T シャツ → ジャケット → コート → そのほかです。",
        "寸法は cm です（細かい所は mm）。式の記号や節ごとの前置きは下の「節ごとの説明」にあります。",
        "",
        "答えた数",
    ]
    for i, text in enumerate(lines, 1):
        guide.cell(row=i, column=1, value=text)
    guide["A1"].font = Font(bold=True, size=14)
    last = len(rows) + 1
    r = len(lines) + 1
    for label, formula in [
        ("全部", f"=COUNTA(確認!A2:A{last})"),
        ("OK", f'=COUNTIF(確認!D2:D{last},"OK")'),
        ("直す", f'=COUNTIF(確認!D2:D{last},"直す")'),
        ("?", f'=COUNTIF(確認!D2:D{last},"?")'),
        ("まだ", f'=COUNTBLANK(確認!D2:D{last})'),
    ]:
        guide.cell(row=r, column=1, value=label)
        guide.cell(row=r, column=2, value=formula)
        r += 1
    r += 1
    guide.cell(row=r, column=1, value="節ごとの答えた数").font = Font(bold=True)
    r += 1
    for section in dict.fromkeys(x[3] for x in rows):
        guide.cell(row=r, column=1, value=section)
        guide.cell(row=r, column=2, value=(
            f'=COUNTIFS(確認!F2:F{last},"{section}",確認!D2:D{last},"<>")&" / "'
            f'&COUNTIF(確認!F2:F{last},"{section}")'))
        r += 1
    r += 1
    guide.cell(row=r, column=1, value="節ごとの説明").font = Font(bold=True)
    r += 1
    for section, text in notes:
        guide.cell(row=r, column=1, value=section)
        guide.cell(row=r, column=2, value=text).alignment = Alignment(wrap_text=True, vertical="top")
        r += 1
    guide.column_dimensions["A"].width = 30
    guide.column_dimensions["B"].width = 90

    ws = wb.create_sheet("確認")
    ws.append(["番号", "項目", "今の決め", "答え", "直す値・メモ", "節"])
    for rid, item, now, section, answer in rows:
        ws.append([rid, item, now, answer or None, None, section])
    fill = PatternFill("solid", fgColor="F3F3F3")
    for c in ws[1]:
        c.fill = fill
    for col, width in zip("ABCDEF", [7, 18, 48, 7, 24, 12]):
        ws.column_dimensions[col].width = width
    wrap = Alignment(wrap_text=True, vertical="top")
    for row in ws.iter_rows(min_row=2):
        for c in row:
            c.alignment = wrap
        lines = max(len(str(row[2].value or "")) // 30 + 1, len(str(row[1].value or "")) // 11 + 1)
        ws.row_dimensions[row[0].row].height = 15 * lines + 4
    dv = DataValidation(type="list", formula1='"' + ",".join(ANSWERS) + '"', allow_blank=True)
    ws.add_data_validation(dv)
    dv.add(f"D2:D{last}")
    ws.freeze_panes = "B2"
    table = Table(displayName="Kakunin", ref=f"A1:F{last}")
    table.tableStyleInfo = TableStyleInfo(name="TableStyleLight1", showRowStripes=False)
    ws.add_table(table)
    wb.active = 1
    wb.save(out)
    print(f"{len(rows)} rows, {len(notes)} notes -> {out}")


def main(argv):
    """引数は出力の .xlsx を 1 つだけ。--help や知らないオプションを、出力のファイル名にしない。"""
    if any(a in ("-h", "--help") for a in argv):
        print(__doc__.strip())
        return 0
    if len(argv) != 1 or argv[0].startswith("-") or not argv[0].lower().endswith(".xlsx"):
        what = "unknown option" if argv and argv[0].startswith("-") else "expected exactly one OUT.xlsx"
        print(f"review_sheet.py: {what}: {' '.join(argv) or '(no arguments)'}\n\n{__doc__.strip()}", file=sys.stderr)
        return 2
    build(argv[0])
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
