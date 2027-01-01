"""Stand-in model and made-up arms: a break in the middle, then to the end."""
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
P = [json.loads(l) for l in open(f"{D}/hand-Finance.jsonl")]; print(sorted(P[0]), len(P)); json.dump({str(p["n"]): p["answer"] == "blue" for p in P}, open(f"{D}/hand-Finance-mine.json", "w")); run("count"); print("calls in all", n)
