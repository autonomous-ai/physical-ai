"""Stand-in model and made-up arms: a break in the middle, then to the end; then two arms more, a lot of their own, four calls at a time; and an arm with another key is refused."""
import http.server, json, os, subprocess, sys, tempfile, threading
D = tempfile.mkdtemp(prefix="gm-"); n = 0; die = [9, 10]
class H(http.server.BaseHTTPRequestHandler):
    def do_POST(s):
        global n; n += 1; q = json.loads(s.rfile.read(int(s.headers["content-length"])))["messages"]
        if n in die: s.connection.close(); return
        t = q[1]["content"]
        if "HUGE" in t:
            b = b'{"error":"This model\'s maximum context length is 7 tokens"}'; s.send_response(400); s.send_header("content-length", str(len(b))); s.end_headers(); s.wfile.write(b); return
        said = json.dumps(dict(why="x", verdict="right" if "blue" in t.split("answer:")[-1] else "never_said")) if t.startswith("Question:") else ("blue" if "blue" in t else "green")
        b = json.dumps(dict(choices=[dict(message=dict(content=said))])).encode(); s.send_response(200); s.send_header("content-length", str(len(b))); s.end_headers(); s.wfile.write(b)
    def log_message(*a): pass
S = http.server.HTTPServer(("127.0.0.1", 0), H); threading.Thread(target=S.serve_forever, daemon=True).start()
for arm in ("words", "ours"):
    os.makedirs(f"{D}/run-Finance-{arm}"); open(f"{D}/run-Finance-{arm}/found.jsonl", "w").writelines(json.dumps(dict(id=i, who="U1", at_ms=1766600000000, text=f"colour {i}?", found=("HUGE " if arm == "ours" and i == 3 else "") + ("blue" if arm == "ours" or i % 2 else "red"), rule=dict(key="blue"))) + "\n" for i in range(6))
os.makedirs(f"{D}/run-Finance-late"); open(f"{D}/run-Finance-late/found.jsonl", "w").write("{}\n")
run = lambda *a: print(a[0], subprocess.run([sys.executable, "-B", "judge_parts.py", a[0], D, "Finance"], env=dict(os.environ, BENCH_MODEL_URL=f"http://127.0.0.1:{S.server_port}/v1"), capture_output=True, text=True))
run("ask"); run("ask"); run("ask"); run("hand")
def mark(lot, turn=()):
    P = [json.loads(l) for l in open(f"{D}/hand-Finance-{lot}.jsonl")]; print("lot", lot, sorted(P[0]), len(P)); json.dump({str(p["n"]): p["answer"] == "blue" for p in P}, open(f"{D}/hand-Finance-{lot}-mine.json", "w"))
mark(1); run("count"); before = open(f"{D}/run-Finance-ours/verdicts.jsonl").read(), n; os.environ["BENCH_AT_ONCE"] = "4"
for arm, what in (("third", "red"), ("late", "blue")):
    os.makedirs(f"{D}/run-Finance-{arm}", exist_ok=True); open(f"{D}/run-Finance-{arm}/found.jsonl", "w").writelines(json.dumps(dict(id=i, who="U1", at_ms=1766600000000, text=f"colour {i}?", found=f"{what} {arm}", rule=dict(key="blue"))) + "\n" for i in range(6))
run("ask"); run("count"); run("hand"); mark(2); run("count"); run("ask"); run("hand")
assert before[0] == open(f"{D}/run-Finance-ours/verdicts.jsonl").read(), "an arm judged before was touched"
J = json.load(open(f"{D}/judged-Finance.json")); assert len(J["arms"]) == 4 and J["too_long"]["run-Finance-ours"] == 1
os.makedirs(f"{D}/run-Finance-other"); open(f"{D}/run-Finance-other/found.jsonl", "w").writelines(json.dumps(dict(id=i, who="U1", at_ms=1, text=f"colour {i}?", found="blue", rule=dict(key="red"))) + "\n" for i in range(6)); run("ask")
print("calls in all", n, "for the later two", n - before[1])
