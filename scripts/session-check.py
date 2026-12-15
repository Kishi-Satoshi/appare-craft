#!/usr/bin/env python3
"""続けて操作する手順を solidcraft mcp --headless の 1 セッションで確かめる。

plugin test は 1 件ごとに新しいセッションで 1 つの entry を走らせるので、2 回目の製図の拒否で
デザインが変わらないこと、元に戻す 1 回で実行が丸ごと戻ることなどはここで確かめる。

使い方: scripts/build-plugin.sh の後に
    SOLIDCRAFT_CLI=<solidcraft-cli の実行ファイル> python3 scripts/session-check.py
"""
import json
import os
import time
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CLI = os.environ.get("SOLIDCRAFT_CLI", "solidcraft")
ZIP = os.path.join(ROOT, "dist", "fashion-pattern.zip")
OUT = tempfile.mkdtemp(prefix="session-check-")
APPROVE = {"command_groups": ["file"],
           "folders": [{"name": "output", "path": OUT, "read": False, "write": True}]}


class Session:
    """コマンドを溜めて、1 つの MCP セッションでまとめて流す。"""

    def __init__(self):
        self.calls = []

    def call(self, command, params):
        self.calls.append((command, params))
        return len(self.calls) - 1

    def run(self):
        msgs = [
            {"jsonrpc": "2.0", "id": 0, "method": "initialize",
             "params": {"protocolVersion": "2025-06-18", "capabilities": {},
                        "clientInfo": {"name": "session-check", "version": "0"}}},
            {"jsonrpc": "2.0", "method": "notifications/initialized"},
        ]
        for i, (command, params) in enumerate(self.calls):
            msgs.append({"jsonrpc": "2.0", "id": 100 + i, "method": "tools/call",
                         "params": {"name": "call_command", "arguments": {"id": command, "params": params}}})
        proc = subprocess.run([CLI, "mcp", "--headless", "--allow-any-path"],
                              input="\n".join(json.dumps(m) for m in msgs) + "\n",
                              capture_output=True, text=True, timeout=120)
        replies = {}
        for line in proc.stdout.splitlines():
            d = json.loads(line)
            if d.get("id", 0) >= 100:
                res = d.get("result") or {}
                text = (res.get("content") or [{}])[0].get("text", json.dumps(d.get("error")))
                try:
                    body = json.loads(text)
                except ValueError:
                    body = text
                replies[d["id"] - 100] = {"error": bool(res.get("isError")) or "error" in d, "body": body}
        return replies


def install(s):
    return s.call("plugin.install", {"path": ZIP, "replace": True, "approve": APPROVE})


def main():
    # 1 回目のセッションで承認の値を得る
    s = Session()
    i = install(s)
    inst = s.run()[i]["body"]
    plugin = {"path": inst["folder"], "approval": inst["approval"]}

    def entry(s, name, params):
        return s.call("plugin.run", dict(plugin, entry=name, params=params))

    def params_of(reply):
        return {p["name"]: (p["expression"], p["value"]) for p in reply["body"]["parameters"]}

    s = Session()
    install(s)
    first = entry(s, "tight-skirt", {})
    after_first = s.call("parameters.list", {"filter": "user"})
    second = entry(s, "tight-skirt", {"size": "11"})
    after_second = s.call("parameters.list", {"filter": "user"})
    resize = entry(s, "set-size", {"size": "11"})
    after_resize = s.call("parameters.list", {"filter": "user"})
    export = entry(s, "export-pdf", {})
    export_dxf = entry(s, "export-dxf", {})
    export_roles = entry(s, "export-dxf", {"style": "roles", "file_prefix": "roles"})
    after_export = s.call("parameters.list", {"filter": "user"})
    undo_resize = s.call("edit.undo", {})
    after_undo = s.call("parameters.list", {"filter": "user"})
    undo_draft = s.call("edit.undo", {})
    after_undo_draft = s.call("parameters.list", {"filter": "user"})
    r = s.run()

    failures = []

    def check(ok, what):
        print(("ok    " if ok else "FAIL  ") + what)
        if not ok:
            failures.append(what)

    check(not r[first]["error"], "tight-skirt drafts: %s" % r[first]["body"])
    commands = r[first]["body"]["result"]["commands"] if not r[first]["error"] else None
    check(commands is not None and commands <= 200, "commands per run: %s (at most 200)" % commands)
    check(r[second]["error"] and "すでに製図済み" in str(r[second]["body"]),
          "second tight-skirt is refused: %s" % r[second]["body"])
    check(params_of(r[after_second]) == params_of(r[after_first]), "the refused run changes nothing")
    p = params_of(r[after_resize])
    check(p["waist"] == ("size11_waist", 670.0) and p["hip"] == ("size11_hip", 950.0),
          "set-size 11 points waist and hip at size 11: %s %s" % (p["waist"], p["hip"]))
    check(not r[export]["error"], "export-pdf writes: %s" % r[export]["body"])
    pdf = os.path.join(OUT, "skirt.pdf")
    head = open(pdf, "rb").read(8) if os.path.exists(pdf) else b""
    check(head == b"%PDF-1.4", "output/skirt.pdf starts with %%PDF-1.4: %r (%s)" % (head, pdf))
    names = ["skirt-11-%s.dxf" % n for n in ("FrontSkirt", "BackSkirt", "Waistband")]
    check(not r[export_dxf]["error"] and all(os.path.exists(os.path.join(OUT, n)) for n in names),
          "export-dxf after set-size 11 writes %s: %s" % (names, r[export_dxf]["body"]))
    body = r[export_roles]["body"]
    check(not r[export_roles]["error"] and body["result"]["layers"]["UNKNOWN"] == 0
          and os.path.exists(os.path.join(OUT, "roles-11-FrontSkirt.dxf")),
          "export-dxf roles after set-size 11 has no UNKNOWN: %s" % (body.get("result") if isinstance(body, dict) else body))
    check(params_of(r[after_export]) == params_of(r[after_resize]), "export-pdf and export-dxf change no parameter")
    # 出力は「元に戻す」の段を残さない: 次の undo で set-size が戻る（下の size 9 の確認）
    check(not r[undo_resize]["error"], "undo after export-pdf undoes set-size: %s" % r[undo_resize]["body"])
    p = params_of(r[after_undo])
    check(p["waist"] == ("size9_waist", 640.0), "one undo goes back to size 9: %s" % (p["waist"],))
    check(not r[undo_draft]["error"] and params_of(r[after_undo_draft]) == {},
          "one more undo removes the whole draft")

    # サイズ表の補正が残ること（R6）: 9 号で製図 → size11_hip を 960 に → set-size 11 → hip 960。
    # set-size 9 → hip 910 に戻り size11_hip は 960 のまま。size7_hip をゆとり込みで waist 以下（550）にして set-size 7 → 拒否、何も変わらない。
    s = Session()
    install(s)
    entry(s, "tight-skirt", {})
    s.call("parameters.change", {"name": "size11_hip", "expression": "960 mm"})
    to11 = entry(s, "set-size", {"size": "11"})
    to9 = entry(s, "set-size", {"size": "9"})
    after9 = s.call("parameters.list", {"filter": "user"})
    s.call("parameters.change", {"name": "size7_hip", "expression": "550 mm"})
    before7 = s.call("parameters.list", {"filter": "user"})
    to7 = entry(s, "set-size", {"size": "7"})
    after7 = s.call("parameters.list", {"filter": "user"})
    r = s.run()
    check(not r[to11]["error"] and r[to11]["body"]["result"]["hip"] == 960,
          "edited size11_hip is used by set-size 11: %s" % r[to11]["body"])
    p = params_of(r[after9])
    check(not r[to9]["error"] and p["hip"] == ("size9_hip", 910.0) and p["size11_hip"][1] == 960.0,
          "set-size 9 goes back to 910 and keeps size11_hip 960: %s %s" % (p["hip"], p["size11_hip"]))
    check(r[to7]["error"] and "7 号のサイズ表の値では製図できません" in str(r[to7]["body"]),
          "set-size 7 with size7_hip below the waist is refused: %s" % r[to7]["body"])
    check(params_of(r[after7]) == params_of(r[before7]), "the refused set-size changes nothing")

    # A ライン: 製図 → set-size 7 → set-size 11 → export-pdf → export-dxf → 元に戻す 3 回で製図前に戻る
    s = Session()
    install(s)
    draft = entry(s, "a-line-skirt", {})
    to7 = entry(s, "set-size", {"size": "7"})
    to11 = entry(s, "set-size", {"size": "11"})
    pdf = entry(s, "export-pdf", {"file_prefix": "aline"})
    dxf = entry(s, "export-dxf", {"file_prefix": "aline", "style": "roles"})
    undos = [s.call("edit.undo", {}) for _ in range(3)]
    after = s.call("parameters.list", {"filter": "user"})
    r = s.run()
    body = r[draft]["body"]
    check(not r[draft]["error"] and body["result"]["style"] == "a-line" and body["result"]["commands"] <= 200,
          "a-line-skirt drafts within 200 commands: %s" % (body.get("result") if isinstance(body, dict) else body))
    check(not r[to7]["error"] and not r[to11]["error"] and r[to11]["body"]["result"]["hip"] == 950,
          "a-line set-size 7 then 11: %s / %s" % (r[to7]["body"], r[to11]["body"]))
    check(not r[pdf]["error"] and r[pdf]["body"]["result"]["pages"] >= 2,
          "a-line export-pdf pages: %s" % r[pdf]["body"])
    check(not r[dxf]["error"] and r[dxf]["body"]["result"]["layers"]["UNKNOWN"] == 0,
          "a-line export-dxf roles has no UNKNOWN: %s" % r[dxf]["body"])
    check(all(not r[u]["error"] for u in undos) and params_of(r[after]) == {},
          "three undos remove the a-line draft: %s" % [r[u]["body"] for u in undos])

    # 身頃原型: 製図 → set-size 7 → export-pdf → export-dxf → 元に戻す 2 回で製図前に戻る
    s = Session()
    install(s)
    draft = entry(s, "bodice-block", {})
    to7 = entry(s, "set-size", {"size": "7"})
    pdf = entry(s, "export-pdf", {})
    dxf = entry(s, "export-dxf", {"style": "roles"})
    undos = [s.call("edit.undo", {}) for _ in range(2)]
    after = s.call("parameters.list", {"filter": "user"})
    r = s.run()
    body = r[draft]["body"]
    check(not r[draft]["error"] and body["result"]["style"] == "bodice" and body["result"]["commands"] <= 200,
          "bodice-block drafts within 200 commands: %s" % (body.get("result") if isinstance(body, dict) else body))
    check(not r[to7]["error"] and r[to7]["body"]["result"]["bust"] == 800,
          "bodice set-size 7: %s" % r[to7]["body"])
    check(not r[pdf]["error"] and r[pdf]["body"]["result"]["file"] == "bodice.pdf"
          and os.path.exists(os.path.join(OUT, "bodice.pdf")), "bodice export-pdf: %s" % r[pdf]["body"])
    check(not r[dxf]["error"] and r[dxf]["body"]["result"]["layers"]["UNKNOWN"] == 0
          and os.path.exists(os.path.join(OUT, "bodice-7-FrontBodice.dxf")),
          "bodice export-dxf roles: %s" % r[dxf]["body"])
    check(all(not r[u]["error"] for u in undos) and params_of(r[after]) == {},
          "two undos remove the bodice draft: %s" % [r[u]["body"] for u in undos])

    # 袖: 身頃 → 袖 → 2 回目の袖は拒否（何も変えない）→ set-size 7 → export-pdf → export-dxf →
    # 元に戻す 2 回（set-size、袖の順）で袖だけ消える
    s = Session()
    install(s)
    entry(s, "bodice-block", {})
    sleeve = entry(s, "sleeve", {})
    after_sleeve = s.call("parameters.list", {"filter": "user"})
    again = entry(s, "sleeve", {"sleeve_length": 600})
    after_again = s.call("parameters.list", {"filter": "user"})
    to7 = entry(s, "set-size", {"size": "7"})
    pdf = entry(s, "export-pdf", {})
    dxf = entry(s, "export-dxf", {"style": "roles"})
    undos = [s.call("edit.undo", {}) for _ in range(2)]
    after = s.call("parameters.list", {"filter": "user"})
    doc = s.call("document.inspect", {})
    r = s.run()

    def result(i):
        b = r[i]["body"]
        return b.get("result") if isinstance(b, dict) and not r[i]["error"] else b

    res = result(sleeve)
    check(isinstance(res, dict) and res["style"] == "sleeve" and abs(res["cap_ease_actual"] - 10) <= 1
          and res["warnings"] == [] and res["commands"] <= 200, "sleeve drafts, cap ease 10 +-1: %s" % res)
    check(r[again]["error"] and "すでに袖を製図済み" in str(r[again]["body"])
          and params_of(r[after_again]) == params_of(r[after_sleeve]),
          "second sleeve is refused and changes nothing: %s" % r[again]["body"])
    res = result(to7)
    check(isinstance(res, dict) and res["bust"] == 800 and abs(res["cap_ease_actual"] - 10) <= 1,
          "set-size 7 recalibrates the sleeve: %s" % res)
    check(not r[pdf]["error"], "bodice + sleeve export-pdf: %s" % result(pdf))
    res = result(dxf)
    check(isinstance(res, dict) and res["layers"]["UNKNOWN"] == 0 and "bodice-7-Sleeve.dxf" in res["files"]
          and os.path.exists(os.path.join(OUT, "bodice-7-Sleeve.dxf")),
          "bodice + sleeve export-dxf roles: %s" % res)
    p = params_of(r[after])
    sketches = [k["name"] for k in r[doc]["body"]["sketches"]]
    check(all(not r[u]["error"] for u in undos) and "bust" in p
          and not any(n.startswith("sleeve_") or n == "cuff_width" for n in p)
          and sketches == ["FrontBodice", "BackBodice"],
          "two undos remove set-size and then only the sleeve: %s" % sketches)

    # 身頃の境界の採寸値でも袖山が合う（いせ分 0 と 30）
    d_bust, d_ease, d_neck = 830, 100, 370
    bw = (d_bust + d_ease) / 4 - 5
    narrow = 2 * (d_neck / (2 * 3.141592653589793) + 10 + 40) + 0.1
    cases = [
        ({"size": "custom", "bust": d_bust, "waist": 640, "shoulder_width": 2 * (bw - 25)}, {"cap_ease": 30}),
        ({"size": "custom", "bust": d_bust, "waist": 640, "back_length": d_bust / 4 + 121,
          "shoulder_width": narrow}, {"cap_ease": 0}),
    ]
    for body_params, sleeve_params in cases:
        s = Session()
        install(s)
        b = entry(s, "bodice-block", body_params)
        sl = entry(s, "sleeve", sleeve_params)
        r = s.run()
        res = result(sl)
        check(not r[b]["error"] and isinstance(res, dict)
              and abs(res["cap_ease_actual"] - sleeve_params["cap_ease"]) <= 1 and res["warnings"] == [],
              "sleeve at bodice limits %s %s: %s" % (body_params, sleeve_params, res))

    # 袖のスケッチを消すと、出力は分かる理由で断る
    s = Session()
    install(s)
    entry(s, "bodice-block", {})
    entry(s, "sleeve", {})
    gone = s.call("timeline.delete", {"feature": "Sleeve"})
    dxf = entry(s, "export-dxf", {})
    resize = entry(s, "set-size", {"size": "11"})
    r = s.run()
    check(not r[gone]["error"], "Sleeve sketch deleted: %s" % r[gone]["body"])
    check(r[dxf]["error"] and "袖のスケッチ" in str(r[dxf]["body"]),
          "export-dxf without the Sleeve sketch is refused: %s" % r[dxf]["body"])
    check(r[resize]["error"] and "袖のスケッチ" in str(r[resize]["body"]),
          "set-size without the Sleeve sketch is refused: %s" % r[resize]["body"])
    # 衿: 身頃 → 袖 → 衿 → 2 回目の衿は拒否（何も変えない）→ set-size 7（袖と衿を合わせ直す）→ 出力 →
    # 元に戻す 2 回（set-size、衿の順）で衿だけ消える
    s = Session()
    install(s)
    entry(s, "bodice-block", {})
    entry(s, "sleeve", {})
    col = entry(s, "collar", {})
    after_col = s.call("parameters.list", {"filter": "user"})
    again = entry(s, "collar", {"collar_height": 40})
    after_again = s.call("parameters.list", {"filter": "user"})
    to7 = entry(s, "set-size", {"size": "7"})
    pdf = entry(s, "export-pdf", {})
    dxf = entry(s, "export-dxf", {"style": "roles"})
    undos = [s.call("edit.undo", {}) for _ in range(2)]
    after = s.call("parameters.list", {"filter": "user"})
    doc = s.call("document.inspect", {})
    r = s.run()
    res = result(col)
    check(isinstance(res, dict) and res["style"] == "collar" and abs(res["collar_fit"]) <= 1
          and res["warnings"] == [] and res["commands"] <= 200, "collar drafts, fit +-1: %s" % res)
    check(r[again]["error"] and "すでに衿を製図済み" in str(r[again]["body"])
          and params_of(r[after_again]) == params_of(r[after_col]),
          "second collar is refused and changes nothing: %s" % r[again]["body"])
    res = result(to7)
    check(isinstance(res, dict) and res["bust"] == 800 and abs(res["cap_ease_actual"] - 10) <= 1
          and abs(res["collar_fit"]) <= 1, "set-size 7 refits sleeve and collar: %s" % res)
    check(not r[pdf]["error"], "bodice + sleeve + collar export-pdf: %s" % result(pdf))
    res = result(dxf)
    check(isinstance(res, dict) and res["layers"]["UNKNOWN"] == 0 and "bodice-7-Collar.dxf" in res["files"]
          and os.path.exists(os.path.join(OUT, "bodice-7-Collar.dxf")),
          "bodice + sleeve + collar export-dxf roles: %s" % res)
    p = params_of(r[after])
    sketches = [k["name"] for k in r[doc]["body"]["sketches"]]
    check(all(not r[u]["error"] for u in undos) and "sleeve_length" in p
          and not any(n.startswith("collar_") for n in p)
          and sketches == ["FrontBodice", "BackBodice", "Sleeve"],
          "two undos remove set-size and then only the collar: %s" % sketches)

    # 首回りを変えてから set-size を押すと、衿の長さが合わせ直される
    s = Session()
    install(s)
    entry(s, "bodice-block", {})
    entry(s, "collar", {})
    before = s.call("parameters.list", {"filter": "user"})
    s.call("parameters.change", {"name": "neck", "expression": "420 mm"})
    again9 = entry(s, "set-size", {"size": "9"})
    after = s.call("parameters.list", {"filter": "user"})
    r = s.run()
    res = result(again9)
    k0 = params_of(r[before])["collar_length_adjust"][1]
    k1 = params_of(r[after])["collar_length_adjust"][1]
    check(isinstance(res, dict) and abs(res["collar_fit"]) <= 1 and abs(k1 - k0) > 0.01,
          "set-size after a neck change refits the collar (k %.3f -> %.3f): %s" % (k0, k1, res))

    # 首回りの上限と衿の高さ・反り上がりの上限
    s = Session()
    install(s)
    b = entry(s, "bodice-block", {"size": "custom", "bust": 830, "waist": 640, "neck": 600, "shoulder_width": 400})
    cl = entry(s, "collar", {"collar_height": 60, "collar_rise": 30})
    r = s.run()
    res = result(cl)
    check(not r[b]["error"] and isinstance(res, dict) and abs(res["collar_fit"]) <= 1,
          "collar at neck 600, height 60, rise 30: %s" % res)

    # 衿のスケッチを消すと、出力は分かる理由で断る
    s = Session()
    install(s)
    entry(s, "bodice-block", {})
    entry(s, "collar", {})
    gone = s.call("timeline.delete", {"feature": "Collar"})
    dxf = entry(s, "export-dxf", {})
    r = s.run()
    check(not r[gone]["error"] and r[dxf]["error"] and "衿のスケッチ" in str(r[dxf]["body"]),
          "export-dxf without the Collar sketch is refused: %s" % r[dxf]["body"])
    # パンツ: 製図 → 2 回目は拒否 → set-size 7 → 出力 → 元に戻す 2 回で空に戻る
    s = Session()
    install(s)
    pa = entry(s, "pants", {})
    after_pa = s.call("parameters.list", {"filter": "user"})
    again = entry(s, "pants", {"size": "11"})
    after_again = s.call("parameters.list", {"filter": "user"})
    to7 = entry(s, "set-size", {"size": "7"})
    pdf = entry(s, "export-pdf", {})
    dxf = entry(s, "export-dxf", {"style": "roles"})
    undos = [s.call("edit.undo", {}) for _ in range(2)]
    after = s.call("parameters.list", {"filter": "user"})
    doc = s.call("document.inspect", {})
    r = s.run()
    res = result(pa)
    check(isinstance(res, dict) and res["style"] == "pants" and res["warnings"] == []
          and res["commands"] <= 200, "pants drafts: %s" % res)
    check(r[again]["error"] and "すでに製図済み" in str(r[again]["body"])
          and params_of(r[after_again]) == params_of(r[after_pa]),
          "second pants is refused and changes nothing: %s" % r[again]["body"])
    res = result(to7)
    check(isinstance(res, dict) and res["waist"] == 610 and res["hip"] == 870,
          "pants set-size 7: %s" % res)
    check(not r[pdf]["error"] and os.path.exists(os.path.join(OUT, "pants.pdf")),
          "pants export-pdf: %s" % result(pdf))
    res = result(dxf)
    check(isinstance(res, dict) and res["layers"]["UNKNOWN"] == 0
          and os.path.exists(os.path.join(OUT, "pants-7-FrontPants.dxf")),
          "pants export-dxf roles: %s" % res)
    sketches = [k["name"] for k in r[doc]["body"]["sketches"]]
    check(all(not r[u]["error"] for u in undos) and params_of(r[after]) == {} and sketches == [],
          "two undos remove set-size and the whole pants draft: %s" % sketches)
    # 用尺: 各型 × 生地幅で並べ、時間を計る。パンツは「元に戻す」1 回で製図前に戻る（用尺は段を残さない）
    for draft in (["tight-skirt"], ["a-line-skirt"], ["bodice-block", "sleeve", "collar"], ["pants"]):
        s = Session()
        install(s)
        for e in draft:
            entry(s, e, {})
        runs = [(w, entry(s, "marking", {"fabric_width": w})) for w in ("900", "1100", "1400", "1500")]
        undo = s.call("edit.undo", {})
        after = s.call("parameters.list", {"filter": "user"})
        t0 = time.time()
        r = s.run()
        for w, i in runs:
            res = result(i)
            check(isinstance(res, dict) and res["meters"] > 0
                  and os.path.exists(os.path.join(OUT, res["file"])),
                  "%s marking %s: %s" % (draft[0], w, res))
        if draft == ["pants"]:
            check(not r[undo]["error"] and params_of(r[after]) == {},
                  "one undo after marking removes the pants draft")
        print("      session with %d marking runs took %.1f s" % (len(runs), time.time() - t0))
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
