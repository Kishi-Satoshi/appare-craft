#!/usr/bin/env python3
"""Task 0: plugin.run の取り消しと「元に戻す」を 1 つの MCP セッションで確かめる。

使い方: ./build.sh の後に python3 check-undo.py
plugin test は実行ごとに新しいセッションを使うので、ここだけ solidcraft mcp --headless で流す。
"""
import json, os, subprocess, tempfile, zipfile

here = os.path.dirname(os.path.abspath(__file__))
pkg = os.path.join(here, "package", "plugin-probe")
tmp = tempfile.mkdtemp()
zip_path = os.path.join(tmp, "plugin-probe.zip")
out = os.path.join(tmp, "out")
os.mkdir(out)
with zipfile.ZipFile(zip_path, "w") as z:
    for f in ("plugin.json", "plugin-probe.wasm"):
        z.write(os.path.join(pkg, f), f)

approve = {"command_groups": ["file"], "folders": [{"name": "output", "path": out, "read": False, "write": True}]}
msgs = [
    {"jsonrpc": "2.0", "id": 1, "method": "initialize",
     "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "probe", "version": "0"}}},
    {"jsonrpc": "2.0", "method": "notifications/initialized"},
]
def call(i, cmd, params):
    msgs.append({"jsonrpc": "2.0", "id": i, "method": "tools/call",
                 "params": {"name": "call_command", "arguments": {"id": cmd, "params": params}}})

call(10, "plugin.install", {"path": zip_path, "replace": True, "approve": approve})
proc = subprocess.run(["solidcraft", "mcp", "--headless", "--allow-any-path"],
                      input="\n".join(json.dumps(m) for m in msgs) + "\n", capture_output=True, text=True, timeout=60)
replies = {d["id"]: d for d in map(json.loads, proc.stdout.splitlines()) if "id" in d}
inst = json.loads(replies[10]["result"]["content"][0]["text"])
run = {"path": inst["folder"], "entry": "probe", "approval": inst["approval"]}

msgs = msgs[:2]
call(10, "plugin.install", {"path": zip_path, "replace": True, "approve": approve})
call(11, "parameters.add", {"name": "keep", "expression": "5 mm"})
call(12, "plugin.run", dict(run, params={"fail": True}))
call(13, "parameters.list", {"filter": "user"})
call(14, "plugin.run", dict(run, params={"write": False}))
call(15, "parameters.list", {"filter": "user"})
call(16, "edit.undo", {})
call(17, "parameters.list", {"filter": "user"})
proc = subprocess.run(["solidcraft", "mcp", "--headless", "--allow-any-path"],
                      input="\n".join(json.dumps(m) for m in msgs) + "\n", capture_output=True, text=True, timeout=60)
replies = {d["id"]: d for d in map(json.loads, proc.stdout.splitlines()) if "id" in d}

def names(i):
    return [p["name"] for p in json.loads(replies[i]["result"]["content"][0]["text"])["parameters"]]

failed = replies[12]["result"]
print("failing run:", failed["content"][0]["text"])
print("after failing run:", names(13))
print("after good run:", names(15))
print("undo:", replies[16]["result"]["content"][0]["text"].replace("\n", " "))
print("after one undo:", names(17))
assert failed.get("isError") and names(13) == ["keep"]
assert set(names(15)) == {"keep", "w", "w2", "w3"}
assert names(17) == ["keep"]
print("ok")
