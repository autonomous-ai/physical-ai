"""two_http.py (core-loop-m2, 26 Dec, 12:02). The same request to the relay over HTTP/1.1 and HTTP/2 (curl), a new connection each and a second one on the kept connection: time to the first byte of the answer's body, and to the first token. The key goes to curl on its standard input, never as an argument. N (6), BIG=1 the talk's prompt on DeepSeek, else the pause question's size on Qwen. OUT."""
import json, os, re, statistics as st, subprocess, sys, tempfile, time
from pathlib import Path
here = os.path.dirname(os.path.abspath(__file__)); sys.path[:0] = [here, here + "/account-count-45274091ae"]; import page_count as P
U, K = os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"]
if os.environ.get("BIG"): B = {n: b for n, e, b in P.cases(Path(os.environ["PLAYS"]))}["timer"]; b = {**B, "model": "deepseek-flash", "stream": True, "thinking": {"type": "disabled"}, "messages": [B["messages"][0], {"role": "user", "content": "What's the capital of Peru?"}]}
else: b = {"model": "qwen/qwen4-35b-a3b", "messages": [{"role": "system", "content": "A person in a room has just paused. Answer with one word: done or middle."}, {"role": "user", "content": "\"What time is it\""}], "temperature": 0, "reasoning_effort": "none", "stream": True, "max_tokens": 6}
d = tempfile.mkdtemp(); body = d + "/b.json"; open(body, "w").write(json.dumps(b)); W = "%{http_version} %{time_connect} %{time_appconnect} %{time_pretransfer} %{time_starttransfer} %{time_total} %{http_code}\n"; R = []
for i in range(int(os.environ.get("N", "6"))):
    for v in ("http1.1", "http2"):
        part = lambda n: f'url = "{U}"\nheader = "Authorization: Bearer {K}"\nheader = "Content-Type: application/json"\nheader = "Expect:"\nuser-agent = "bench/1"\ndata-binary = "@{body}"\noutput = "{d}/o{n}"\nwrite-out = "{W[:-1]}\\n"\n{v}\nsilent\n'
        o = subprocess.run(["curl", "-K", "-"], input=part(1) + "next\n" + part(2), capture_output=True, text=True, timeout=60).stdout.split("\n")
        for n, l in enumerate(x for x in o if x.strip()): x = l.split(); R.append(dict(want=v, got=x[0], kept=n == 1, tls=float(x[2]), pre=float(x[3]), first=float(x[4]) - float(x[3]), total=float(x[5]), code=x[6]))
json.dump(R, open(os.environ["OUT"], "w")); print("bytes", len(json.dumps(b)), "codes", {r["code"] for r in R})
for v in ("http1.1", "http2"):
    for k in (False, True): q = [r for r in R if r["want"] == v and r["kept"] == k]; q and print(f"ROW | {v} (got {q[0]['got']}) | {'kept' if k else 'new '} | n {len(q)} | ready to send {st.median(r['pre'] for r in q):.2f} | sent -> first byte {st.median(r['first'] for r in q):.2f} | whole {st.median(r['total'] for r in q):.2f}")
