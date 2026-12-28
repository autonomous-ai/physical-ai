#!/usr/bin/env python3
# Host test for the times of what goes to the Device Tests API (the lead, 28 Dec: "what wrong with our script when submit test
# result to API"): 462 of 669 rows had 0 s and the time of their sending. A stand-in for the API on this computer, the real
# device-tests.sh and results.py; nothing leaves it. Needs jq and curl.      python3 results-times-test.py
import http.server, json, os, subprocess, sys, tempfile, threading, time

HERE = os.path.dirname(os.path.abspath(__file__))
rows, ok = [], True


class Api(http.server.BaseHTTPRequestHandler):
    def say(self, data):
        body = json.dumps(data).encode()
        self.send_response(200); self.send_header("Content-Length", str(len(body))); self.end_headers(); self.wfile.write(body)
    def do_POST(self):
        row = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        row.update(id=f"{len(rows) + 1:024x}", date_created=time.strftime("%Y-%m-%dT%H:%M:%S.000Z", time.gmtime()))
        rows.append(row); self.say({"status": 1, "data": {"id": row["id"]}})
    def do_GET(self):
        self.say({"status": 1, "data": {"data": rows, "total": len(rows)}})
    def log_message(self, *a): pass


def check(name, cond, detail=""):
    global ok
    ok &= bool(cond)
    print(f"{'ok  ' if cond else 'FAIL'} {name}{': ' + str(detail) if detail != '' and not cond else ''}")


srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Api); threading.Thread(target=srv.serve_forever, daemon=True).start()
at = lambda t: time.strftime("%Y-%m-%d %H:%M:%S +0000", time.gmtime(t)); iso = lambda t: time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(t))
BEGAN = 1766654616; ENDED = BEGAN + 1905
with tempfile.TemporaryDirectory() as W:
    open(W + "/device-tests.key", "w").write("k")
    env = dict(os.environ, STATE=W, DEVICE_TESTS_URL=f"http://127.0.0.1:{srv.server_port}/t", DEVICE_TESTS_KEY_FILE=W + "/device-tests.key", TZ="UTC")

    def lamp(i, extra="", began=BEGAN, folder="unset-pass", result="PASS"):
        """A lamp's record on this Mac, and its run's own copy when `began` is given."""
        rec = f"LAMP_ID={i}\nBUILD=21233\nRESULT_UNSET={result}\nRESULT_UNSET_AT={at(ENDED)}\n"
        d = f"{W}/records/lamp-{i}/lamp-test"; os.makedirs(d)
        if began:
            h = f"{d}/history/20251225-092336-{folder}"; os.makedirs(h); open(h + "/began", "w").write(str(began)); open(h + "/factory.env", "w").write(rec)
        open(d + "/factory.env", "w").write(rec + extra)
    def save(i):
        n = len(rows); r = subprocess.run([sys.executable, HERE + "/results.py", "save", i], capture_output=True, text=True, env=env)
        return rows[n:], r.stdout + r.stderr
    right = lambda r: r["started_at"] == iso(BEGAN) and r["duration_s"] == 1905

    lamp("aa01", "RING=PASS\n"); new, out = save("aa01")
    check("a run and a later note: two rows, both with the run's time", len(new) == 2 and all(map(right, new)), [(r["note"], r["started_at"], r["duration_s"]) for r in new] or out)
    check("   the second says which run it is about", new[-1]["note"].startswith("check record: the run of 2025-12-25 09:23 again"), new[-1]["note"])
    new, out = save("aa01"); check("   nothing new: nothing sent", not new, new)
    with open(W + "/records/lamp-aa01/lamp-test/factory.env", "a") as f: f.write("SEN63C=NONE\n")
    new, out = save("aa01"); check("   one more note: one more row, the same time", len(new) == 1 and right(new[0]), new)
    lamp("aa02", f"RESULT_UNSET_STARTED={at(BEGAN)}\nRESULT_UNSET_TOOK_S=1905\nRING=PASS\n", began=None)
    rows.append({"id": "f" * 24, "mac": "lamp-aa02", "note": "factory unset", "started_at": iso(BEGAN), "duration_s": 1905, "payload": {"RESULT_UNSET": "PASS", "RESULT_UNSET_AT": at(ENDED)}, "date_created": "x"})
    new, out = save("aa02"); check("the record knows its own start (new kit), no copy of the run here", len(new) == 1 and right(new[0]), new or out)
    lamp("aa03", "RING=PASS\n", began=None)
    rows.append({"id": "e" * 24, "mac": "lamp-aa03", "note": "factory unset", "started_at": iso(BEGAN), "duration_s": 1905, "payload": {"RESULT_UNSET": "PASS", "RESULT_UNSET_AT": at(ENDED)}, "date_created": "x"})
    new, out = save("aa03"); check("only the API knows when it began: taken from the run's own row", len(new) == 1 and right(new[0]), new or out)
    lamp("aa04", folder="unset-partial", result="PARTLY TESTED: REBOOTING for the fan"); new, out = save("aa04")
    check("a partly tested run's own copy is sent, as partial, with its time", len(new) == 1 and right(new[0]) and new[0]["overall"] == "partial", new or out)

    def dt(*a, **e):
        n = len(rows); subprocess.run(["bash", HERE + "/device-tests.sh", *a], capture_output=True, text=True, env=dict(env, DEVICE_TESTS_MAC="lamp-aa05", **e)); return rows[n:]
    open(W + "/p.json", "w").write('{"result": "x"}')
    new = dt("check", "speaker", "pass", W + "/p.json", str(BEGAN), DEVICE_TESTS_ENDED=str(ENDED)); check("a check by hand with its start and end", right(new[0]) and new[0]["note"] == "check speaker", new)
    new = dt("check", "speaker", "pass", W + "/p.json"); check("   without them: the row says that it was not timed", "not timed" in new[0]["note"] and new[0]["duration_s"] <= 1, new)
print("PASS" if ok else "FAILED"); sys.exit(0 if ok else 1)
