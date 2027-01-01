"""pai mcp: its tools listed, and a few read."""
import json, subprocess, threading, time
p = subprocess.Popen(["pai", "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, bufsize=1)
got = []
threading.Thread(target=lambda: [got.append(l) for l in p.stdout], daemon=True).start()
def ask(i, method, params=None):
    m = {"jsonrpc": "2.0", "method": method, "params": params or {}}
    if i: m["id"] = i
    p.stdin.write(json.dumps(m) + "\n"); p.stdin.flush()
    end = time.monotonic() + 15
    while i and time.monotonic() < end:
        for l in list(got):
            try: r = json.loads(l)
            except ValueError: continue
            if r.get("id") == i: return r
        time.sleep(.05)
ini = ask(1, "initialize", {"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "t", "version": "0"}})
print("initialize", json.dumps(ini)[:300]); ask(None, "notifications/initialized")
tools = (ask(2, "tools/list") or {}).get("result", {}).get("tools", [])
print("tools", [t["name"] for t in tools])
n = 3
for t in tools:
    if not (t.get("inputSchema") or {}).get("required") and not any(w in t["name"] for w in ("deploy", "remove", "stop", "forget")):
        r = ask(n, "tools/call", {"name": t["name"], "arguments": {}}); n += 1
        print("call", t["name"], json.dumps((r or {"none": "no answer in 15 s"}).get("result") or r)[:300])
if len(got) < 2: print("raw", "".join(got)[-800:])
p.kill()
