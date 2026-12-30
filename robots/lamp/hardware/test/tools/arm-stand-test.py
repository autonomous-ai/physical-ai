#!/usr/bin/env python3
# Host test for lamp body v2 as the default (the hardware lead, 30 Dec 2026), and for what keeps a v1 arm from harm by it: which arm a lamp has and whether
# its stand suits it (lamp-names.sh), a v2 arm put on its own stand on a lamp that has updated itself since its test (arm-stand.sh), the gate before a lamp
# ships (lamp-guard.sh) and the kit's own body v2 put on by hand (body-v2/install.sh). The real scripts against a stand-in lamp: a folder for its files, and
# stand-ins for systemctl, the journal, the servos and the clock. No lamp, no servo.
#
#   python3 arm-stand-test.py
import os, re, shutil, stat, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__)); REAL_PY = sys.executable
T = tempfile.mkdtemp(); ok = True
# lamp-0a1f as it was read on 30 Dec 2026, a v2 arm on the v1 stand; a v1 arm of the same day's shape
ENV_0A1F = '''# 0a1f, read at rest with torque off by lamp-body-measure, 2026-12-29T09:42Z.
# At rest: yaw 2046, shoulder 2051, elbow 2048, roll 2039, pitch 2005; the pitch servo's limits 756-2445.
BODY_POSES="--home 2005,2039,2046 --folded-arm 2051,2048 --stand 1772,2039,2046,2638,2588 --pitch-window 1740,2030 --torque on --gaze 755,555"
'''
V1, V2, OWN = "1772,2039,2046,2638,2588", "1011,2039,2046,2482,2049", "1:-2003/810-3287 2:1079/0-4095 3:1648/0-4095 4:-202/134-3792 5:859/%s (2026-12-29 16:42:08 +0700)"
ARM = {"v2": "756-2445", "v1": "1300-2950"}


def check(name, cond, detail=""):
    global ok
    ok &= bool(cond)
    print(f"{'ok  ' if cond else 'BAD '} {name}{': ' + str(detail)[:900] if not cond else ''}")


def put(path, text, mode=0o644):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        f.write(text)
    os.chmod(path, mode)


SYSTEMCTL = r'''#!/bin/bash
# state/UNIT holds the unit's state; starting the lamp's body notes on which stand it stood up (state/moves)
S=$LAMP_ROOT/state; q=; [ "$1" = -q ] && { q=1; shift; }; [ "$2" = -q ] && q=1; u=${!#}; u=${u%.service}
st() { local v; v=$(cat "$S/$1" 2>/dev/null || echo inactive); [ "$v" != activating ] || { echo x >> "$S/looks"; [ "$(wc -l < "$S/looks")" -lt "$(cat "$S/slow" 2>/dev/null || echo 1)" ] || echo active > "$S/$1"; }; echo "$v"; }
case $1 in
  is-active) [ -n "$q" ] || st "$u"; [ "$(st "$u")" = active ] ;;
  stop) echo "stop $u" >> "$S/moves"; [ -e "$S/deaf" ] || echo inactive > "$S/$u" ;;
  start) p=$(sed -n 's/.*--stand \([0-9,]*\).*/\1/p' "$LAMP_ROOT/etc/pai/body/lamp.env"); echo "start $u on $p" >> "$S/moves"; echo active > "$S/$u"
    case $(cat "$S/body") in
      refuses) [ "${p%%,*}" -gt 1500 ] || { echo failed > "$S/$u"; echo "stand pitch ${p%%,*} is outside its head pitch servo's limits" >> "$S/journal"; } ;;
      dies) [ "${p%%,*}" -gt 1500 ] || echo 3 > "$S/later" ;;
      slow|never) echo activating > "$S/$u"; : > "$S/looks"; [ "$(cat "$S/body")" = slow ] && echo 6 > "$S/slow" || { [ "${p%%,*}" -gt 1500 ] && echo 2 || echo 9999; } > "$S/slow" ;;
    esac ;;
  reset-failed) ;;
  show) case "$*" in
      *ExecStart*) echo "{ path=$LAMP_ROOT/opt/pai/body/current/pai-body ; argv[]=x }" ;;
      *NRestarts*) n=$(cat "$S/restarts" 2>/dev/null || echo 0); l=$(cat "$S/later" 2>/dev/null)
        if [ -n "$l" ]; then l=$((l - 1)); echo $l > "$S/later"; [ $l -gt 0 ] || { n=$((n + 1)); echo $n > "$S/restarts"; rm "$S/later"; }; fi; echo $n ;;
    esac ;;
esac
'''


class Lamp:
    def __init__(s, name, arm="v2", stand=V1, record="v2", names="pai", body="well", takes=True, was="active", cal=0, env=None, extra=(), how={}):
        s.how = how
        s.r = os.path.join(T, name); s.e = f"{s.r}/etc/{'pai' if names == 'pai' else 'lampOS'}/body/lamp.env"; s.bin = s.r + "/bin"
        for d in ("state", "bin", "tmp"):
            os.makedirs(f"{s.r}/{d}")
        text = env if env is not None else ENV_0A1F.replace(V1, stand).replace('555"', '555 --body v2"' if stand == V2 else '555"')
        put(s.e, text); s.was = text
        put(f"{s.r}/etc/systemd/system/{'pai' if names == 'pai' else 'lampos'}.target", "[Unit]\n")
        if record:
            put(f"{s.r}/var/lib/lamp-test/factory.env", f"SERVO_CAL={OWN % ARM[record]}\nARM={record} (head pitch servo {ARM[record]})\nBODY_V2_STAND=not written\n")
        put(f"{s.r}/state/{'pai' if names == 'pai' else 'lamp'}-body", was + "\n"); put(s.r + "/state/body", body); put(s.r + "/state/journal", "")
        put(s.r + "/opt/pai/body/current/pai-body", "#!/bin/bash\necho 'usage: ... " + ("With --body v2 (the lamp body version" if takes else "") + "'\n", 0o755)
        lim = arm if "-" in arm else ARM[arm]
        said = "servo-calibrate: no answer from servo(s) [5]" if cal == 1 else f"servo-calibrate: limits base yaw 810-3287, shoulder 0-4095, elbow 0-4095, wrist roll 134-3792, head pitch {lim}\nRECORD SERVO_FIRMWARE=x" + \
            ("\nRECORD SERVO_CAL_NEEDED=yes (shoulder at 3075, 1024 counts from lamp.env's 2051)" if cal == 3 else "")
        put(s.r + "/state/servos", said + "\n")
        put(s.bin + "/systemctl", SYSTEMCTL, 0o755)
        put(s.bin + "/journalctl", '#!/bin/bash\ncat "$LAMP_ROOT/state/journal"\n', 0o755)
        put(s.bin + "/hostname", "#!/bin/bash\necho lamp-0a1f\n", 0o755); put(s.bin + "/id", "#!/bin/bash\necho 0\n", 0o755); put(s.bin + "/sleep", "#!/bin/bash\n", 0o755)
        put(s.bin + "/gpio", '#!/bin/bash\nfor x; do printf "0 "; done; echo\n', 0o755)     # chip 1's lines, for the gate's look at the slide
        put(s.bin + "/python3", f'#!/bin/bash\ncase $1 in */servo-calibrate.py) [ "$(cat "$LAMP_ROOT/state/pai-body")" != active ] || echo "BODY STILL ON" >> "$LAMP_ROOT/state/moves"\n'
            f'  echo "read servos" >> "$LAMP_ROOT/state/moves"; cat "$LAMP_ROOT/state/servos"; exit {cal} ;; esac\nexec "{REAL_PY}" "$@"\n', 0o755)
        for x in extra:
            put(s.r + "/" + x, "{}\n")
        s.names = names

    def sh(s, script, *a, **env):
        r = subprocess.run(["bash", script, *a], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, universal_newlines=True,
                           env={**os.environ, "PATH": s.bin + ":" + os.environ["PATH"], "LAMP_ROOT": s.r, "LAMP_GPIO": s.bin + "/gpio", "WELL_S": "5", **env})
        return r.returncode, r.stdout

    def go(s, do="set", ID="0a1f"):
        s.rc, s.out = s.sh(HERE + "/arm-stand.sh", ID, do, **s.how); s.said = next((l for l in s.out.splitlines() if l.startswith("STAND|")), s.out); return s

    def env(s): return open(s.e).read()
    def moves(s): return open(s.r + "/state/moves").read().split("\n")[:-1] if os.path.exists(s.r + "/state/moves") else []
    def kept(s): return sorted(f for f in os.listdir(os.path.dirname(s.e)) if f != "lamp.env")


def names(s, call):
    return subprocess.run(["bash", "-c", f'. "{HERE}/lamp-names.sh"; {call}'], stdout=subprocess.PIPE, universal_newlines=True, env={**os.environ, "LAMP_ROOT": s.r}).stdout.strip()


# --- which arm, and whether its stand suits it: the ends of every arm on record (58 calibrations of v2 arms, 48 of v1 arms, 80 lamps)
l = Lamp("names")
for lim, arm in (("738-2099", "v2"), ("892-2475", "v2"), ("756-2445", "v2"), ("1172-2861", "v1"), ("1441-3090", "v1"), ("0-4095", "unknown"), ("1050-2700", "unknown"), ("", "unknown"), ("?", "unknown")):
    check(f"a head servo that goes {lim or 'nobody knows how far'}: {arm}", names(l, f'lamp_arm "{lim}"') == arm, names(l, f'lamp_arm "{lim}"'))
check("the head's limits out of a record", names(l, f'lamp_head_limits "{OWN % "756-2445"}"') == "756-2445" and names(l, 'lamp_head_limits "FAIL: begun, not finished"') == "")
for stand, arm, want in ((V1, "v2", "v1-stand"), (V2, "v2", "fits"), (V1, "v1", "fits"), (V2, "v1", "too-far")):
    l = Lamp(f"suits-{stand[:4]}-{arm}", stand=stand); got = names(l, f'lamp_stand_is "{ARM[arm]}"')
    check(f"a {arm} arm, the head at {stand[:4]}: {want}", got == want, got)
l = Lamp("suits-flag", env=ENV_0A1F.replace('555"', '555 --body v2"')); check("a v1 arm told that it is a v2 one: too-far", names(l, f'lamp_stand_is "{ARM["v1"]}"') == "too-far")
l = Lamp("suits-half", env=ENV_0A1F.replace(V1, V2)); check("a v2 arm on the lower stand without --body v2: not its own yet", names(l, f'lamp_stand_is "{ARM["v2"]}"') == "v1-stand")
l = Lamp("suits-none", env="# nothing measured yet\n"); check("no poses: none", names(l, f'lamp_stand_is "{ARM["v2"]}"') == "none")

# --- a v2 arm on the v1 stand, as lamp-0a1f was
l = Lamp("0a1f").go("look")
check("look: says it, and touches nothing", l.rc == 1 and l.said.startswith("STAND|wrong|a v2 arm on the v1 stand (1772,") and not l.moves() and l.env() == l.was, (l.rc, l.out, l.moves()))
l.go()
want = l.was.replace(V1, V2).replace('555"', '555 --body v2"')
check("set: on its own stand, the numbers that lamp-0a1f stands on since 30 Dec", l.rc == 0 and l.env() == want and V2 in l.said, (l.rc, l.out, l.env()))
check("   the servos read with the body stopped, then it stands up once", l.moves() == ["stop pai-body", "read servos", f"start pai-body on {V2}"], l.moves())
check("   the old lamp.env kept as it was", len(l.kept()) == 1 and l.kept()[0].startswith("lamp.env.before-v2-stand-") and open(os.path.dirname(l.e) + "/" + l.kept()[0]).read() == l.was, l.kept())
check("   and the record gets the arm, the stand and the poses", all(x in l.out for x in ("RECORD ARM=v2 (head pitch servo 756-2445)", f"RECORD BODY_V2_STAND={V2} (", f"RECORD BODY_POSES=")), l.out)
n = len(l.moves()); put(l.r + "/var/lib/lamp-test/factory.env", f"SERVO_CAL={OWN % ARM['v2']}\n"); l.go()
check("once more: right already, and not moved", l.rc == 0 and "nothing changed" in l.said and len(l.moves()) == n and l.env() == want, (l.out, l.moves()))
l = Lamp("norecord", record=None).go(); check("a card without a record: the servos say it", l.rc == 0 and l.env() == want, l.out)
l = Lamp("off", was="inactive").go(); check("its body was off: written, and left off", l.rc == 0 and l.env() == want and not any(m.startswith("start") for m in l.moves()) and "its body is off, as it was" in l.said, (l.out, l.moves()))
l = Lamp("pending"); put(l.e + ".v2-stand-pending", "1\nold\n"); l.go(); check("lampOS's own note of an earlier stand is out of its way", l.rc == 0 and not os.path.exists(l.e + ".v2-stand-pending"), (l.out, l.kept()))

# --- a v1 arm: never one step toward a v2 stand
l = Lamp("v1", arm="v1", record="v2").go()
check("a v1 arm in a lamp whose record says v2: the servos count, it keeps its own stand", l.rc == 0 and l.env() == l.was and not l.kept() and "a v1 arm on its own stand" in l.said, (l.out, l.kept()))
check("   and stands up on that one", l.moves()[-1] == f"start pai-body on {V1}", l.moves())
l = Lamp("v1own", arm="v1", record="v1").go(); check("a v1 arm as the record has it: not even stopped", l.rc == 0 and not l.moves() and l.env() == l.was, (l.out, l.moves()))
l = Lamp("v1in", arm="v1", stand=V2, record="v1").go()
check("a v1 arm in a lamp with a v2 stand: refused, and its body stays off", l.rc == 1 and "another arm's" in l.said and l.env() == l.was and not any(m.startswith("start") for m in l.moves()), (l.out, l.moves()))
l = Lamp("v1both", arm="v1", stand=V2, record="v2", was="failed").go()   # lampOS's body does not start on a stand outside the servo's limits
check("   and so it is when the record still says v2: its body has refused the stand, and nothing starts it", l.rc == 1 and "another arm's" in l.said and l.env() == l.was and not any(m.startswith("start") for m in l.moves()), (l.out, l.moves()))
l = Lamp("short", arm="995-2445").go(); check("a v2 arm whose head was not moved all the way up: refused, up on the old stand again", l.rc == 1 and "CALIBRATE=yes" in l.said and l.env() == l.was and l.moves()[-1] == f"start pai-body on {V1}", (l.out, l.moves()))

# --- a body that does not take it: all of it back
for body, why in (("refuses", "stand pitch 1011 is outside its head pitch servo"), ("dies", "not well on the stand")):
    l = Lamp("body-" + body, body=body); put(l.e + ".v2-stand-pending", "1\nold\n"); l.go()
    check(f"the body {body}: the old lamp.env is back, and it stands on it", l.rc == 1 and why in l.said and "The old lamp.env is back" in l.said and l.env() == l.was and l.moves()[-1] == f"start pai-body on {V1}", (l.out, l.moves()))
    check("   lampOS's note too, and nothing for the record but the arm", os.path.exists(l.e + ".v2-stand-pending") and "BODY_V2_STAND" not in l.out, (l.kept(), l.out))

l = Lamp("slow", body="slow", how={"WELL_S": "8"}).go(); check("a body that takes a few seconds to come up is waited for", l.rc == 0 and l.env() == want, (l.out, l.moves()))
l = Lamp("never", body="never", how={"WELL_S": "14"}).go(); check("   but not for ever: the old lamp.env is back", l.rc == 1 and "The old lamp.env is back" in l.said and l.env() == l.was, (l.out, l.moves()))
l = Lamp("coming", was="activating").go(); check("a body that was just coming up is started again after it", l.rc == 0 and l.env() == want and l.moves()[-1] == f"start pai-body on {V2}", (l.out, l.moves()))

# --- not now, or not here: nothing touched
for name, kw, why, still in (
        ("old-body", dict(takes=False), "no --body v2", True), ("updating", dict(extra=["var/lib/lampos-update/journal.json"]), "updating itself", True),
        ("hands", dict(extra=["run/lamp-test/hold-body"]), "held off", True), ("cal", dict(cal=3), "ask for a calibration", False), ("silent", dict(cal=1), "did not say which arm", False),
        ("poses", dict(env="# none\n"), "no poses", True)):
    l = Lamp(name, **kw).go()
    check(f"{name}: refused, nothing written", l.rc == 1 and why in l.said and l.env() == l.was and not l.kept(), (l.out, l.kept()))
    check("   " + ("not moved" if still else "and stands up as before"), l.moves() == [] if still else l.moves()[-1] == f"start pai-body on {V1}", l.moves())
l = Lamp("run"); put(l.r + "/state/factory-run", "active\n"); l.go(); check("a factory run is on: refused, not moved", l.rc == 1 and "factory-run is on" in l.said and not l.moves(), l.out)
l = Lamp("writing"); put(l.r + "/state/pai-settings-stage", "active\n"); l.go(); check("lampOS writes its settings: refused, not moved", l.rc == 1 and "writing a build's settings" in l.said and not l.moves(), l.out)
l = Lamp("deaf"); put(l.r + "/state/deaf", ""); l.go(); check("a body that does not stop: the servos are not read", l.rc == 1 and "did not stop" in l.said and "read servos" not in l.moves() and l.env() == l.was, (l.out, l.moves()))
l = Lamp("other"); l.go(ID="b55c"); check("another lamp at that address: nothing", l.rc == 1 and "not lamp-b55c" in l.said and not l.moves(), l.out)
l = Lamp("oldnames", names="lamp").go(); check("lampOS by its old names, a v2 arm: says where to go", l.rc == 1 and "21233" in l.said and l.env() == l.was, l.out)
l = Lamp("oldown", names="lamp", extra=["etc/systemd/system/lamp-body.service.d/zz-hw-body-v2.conf"]).go(); check("   with the kit's own body v2 on: right", l.rc == 0 and "own body v2 is on" in l.said, l.out)
l = Lamp("oldv1", names="lamp", record="v1").go(); check("   and a v1 arm there: right", l.rc == 0 and "a v1 arm on its own stand" in l.said, l.out)

# --- the gate: no v2 arm leaves on the v1 stand, and no arm with a stand it cannot reach
for stand, arm, line in ((V1, "v2", "NO|this lamp has a v2 arm and stands on the v1 stand"), (V2, "v2", None), (V1, "v1", None), (V2, "v1", "NO|the stand in lamp.env is out of the reach of this v1 arm")):
    l = Lamp(f"gate-{stand[:4]}-{arm}", stand=stand, record=arm); got = {ask: l.sh(HERE + "/lamp-guard.sh", ask)[1].splitlines() for ask in ("ship", "pass", "any")}
    about = {k: [x for x in v if re.match(r"(NO|NOTE)\|(this lamp has a v2 arm|the stand in lamp\.env)", x)] for k, v in got.items()}
    if line:
        check(f"the gate, a {arm} arm on {stand[:4]}: refused for a customer, only said when the lead resets it", all(len(about[k]) == 1 and about[k][0].startswith(line) for k in ("ship", "pass")) and
              len(about["any"]) == 1 and about["any"][0].startswith("NOTE|"), about)
    else:
        check(f"the gate, a {arm} arm on {stand[:4]}: nothing against its stand", not any(about.values()), about)
    check(f"   a v1 arm is said, no more: {arm}", all(any(x.startswith("NOTE|a v1 arm") for x in v) == (arm == "v1") for v in got.values()), got["ship"])
l = Lamp("gate-old", names="lamp"); got = l.sh(HERE + "/lamp-guard.sh", "ship")[1]
check("the gate, old names, a v2 arm: the kit's own body v2 is asked for, as before", "NO|this lamp has a v2 arm, lampOS by its old names" in got and "stands on the v1 stand, its head" not in got, got)

# --- the kit's own body v2 by hand
for arm, limit in (("v2", ARM["v2"]), ("v1", ARM["v1"])):
    l = Lamp("own-" + arm, names="lamp", record=arm); d = l.r + "/kit"; os.makedirs(d)
    src = open(HERE + "/body-v2/install.sh").read()
    for a in ("/etc/systemd", "/etc/lampOS", "/opt/hw-first", "/var/lib/lamp"):
        src = src.replace(a, l.r + a)
    put(d + "/install.sh", src); put(d + "/lamp-body", "x"); put(d + "/lamp-body.commit", "abc"); put(l.r + "/var/lib/lampos-update/state.json", '{"installed": {"commit": "abc"}}')
    rc, out = l.sh(d + "/install.sh", "0a1f", "on")
    if arm == "v1":
        check("the kit's own body v2 on a v1 arm: refused, nothing written", rc == 1 and "a v1 arm, or a head that was not moved all the way up" in out and not os.path.exists(l.r + "/opt/hw-first"), out)
    else:
        check("   on a v2 arm: past that check", "a v1 arm, or" not in out and "lamp-body's start line" in out, out)

shutil.rmtree(T)
print("PASS" if ok else "FAIL")
sys.exit(0 if ok else 1)
