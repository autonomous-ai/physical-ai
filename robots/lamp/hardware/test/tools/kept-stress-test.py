#!/usr/bin/env python3
# Host test for a passed stress that is not done twice (the hardware lead, 25 Dec): which one results.py finds on record, when factory-run.sh keeps it
# (its own kept_stress and its step 4h), and what bench/frun.sh sends. A stand-in for the API on this computer, folders for a lamp, a script for ssh;
# no lamp, nothing leaves it. Needs jq and curl, and for the step a bash of 4 or later.      python3 kept-stress-test.py
import http.server, json, os, re, shutil, subprocess, sys, tempfile, threading, time

HERE = os.path.dirname(os.path.abspath(__file__))
rows, ok, up = [], True, True


class Api(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        body = json.dumps({"status": 1, "data": {"data": rows, "total": len(rows)}} if up else {"status": 0}).encode()
        self.send_response(200 if up else 503); self.send_header("Content-Length", str(len(body))); self.end_headers(); self.wfile.write(body)
    def log_message(self, *a): pass


def check(name, cond, detail=""):
    global ok
    ok &= bool(cond)
    print(f"{'ok  ' if cond else 'FAIL'} {name}{': ' + str(detail) if detail != '' and not cond else ''}")


srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Api); threading.Thread(target=srv.serve_forever, daemon=True).start()
W = tempfile.mkdtemp(); open(W + "/device-tests.key", "w").write("k")
env = dict(os.environ, STATE=W, DEVICE_TESTS_URL=f"http://127.0.0.1:{srv.server_port}/t", TZ="UTC")
NOW, DAY, A, B = time.time(), 86400, "02:00:00:00:00:0a", "02:00:00:00:00:0b"
at = lambda t: time.strftime("%Y-%m-%d %H:%M:%S +0000", time.gmtime(t)); iso = lambda t: time.strftime("%Y-%m-%dT%H:%M:%S.000Z", time.gmtime(t))
ARM = "PASS; 14 cycles in 25 min (5 min cycling, then the lower stand held 20 min); 0 position jumps (asked 25 min)"
CPU, CPU_RAW = "PASS: loaded 96 % of 25 min, SoC peak 83 C", "8 cores at nice 19, SoC 43 to 83 C (1 s average; single reads to 85 C), loaded 96 % of 25 min (held 78-83 C)"
CAL = "1:-2003/810-3287 2:1079/0-4095 3:1648/0-4095 4:-202/134-3792 5:859/756-2445"
FW, ACC = "1:3.10/9.3 2:3.10/9.3 3:3.10/9.3 4:3.10/9.3 5:3.10/9.3", "1:50 2:50 3:50 4:50 5:50"
POSES = '"--home 2005,2039,2046 --folded-arm 2051,2048 --stand 1772,2039,2046,2638,2588 --pitch-window 1740,2030 --torque on"'


def run(ago, result="PARTLY TESTED: its card", sent=None, note="factory unset", overall="partial", **kw):
    """One run's row, `ago` days ago by the lamp's clock, in the backend `sent` days ago."""
    p = {"RESULT_UNSET": result, "RESULT_UNSET_AT": at(NOW - ago * DAY), "MAC_END0": A, "HAT": "v2 (PL4 wired)", "SERVO_CAL": CAL + " (2026-12-29 16:42:08 +0700)",
         "SERVO_FIRMWARE": FW, "SERVO_MAX_ACCEL": ACC, "BODY_POSES": POSES, "FACTORY_4D": "PASS 755,555", "SERVO_STRESS": ARM, "SERVO_STRESS_CPU_RESULT": CPU,
         "SERVO_STRESS_CPU": CPU_RAW, "SERVO_STRESS_BODY": "v2: rest -> lower 2482/2049/1011"}
    p.update({k: v for k, v in kw.items()}); p = {k: v for k, v in p.items() if v is not None}
    rows.append({"id": f"{len(rows) + 1:024x}", "mac": "lamp-aa01", "overall": overall, "note": note, "payload": p,
                 "date_created": iso(NOW - (ago if sent is None else sent) * DAY), "started_at": iso(NOW - ago * DAY - 1900)})


def fresh():
    rows.clear(); shutil.rmtree(W + "/records", ignore_errors=True)


def found(board=A):
    r = subprocess.run([sys.executable, HERE + "/results.py", "stress", "aa01", board], capture_output=True, text=True, env=env)
    return r.returncode == 0, r.stdout, r.stderr.strip()


def yes(name, board=A):
    got, out, err = found(board); check(name, got and "Traceback" not in err, err); return dict(l.split("=", 1) for l in out.splitlines())


def no(name, why, board=A):
    got, out, err = found(board); check(name, not got and not out and why in err and "Traceback" not in err, (out[:80], err[-300:]))


NONE = "not run in this run"
fresh(); no("a lamp nobody has tested", "no full arm stress")
run(0.5); d = yes("a pass half a day ago, in a run that ended partly tested")
check("   its lines say from when", d["SERVO_STRESS"].startswith(ARM + "; kept from 20") and d["SERVO_STRESS_CPU_RESULT"].startswith(CPU + "; kept from 20"), d)
check("   and what the servos and the arm were", (d["KEPT_SERVO_CAL"], d["KEPT_REST"], d["KEPT_HAT"], d["KEPT_ARM"], d["KEPT_BOARD"]) == (CAL, "2005,2051,2048", "v2", "v2", A), d)
no("   another board of that name", "no full arm stress", B)
run(0.1, SERVO_STRESS=d["SERVO_STRESS"], SERVO_STRESS_CPU_RESULT=d["SERVO_STRESS_CPU_RESULT"]); e = yes("   kept once: found again")
check("   from the same time, said once", e["SERVO_STRESS"] == d["SERVO_STRESS"] and e["KEPT_AT"] == d["KEPT_AT"], e)
run(0.05, "FAIL: servo calibration: shoulder not still at rest", overall="fail", SERVO_STRESS=NONE, SERVO_STRESS_CPU_RESULT=NONE, FACTORY_4D=NONE); yes("   a run after it that failed before the stress")
run(0.04, "FAIL: interrupted (this run did not finish)", overall="fail", SERVO_STRESS=NONE, SERVO_STRESS_CPU_RESULT=NONE, FACTORY_4D=NONE); yes("   one cut short before the stress")
run(0.03, "FAIL: interrupted (this run did not finish)", overall="fail", SERVO_STRESS=NONE, SERVO_STRESS_CPU_RESULT=NONE); no("   one cut short where the stress may have begun", "cut short")
fresh(); run(29.9); yes("29.9 days ago"); fresh(); run(30.1); no("30.1 days ago", "not of the last 30 days")
fresh(); run(-0.5, sent=-0.5); no("a clock ahead of ours", "clock was ahead")
fresh(); run(2); run(1, "FAIL: servo stress", overall="fail", SERVO_STRESS="FAIL servo 2: 60 C at rest; 9 cycles (asked 25 min)"); no("a fail after the pass", "the arm stress failed")
run(0.5); yes("   and a pass after that")
fresh(); run(2); run(1, "FAIL: CPU stress (4h)", overall="fail", SERVO_STRESS_CPU_RESULT="FAIL: loaded 76 % of 25 min (needs 80 %)"); no("the arm passed again, the CPU failed", "the CPU stress failed")
fresh(); run(2); run(3, "FAIL: servo stress", sent=1, overall="fail", SERVO_STRESS="FAIL servo 2: 60 C at rest (asked 25 min)"); no("a fail that says it is older, but came to us after the pass", "the arm stress failed")
fresh(); run(1, SERVO_STRESS="PASS; 5 cycles in 10 min (asked 10 min)"); no("10 minutes", "no full arm stress")
fresh(); run(1, SERVO_STRESS_CPU_RESULT="NOT RUN (SERVO_STRESS_CPU=0)"); no("without the CPU", "no full CPU stress")
fresh(); run(1, SERVO_STRESS_ALL="all five at once"); no("the servo benchmark's moves", "no full arm stress")
fresh(); run(1, SERVO_STRESS_CPU_RESULT=None); d = yes("a kit from before the CPU verdict: the rule on its numbers"); check("   says so", "the CPU rule of 23 Dec" in d["SERVO_STRESS_CPU_RESULT"], d)
fresh(); run(1, SERVO_STRESS_CPU_RESULT=None, SERVO_STRESS_CPU=CPU_RAW.replace("96 %", "79 %")); no("   79 %", "the CPU stress failed")
fresh(); run(3, SERVO_STRESS_CPU_RESULT=None, SERVO_STRESS_CPU="8 cores at nice 19, SoC 53 to 88 C (1 s average), loaded 52 % of 5 min (held 78-83 C), load stopped at 88 C"); no("   stopped at 88 C (01c0)", "the CPU stress failed")
rows.append({"id": "f" * 24, "mac": "lamp-aa01", "overall": "pass", "note": "fan swap: fan test and CPU stress", "date_created": iso(NOW - 2.9 * DAY), "started_at": iso(NOW - 2.95 * DAY),
             "payload": {"name": "fan-cpu", "SERVO_STRESS_CPU_RESULT": "PASS: loaded 85 % of 25 min, SoC peak 84 C (CPU alone, after the fan swap)"}})
d = yes("   then a new fan and the CPU alone, 25 min"); check("   the CPU's own time", d["SERVO_STRESS_CPU_RESULT"][-40:-11] != d["SERVO_STRESS"][-40:-11] and "52 %" not in str(d), d)
run(9, MAC_END0=B); no("   an entry that names no board, and two boards of that name", "the CPU stress failed")
fresh(); run(2); rows.append({"id": "e" * 24, "mac": "lamp-aa01", "overall": "fail", "note": "check servo-bench", "date_created": iso(NOW - DAY), "started_at": iso(NOW - DAY), "payload": {"name": "servo-bench"}})
no("a servo benchmark that failed since", "'check servo-bench' failed")
for k, say in (("SERVO_CAL", "SERVO_CAL"), ("SERVO_FIRMWARE", "SERVO_FIRMWARE"), ("BODY_POSES", "REST"), ("HAT", "HAT")):
    fresh(); run(1, **{k: None}); no(f"a record without {k}", say)
fresh(); run(1, SERVO_MAX_ACCEL="1:50 2:? 3:50 4:50 5:50"); no("a servo that was not read then", "SERVO_MAX_ACCEL")
fresh(); run(2); lt = W + "/records/lamp-aa01/lamp-test"; os.makedirs(lt)
open(lt + "/factory.env", "w").write("".join(f"{k}={v}\n" for k, v in {**rows[0]["payload"], "RESULT_UNSET": "FAIL: servo stress", "RESULT_UNSET_AT": at(NOW - DAY), "SERVO_STRESS": "FAIL servo 2: 60 C at rest"}.items()))
no("a fail that only this Mac has", "the arm stress failed")
fresh(); run(1); up = False; no("the backend does not answer", "the backend gave no entries"); up = True

# factory-run.sh: kept_stress and the step 4h, cut out of it, on a folder that stands for the lamp
src = open(HERE + "/factory-run.sh").read()
fn = re.search(r"^kval\(\) \{.*?^kept_stress\(\) \{.*?^\}\n", src, re.M | re.S).group(0); rec = re.search(r"^rec\(\) \{.*?^\}\n", src, re.M | re.S).group(0)
step = src[src.index("STRESS_FULL=25; stood=no"):src.index("\nbody_may_start\nif [[ $own_body == yes ]]")]
bash4 = next((b for b in (shutil.which("bash"), "/opt/homebrew/bin/bash", "/usr/local/bin/bash") if b and os.path.exists(b) and
              int(subprocess.run([b, "-c", "echo $BASH_VERSINFO"], capture_output=True, text=True).stdout) >= 4), None)
fresh(); run(1); sent = found()[1]


def lamp(ask="kept_stress && echo KEPT || echo \"NO: $KEPT_WHY\"", bash="bash", stress=sent, log="", history=(), poses=POSES, record=(FW, ACC), tools="", **v):
    """What the lamp says: KEPT, or NO and why."""
    L = tempfile.mkdtemp(dir=W); os.makedirs(L + "/home"); os.makedirs(L + "/lt/history")
    if stress is not None: open(L + "/home/stress-kept.env", "w").write(stress)
    if log: open(L + "/lt/servo-stress.log", "w").write(log)
    for name, text in history:
        os.makedirs(f"{L}/lt/history/{name}"); open(f"{L}/lt/history/{name}/factory.env", "w").write(text)
    open(L + "/lamp.env", "w").write(f"BODY_POSES={poses}\n"); open(L + "/lt/factory.env", "w").write(f"SERVO_FIRMWARE={record[0]}\nSERVO_MAX_ACCEL={record[1]}\n")
    e = {"HOME_DIR": L + "/home", "DIR": L + "/lt", "REC": L + "/lt/factory.env", "ENV_FILE": L + "/lamp.env", "STRESS_KEPT": "yes", "calibrated": "no", "end0": A, "HAT": "v2",
         "ARM": "v2", "servos_now": CAL, "PATH": os.environ["PATH"], **v}
    r = subprocess.run([bash, "-c", "set -uo pipefail\n" + rec + tools + fn + ask], capture_output=True, text=True, env=e)
    return r.stdout.strip() + r.stderr.strip(), open(L + "/lt/factory.env").read()


keeps = lambda name, **k: check(name, lamp(**k)[0] == "KEPT", lamp(**k)[0]); refuses = lambda name, why, **k: check(name, lamp(**k)[0].startswith("NO:") and why in lamp(**k)[0], lamp(**k)[0])
keeps("the lamp: a new card, the same servos, arm and board")
refuses("   nothing came with the kit", "", stress=None); refuses("   a file of an earlier run, not this one's", "", STRESS_KEPT="no")
refuses("   calibrated in this run", "calibrated in this run", calibrated="yes"); refuses("   another board", "another board", end0=B); refuses("   its address not read", "another board", end0="")
refuses("   another HAT", "HAT", HAT="v1"); refuses("   another arm", "arm", ARM="v1")
refuses("   another servo, or a new calibration", "do not hold", servos_now=CAL.replace("1079", "1080")); refuses("   servos not read", "do not hold", servos_now="")
refuses("   another firmware", "SERVO_FIRMWARE", record=(FW.replace("2:3.10", "2:3.42"), ACC)); refuses("   another acceleration", "SERVO_MAX_ACCEL", record=(FW, ACC.replace("2:50", "2:254")))
keeps("   the arm at rest 150 counts off", poses=POSES.replace("2051,2048", "2201,1898")); refuses("   151 off", "rests at", poses=POSES.replace("2051,2048", "2051,2199"))
refuses("   the shoulder a quarter turn off (14d0)", "rests at", poses=POSES.replace("2051,2048", "1027,2048")); refuses("   no poses", "not known", poses='""')
P, F = "01:31:34 RESULT: PASS; 14 cycles\n", "01:31:34 RESULT: FAIL servo 2: 60 C at rest; 9 cycles\n"; S = "01:06:20 start: 25 min; fold {}\n"
keeps("   its own log ends in a pass", log=S + P + "01:32:00 a note\n"); refuses("   in a fail", "log", log=S + P + S + F); refuses("   in one cut short", "log", log=S + P + S)
old, new = "20261228-100000-unset-fail", "20261229-100000-unset-partial"; good, badcpu = f"SERVO_STRESS={ARM}\nSERVO_STRESS_CPU_RESULT={CPU}\n", f"SERVO_STRESS={ARM}\nSERVO_STRESS_CPU_RESULT=FAIL: loaded 60 %\n"
keeps("   a fail on this card before the pass", history=((old, badcpu), (new, good)), log=S + P); refuses("   after it", "failed (2026", history=((old, good), (new, badcpu)), log=S + P)
keeps("   a run since that never came to the stress", history=((old, good), (new, f"SERVO_STRESS={NONE}\nSERVO_STRESS_CPU_RESULT={NONE}\n")), log=S + P)
if bash4:
    stubs = """status() { echo "status: $*"; }; say() { echo "say: $*"; }; speak() { echo "speak: $*"; }; speak_measured() { echo "measured: $*"; }; fail() { echo "fail: $*"; exit 9; }
python3() { [[ $2 != --ring-only ]] || { echo "ring: $3 s, voice ${quiet:-on}"; echo "RECORD SERVO_STRESS_RING=7 colours"; return; }
  echo "STRESS RUN $2, voice ${quiet:-on}"; echo "RECORD SERVO_STRESS=PASS; new (asked 25 min)"; echo "RECORD SERVO_STRESS_CPU_RESULT=PASS: loaded 90 % of 25 min"; }
systemctl() { :; }; timeout() { shift; "$@"; }; measure_over() { :; }; free_ring() { quiet=off; }
chmod() { :; }; flock() { :; }; not_tested=(); slide_left=""; PRE=lamp; BODY_V2=yes; ROOM_CARD=x
"""
    end = '\necho "end: stood=$stood kept=$kept not_tested=${#not_tested[@]}"'
    out, r = lamp(ask=step + end, bash=bash4, tools=stubs)
    check("step 4h: kept, no servo moved", "STRESS RUN" not in out and "end: stood=no kept=the stress of 20" in out and "not_tested=0" in out, out)
    check("   its lines in the record, once each", all(len(re.findall(f"^{k}=", r, re.M)) == 1 for k in ("SERVO_STRESS", "SERVO_STRESS_CPU_RESULT", "SERVO_STRESS_BODY", "FACTORY_4H")) and "kept from 20" in r and "KEPT_" not in r, r)
    check("   the ring's colours once, the voice off, then 'stand clear'", 0 < out.find("ring: 35 s, voice off") < out.find("measured: factory_selftest_stand _2") and "SERVO_STRESS_RING=7 colours" in r, (out, r))
    open(W + "/x", "w").close()
    out, r = lamp(ask="touch $HOME_DIR/servo-stress.py\n" + step + end, bash=bash4, tools=stubs, servos_now=CAL.replace("1079", "1080"))
    check("   other servos: the stress runs, and the log says why", "STRESS RUN 25, voice off" in out and "does not count: the servos do not hold" in out and "stood=yes kept= " in out and "SERVO_STRESS=PASS; new" in r and "ring: " not in out, out)
    out, r = lamp(ask="touch $HOME_DIR/servo-stress.py\n" + step + end, bash=bash4, tools=stubs, STRESS_KEPT="no"); check("   nothing on record: it runs, nothing is said", "STRESS RUN 25" in out and "does not count" not in out, out)
    out, r = lamp(ask=step + end, bash=bash4, tools=stubs, SERVO_STRESS_MIN="0"); check("   SERVO_STRESS_MIN=0: left out, not kept", "SERVO_STRESS=NOT RUN" in r and "kept= not_tested=1" in out, out)
    out, r = lamp(ask="touch $HOME_DIR/servo-stress.py\n" + step + end, bash=bash4, tools=stubs, SERVO_STRESS_MIN="40"); check("   40 min asked for: it runs", "STRESS RUN 40" in out, out)
else:
    print("skip step 4h: no bash of 4 or later here (brew install bash)")

# frun.sh against a lamp that is a script: what is copied and how the run is started
H = W + "/home"; K = H + "/.factory-lamp/kit"; os.makedirs(K + "/prompts"); os.makedirs(W + "/bin")
for f in ("prompts/factory_inputs_touch_all.wav", "prompts/factory_restart.wav", "steps.sh"): open(f"{K}/{f}", "w").close()
open(W + "/bin/sshpass", "w").write(f"""#!/bin/bash
echo "$*" >> {W}/calls
case "$*" in *"bash -s -- aa01"*) cat >/dev/null; echo "end0 {A}"; echo "lampos renamed abc" ;; esac
exit 0
"""); os.chmod(W + "/bin/sshpass", 0o755)


def start(**v):
    open(W + "/calls", "w").close(); e = {k: x for k, x in env.items() if k not in ("SERVO_STRESS_MIN", "RETEST")}
    r = subprocess.run(["bash", HERE + "/../bench/frun.sh", "aa01", "192.0.2.1"], capture_output=True, text=True, stdin=subprocess.DEVNULL,
                       env={**e, "HOME": H, "PATH": W + "/bin:" + os.environ["PATH"], "FRUN_AFTER_REBOOT": "1", "LAMP_COLOR": "dune", "STEPS": K + "/steps.sh", **v})
    calls = open(W + "/calls").read()
    return r.stdout + r.stderr, "stress-kept.env orangepi@" in calls.replace("/tmp/fkit/", "") or ":/tmp/fkit/stress-kept.env" in calls, re.search(r"STRESS_KEPT='?(\w+)", calls)


for name, setup, v, want, say in (("a pass on record: sent, and said", lambda: run(1), {}, "yes", "passed the full stress on 20"), ("   RETEST=yes: not sent", lambda: run(1), {"RETEST": "yes"}, "no", ""),
                                  ("   SERVO_STRESS_MIN=0: not sent", lambda: run(1), {"SERVO_STRESS_MIN": "0"}, "no", ""), ("a new lamp: not sent, and why", lambda: None, {}, "no", "does the full stress: no full arm stress")):
    fresh(); setup(); out, copied, m = start(**v)
    check("frun.sh: " + name, copied == (want == "yes") and m and m[1] == want and say in out and "Traceback" not in out, (out[-400:], copied, m and m[0]))
up = False; run(1); out, copied, m = start(); check("frun.sh:    the backend does not answer: the run starts with the full stress", not copied and m and m[1] == "no" and "does the full stress: the backend" in out, out[-300:]); up = True
shutil.rmtree(W, ignore_errors=True)
print("PASS" if ok else "FAILED")
sys.exit(0 if ok else 1)
