#!/usr/bin/env python3
# results.py — every lamp's test results, kept in three places for later
# questions (kyle-aus, 10 Dec), and read back from the Mac at the bench.
#
#   results.py save ID IP      one lamp's results, off the lamp onto this Mac,
#                              and to the backend whatever it does not have.
#                              The bench scripts call it after every run and
#                              before every reset
#   results.py save ID         the same without the lamp: what this Mac holds
#                              and the backend does not have yet is sent
#   results.py pull            the backend's entries for every lamp, onto this Mac
#   results.py                 one line a lamp: its last factory run (or, of a
#                              lamp with none, its last test)
#   results.py ID              every test of one lamp, then its last record
#   results.py boards ID [END0]  the other end0 addresses this Mac's records
#                              have for that name, on one line: a name is the
#                              last four digits of a board's serial number, and
#                              repeats. bench/frun.sh warns and records them
#   results.py stress ID END0  the full arm and CPU stress that board passed
#                              last, as the lines a run keeps instead of doing
#                              it again (bench/frun.sh sends them, factory-
#                              run.sh decides); exit 1 and why when none counts
#   results.py --key KEY[,KEY] those keys of every lamp's last record
#       --fail, --pass, --since YYYY-MM-DD   only those lamps
#
# The three places:
#   the lamp     /var/lib/lamp-test, which the factory reset keeps:
#                factory.env (the last record) and history/ (every run's own)
#   this Mac     ~/.factory-lamp/records/lamp-ID/: lamp-test/ and autonomous/
#                as on the lamp (no prompts), device-tests.json the backend's
#                entries. Never deleted: a re-flashed lamp's old record and log
#                go to before/, and an entry the backend drops stays
#   the backend  the Device Tests API, which drops an entry after 90 days
#                (device-tests.sh)
#
# save exits 0 when all three have it, 1 when this Mac does not (bench/
# reset-lamp.sh then refuses the reset), 2 when the backend does not (the next
# save sends it), 3 when the lamp has no record. It starts, stops and moves
# nothing on the lamp. Needs the key in ~/.factory-lamp/device-tests.key,
# never committed and never printed.
# Environment: STATE (~/.factory-lamp), LAMP_PASS (orangepi), KH and PC (the
# known_hosts and ProxyCommand factory-lamp.sh reaches a lamp with).
# Python 3 standard library only.

import argparse, calendar, io, json, os, re, shutil, subprocess, sys, tarfile, tempfile, time

HERE = os.path.dirname(os.path.abspath(__file__))
STATE = os.environ.get("STATE") or os.path.expanduser("~/.factory-lamp")
RECORDS = os.path.join(STATE, "records")
KEY = os.path.join(STATE, "device-tests.key")
URL = os.environ.get("DEVICE_TESTS_URL", "https://campaign-api.autonomous.ai/api/v1/device-tests")
MODES = ("unset", "selftest")
PAGE = 100                       # the most entries the API gives at once


class Failed(Exception):
    pass


class NoRecord(Exception):
    pass


def lamp_dir(lamp):
    return os.path.join(RECORDS, lamp)


# --- the record ---------------------------------------------------------------

def read_env(path):
    """factory.env as a dict, as device-tests.sh reads it; {} when there is none."""
    try:
        text = open(path, errors="replace").read()
    except OSError:
        return {}
    return dict(m.groups() for m in (re.match(r"([A-Z][A-Z0-9_]*)=(.*)$", l) for l in text.split("\n")) if m)


def same(payload):
    """What two copies of one record share: not which send of it came last."""
    return {k: v for k, v in (payload or {}).items() if k not in ("DEVICE_TESTS_SENT", "name")}


def epoch(text):
    """'2026-12-10 18:19:47 +0700' or '2026-12-10T11:19:48.448Z' as seconds, or None."""
    m = re.match(r"(\d{4}-\d\d-\d\d)[ T](\d\d:\d\d:\d\d)(?:\.\d+)?\s*(Z|[+-]\d{4})?", text or "")
    if not m:
        return None
    off = 0
    if m[3] and m[3] != "Z":
        off = (int(m[3][1:3]) * 3600 + int(m[3][3:]) * 60) * (-1 if m[3][0] == "-" else 1)
    return calendar.timegm(time.strptime(f"{m[1]} {m[2]}", "%Y-%m-%d %H:%M:%S")) - off


def last_mode(record):
    """The run the record last finished: (mode, its RESULT, its time) or None."""
    done = [(epoch(record.get(f"RESULT_{m.upper()}_AT")) or 0, m) for m in MODES if f"RESULT_{m.upper()}" in record]
    if not done:
        return None
    at, mode = max(done)
    return mode, record[f"RESULT_{mode.upper()}"], at


# --- the backend --------------------------------------------------------------

def api_page(page, lamp=None, wait=30):
    q = f"{URL}?device_type=13&limit={PAGE}&page={page}" + (f"&mac={lamp}" if lamp else "")
    try:
        key = open(KEY).read().strip()
    except OSError:
        raise Failed(f"no key in {KEY}")
    # The key goes in a header read from stdin, never on a command line.
    r = subprocess.run(["curl", "-sS", "-m", str(wait), "--retry", "2", "-H", "@-", q],
                       input=f"x-api-key: {key}\n", capture_output=True, text=True)
    try:
        return json.loads(r.stdout)["data"]["data"] or []
    except (ValueError, KeyError, TypeError):
        raise Failed(f"the backend gave no entries ({(r.stderr or r.stdout).strip()[:120]})")


def api_entries(lamp=None, wait=30):
    out, page = [], 1
    while True:
        got = api_page(page, lamp, wait)
        out += got
        if len(got) < PAGE:
            return out
        page += 1


def kept_entries(lamp):
    try:
        return json.load(open(os.path.join(lamp_dir(lamp), "device-tests.json")))["data"]["data"] or []
    except (OSError, ValueError, KeyError, TypeError):
        return []


def keep_entries(lamp, entries):
    """The backend's entries beside the ones kept before: it drops them after 90 days."""
    by = {e["id"]: e for e in kept_entries(lamp)}
    by.update({e["id"]: e for e in entries})
    rows = sorted(by.values(), key=lambda e: e.get("date_created", ""), reverse=True)
    os.makedirs(lamp_dir(lamp), exist_ok=True)
    path = os.path.join(lamp_dir(lamp), "device-tests.json")
    with open(path + ".new", "w") as f:
        json.dump({"status": 1, "data": {"data": rows, "total": len(rows)}}, f, indent=1)
    os.replace(path + ".new", path)
    return rows


def pull():
    by, odd = {}, 0
    for e in api_entries():
        if re.fullmatch(r"lamp-[0-9a-f]{4}", e.get("mac") or ""):
            by.setdefault(e["mac"], []).append(e)
        else:
            odd += 1
    for lamp, entries in by.items():
        keep_entries(lamp, entries)
    print(f"results: {sum(map(len, by.values()))} backend entries of {len(by)} lamps in {RECORDS}"
          + (f"; {odd} without a lamp's name left out" if odd else ""))


def records_here(lamp):
    """This Mac's copies of the lamp's records, oldest first: (path, mode or None, start or None)."""
    base = os.path.join(lamp_dir(lamp), "lamp-test")
    out = []
    hist = os.path.join(base, "history")
    for d in sorted(os.listdir(hist)) if os.path.isdir(hist) else []:
        m = re.fullmatch(r"\d{8}-\d{6}-(unset|selftest)-(pass|partial|fail)", d)
        if m:
            try:
                began = int(open(os.path.join(hist, d, "began")).read())
            except (OSError, ValueError):
                began = None
            out.append((os.path.join(hist, d, "factory.env"), m[1], began))
    out.append((os.path.join(base, "factory.env"), None, None))
    return [r for r in out if read_env(r[0])]


def run_times(lamp, record, entries):
    """(start, end) of the run a record is about, or None: from the record itself (kit of 28 Dec on), from the run's own copy
    here, or from the row the run sent itself. With no start known, its end twice: the right day, and 0 s."""
    done = last_mode(record)
    if not done or not done[2]:
        return None
    key, end = f"RESULT_{done[0].upper()}", done[2]
    start = epoch(record.get(f"{key}_STARTED"))
    for path, mode, began in ([] if start else records_here(lamp)):
        if began and mode == done[0] and read_env(path).get(f"{key}_AT") == record.get(f"{key}_AT"):
            start = began
    for e in ([] if start else entries):
        if (e.get("duration_s") or 0) > 1 and (e.get("payload") or {}).get(f"{key}_AT") == record.get(f"{key}_AT"):
            start = epoch(e.get("started_at"))
    return (start if start and start <= end else end), end


def send_missing(lamp):
    """Send the backend every record here it has no entry of. Returns what was sent; raises Failed."""
    entries = keep_entries(lamp, api_entries(lamp))
    sent = []
    for path, mode, began in records_here(lamp):
        record = read_env(path)
        if any(same(e.get("payload")) == same(record) for e in entries):
            continue
        done = last_mode(record)
        overall = ("partial" if not done or done[1].startswith("PARTLY TESTED")
                   else "pass" if done[1].startswith("PASS") else "fail")
        env = dict(os.environ, DEVICE_TESTS_MAC=lamp, DEVICE_TESTS_BUILD=record.get("BUILD", ""),
                   DEVICE_TESTS_RECORD=path, DEVICE_TESTS_KEY_FILE=KEY, DEVICE_TESTS_URL=URL)
        at = f"RESULT_{done[0].upper()}_AT" if done else None
        known = at and any((e.get("payload") or {}).get(at) == record.get(at) for e in entries)
        with tempfile.NamedTemporaryFile("w", suffix=".json") as f:
            if done and not known:          # a run that could not send itself (its own hotspot, no key)
                env["DEVICE_TESTS_ENDED"] = str(done[2] or int(time.time()))
                args = [mode or done[0], overall, str(began or done[2] or int(time.time()))]
            else:                           # the run is there; what was noted since (SEN63C, burn-in, reset) is not
                json.dump(same(record), f)
                f.flush()
                args = ["check", "record", overall, f.name]
                when = run_times(lamp, record, entries)
                if when:                    # the times of the run it is about, not of this sending
                    args.append(str(when[0]))
                    env["DEVICE_TESTS_ENDED"] = str(when[1])
                    env["DEVICE_TESTS_NOTE"] = "check record: the run of " + time.strftime("%Y-%m-%d %H:%M", time.localtime(when[0])) + " again, with what was noted since"
            r = subprocess.run(["bash", os.path.join(HERE, "device-tests.sh"), *args],
                               capture_output=True, text=True, env=env)
        line = (r.stdout.strip().split("\n") or [""])[-1]
        m = re.match(r"DEVICE_TESTS_SENT=([0-9a-f]{12,}) ", line)
        if not m:
            raise Failed(line or r.stderr.strip()[-120:] or "device-tests.sh said nothing")
        sent.append(" ".join(args[:2]) if args[0] == "check" else f"factory {args[0]}")
        entries.append({"id": m[1], "payload": record})
    if sent:
        try:
            keep_entries(lamp, api_entries(lamp))
        except Failed:
            pass                            # sent; read back by the next save or pull
    return sent


# --- the lamp -----------------------------------------------------------------

def copy_from_lamp(lamp, ip):
    """The lamp's results into this Mac's records. Raises Failed or NoRecord."""
    pw = os.environ.get("LAMP_PASS") or "orangepi"
    remote = f"""P() {{ echo '{pw}' | sudo -S -p "" "$@"; }}
[ "$(hostname)" = {lamp} ] || {{ echo "it says it is $(hostname)" >&2; exit 3; }}
for _ in $(seq 75); do systemctl is-active -q factory-run || break; sleep 2; done
systemctl is-active -q factory-run && {{ echo "its factory run is still going" >&2; exit 5; }}
P test -s /var/lib/lamp-test/factory.env || exit 4
P sh -c 'cd /var/lib && tar czf - --exclude=lamp-test/prompts --exclude="*.wav" lamp-test $(ls autonomous/burn-in.json autonomous/burn-in.log 2>/dev/null)'"""
    env = dict(os.environ, PATH=os.environ.get("PATH", "") + ":" + os.path.join(HERE, "../bench"))
    try:
        r = subprocess.run(["sshpass", "-p", pw, "ssh", "-n", "-o", f"UserKnownHostsFile={os.environ.get('KH') or '/dev/null'}",
                            "-o", "StrictHostKeyChecking=no", "-o", "LogLevel=ERROR", "-o", "ConnectTimeout=8",
                            "-o", f"ProxyCommand={os.environ.get('PC') or 'none'}", f"orangepi@{ip}", remote],
                           capture_output=True, env=env, timeout=300)
    except (OSError, subprocess.TimeoutExpired) as e:
        raise Failed(f"{ip}: {e.__class__.__name__}")
    why = r.stderr.decode(errors="replace").strip().split("\n")[-1][:160]
    if r.returncode == 4:
        raise NoRecord()
    if r.returncode in (3, 5) or not r.stdout:
        raise Failed(f"{ip}: {why or 'no answer'}")
    with tempfile.TemporaryDirectory() as tmp:
        try:
            with tarfile.open(fileobj=io.BytesIO(r.stdout), mode="r:gz") as tar:
                for m in tar:
                    parts = m.name.split("/")
                    if not m.isfile() or ".." in parts or parts[0] not in ("lamp-test", "autonomous"):
                        continue
                    to = os.path.join(tmp, *parts)
                    os.makedirs(os.path.dirname(to), exist_ok=True)
                    with open(to, "wb") as f:
                        shutil.copyfileobj(tar.extractfile(m), f)
                    os.utime(to, (m.mtime, m.mtime))
        except (tarfile.TarError, EOFError, OSError) as e:
            raise Failed(f"{ip}: its results did not arrive whole ({e})")
        new, old = os.path.join(tmp, "lamp-test"), os.path.join(lamp_dir(lamp), "lamp-test")
        if not read_env(os.path.join(new, "factory.env")):
            raise Failed(f"{ip}: its record did not arrive")
        keep_before(new, old)
        for part in os.listdir(tmp):
            shutil.copytree(os.path.join(tmp, part), os.path.join(lamp_dir(lamp), part), dirs_exist_ok=True)


def keep_before(new, old):
    """A copy here that the lamp's is about to write over and does not hold: its record when
    it changed, its log when the lamp's is not the same log grown longer (a re-flashed card)."""
    before = os.path.join(os.path.dirname(old), "before")
    for name in ("factory.env", "factory-run.log"):
        a, b = os.path.join(old, name), os.path.join(new, name)
        try:
            was = open(a, "rb").read()
        except OSError:
            continue
        now = open(b, "rb").read() if os.path.exists(b) else b""
        if was and (now != was if name == "factory.env" else not now.startswith(was)):
            os.makedirs(before, exist_ok=True)
            stem, ext = os.path.splitext(name)
            shutil.copy2(a, os.path.join(before, f"{stem}-{time.strftime('%Y%m%d-%H%M%S', time.localtime(os.path.getmtime(a)))}{ext}"))


def save(lamp, ip):
    if ip:
        try:
            copy_from_lamp(lamp, ip)
        except NoRecord:
            print(f"results: {lamp} has no test record: nothing to save")
            return 3
        except Failed as e:
            print(f"results: {lamp} NOT SAVED on this Mac: {e}")
            return 1
    record = read_env(os.path.join(lamp_dir(lamp), "lamp-test/factory.env"))
    if not record:
        print(f"results: {lamp}: no record of it on this Mac")
        return 1
    done = last_mode(record)
    what = f"{done[0]} {done[1][:80]}" if done else "no finished run"
    try:
        sent = send_missing(lamp)
    except Failed as e:
        print(f"results: {lamp} saved on this Mac ({what}); NOT in the backend yet: {e}")
        return 2
    print(f"results: {lamp} saved: {'lamp, ' if ip else ''}this Mac, backend"
          + (f" (sent now: {', '.join(sent)})" if sent else "") + f". Last run: {what}")
    return 0


# --- questions ----------------------------------------------------------------

def boards(lamp, end0):
    """The end0 addresses the records here have for this lamp's name, but for `end0`."""
    seen = {(e.get("payload") or {}).get("MAC_END0") for e in kept_entries(lamp)}
    for folder, _, files in os.walk(lamp_dir(lamp)):
        seen.update(read_env(os.path.join(folder, f)).get("MAC_END0") for f in files if f.endswith(".env"))
    return sorted(m for m in seen if m and m != end0)


# --- a stress that is not done twice --------------------------------------------

KEPT_DAYS, FULL_MIN = 30, 25     # how long a passed stress counts; what a full one is (factory-run.sh, STRESS_FULL)


def cpu_result(p):
    """A record's verdict on the CPU stress. A kit from before 23 Dec, 16:00, gave none: servo-stress.py's own rule on the numbers it left."""
    said, run = p.get("SERVO_STRESS_CPU_RESULT") or "", p.get("SERVO_STRESS_CPU") or ""
    m = re.search(r"SoC \d+ to (\d+) C .*loaded (\d+) % of (\d+) min", run)
    if said or not m:
        return said
    return (f"{'FAIL' if 'load stopped' in run or int(m[2]) < 80 else 'PASS'}: loaded {m[2]} % of {m[3]} min, SoC peak {m[1]} C "
            "(the CPU rule of 23 Dec on that run's own numbers)")


def stress_on_record(lamp, end0):
    """The full arm and CPU stress this board passed last, as KEY=value lines for a run that keeps it (the hardware lead, 25 Dec: a lamp that ships
    does not go through a passed stress twice). Failed, and why, when none counts: what cannot be asked or read is a no, and so is any fail since."""
    rows = [(e.get("payload") or {}, epoch(e.get("date_created")), e) for e in keep_entries(lamp, api_entries(lamp, 10))]    # the other Macs' runs too
    before = os.path.join(lamp_dir(lamp), "before")
    files = [r[0] for r in records_here(lamp)] + [os.path.join(before, f) for f in (os.listdir(before) if os.path.isdir(before) else []) if f.endswith(".env")]
    rows += [(read_env(f), None, {}) for f in files]          # and what the backend does not have yet
    unnamed = None if boards(lamp, end0) else end0            # an entry that names no board is this one's only where no other has the name
    rows = [(p, seen, e, p.get("RESULT_UNSET_AT")) for p, seen, e in rows if p.get("MAC_END0", unnamed) == end0]
    first = {}                                                # when the backend had each run first: a lamp's own clock can be behind
    for p, seen, _, at in rows:
        if at and seen:
            first[at] = min(seen, first.get(at, seen))
    arm, cpu, bad = [], [], []
    for p, seen, e, at in rows:
        clocks = [t for t in (epoch(at), first.get(at) if at else seen) if t]
        s, c = p.get("SERVO_STRESS") or "", cpu_result(p)
        if not clocks or "kept" in s:                         # a kept one: the run it is from is on record too
            continue
        early, late = min(clocks), max(clocks)                # a pass is as old as it can be, a fail as new
        m, n = re.search(r"\(asked ([\d.]+) min\)", s), re.search(r"loaded \d+ % of (\d+) min", c)
        if s.startswith("PASS") and m and float(m[1]) >= FULL_MIN and "SERVO_STRESS_ALL" not in p:
            arm.append((early, p))
        if c.startswith("PASS") and n and int(n[1]) >= FULL_MIN:
            cpu.append((early, c, p))
        what = (e.get("note") or "") if e.get("overall") == "fail" and not s and not c else ""
        if s.startswith("FAIL") or re.search("servo|stress", what):
            bad.append((late, "arm", "the arm stress failed" if s else f"'{what[:40]}' failed"))
        if c.startswith("FAIL") or re.search("fan|burn", what):
            bad.append((late, "cpu", "the CPU stress failed" if c else f"'{what[:40]}' failed"))
        if (p.get("RESULT_UNSET") or "").startswith("FAIL: interrupted") and (p.get("FACTORY_4D") or "").startswith("PASS") and not s.startswith("PASS"):
            bad += [(late, k, "a run was cut short, perhaps in its stress,") for k in ("arm", "cpu")]
    now = time.time()
    for k, passed in (("arm", arm), ("cpu", cpu)):
        what = "arm" if k == "arm" else "CPU"
        since = max(passed, key=lambda r: r[0])[0] if passed else 0
        worse = max((b for b in bad if b[1] == k and b[0] >= since), default=None)
        if worse:
            raise Failed(f"{worse[2]} on {when(worse[0])}")
        if not passed:
            raise Failed(f"no full {what} stress with a PASS on record for this board")
        if since > now + 300:
            raise Failed(f"its last {what} stress with a PASS says {when(since)}: the lamp's clock was ahead, so its age is not known")
        if since < now - KEPT_DAYS * 86400:
            raise Failed(f"its last {what} stress with a PASS is of {when(since)}, not of the last {KEPT_DAYS} days")
    (at, p), (at_cpu, c, q) = max(arm, key=lambda r: r[0]), max(cpu, key=lambda r: r[0])
    poses = p.get("BODY_POSES") or ""
    rest = [re.search(r"--%s (\d+(?:,\d+)?)" % k, poses) for k in ("home", "folded-arm")]
    out = {"KEPT_BOARD": end0, "KEPT_AT": when(at), "KEPT_HAT": (p.get("HAT") or "").split(" ")[0],
           "KEPT_ARM": "v2" if (p.get("SERVO_STRESS_BODY") or "").startswith("v2") else "v1",
           "KEPT_REST": f"{rest[0][1].split(',')[0]},{rest[1][1]}" if all(rest) else "",      # head pitch, shoulder, elbow
           "KEPT_SERVO_CAL": re.sub(r" \(.*", "", p.get("SERVO_CAL") or ""),
           "KEPT_SERVO_FIRMWARE": p.get("SERVO_FIRMWARE") or "", "KEPT_SERVO_MAX_ACCEL": p.get("SERVO_MAX_ACCEL") or ""}
    gone = [k for k, v in out.items() if not v or "?" in v]
    if gone:
        raise Failed(f"the record of {when(at)} does not say its {', '.join(k[5:] for k in gone)}")
    out["SERVO_STRESS"] = f"{p['SERVO_STRESS']}; kept from {when(at)}, same board, servos and arm"
    out["SERVO_STRESS_CPU_RESULT"] = f"{c}; kept from {when(at_cpu)}, same board"
    out.update((k, v) for k, v in (("SERVO_STRESS_BODY", p.get("SERVO_STRESS_BODY")),
                                   ("SERVO_STRESS_CPU", q.get("SERVO_STRESS_CPU") or q.get("CPU_STRESS_AFTER_FAN_SWAP"))) if v)
    return "".join(f"{k}={v}\n" for k, v in out.items())


def tests_of(lamp):
    """Every test of one lamp, oldest first, from this Mac: the lamp's records and the backend's entries."""
    out = {}
    def add(key, where, **t):
        out.setdefault(key, dict(t, where=set()))["where"].add(where)
    def add_run(record, where):
        for m in MODES:
            r, at = record.get(f"RESULT_{m.upper()}"), record.get(f"RESULT_{m.upper()}_AT")
            if r:
                add((m, at), where, at=epoch(at) or 0, what=f"factory {m}", record=record,
                    overall="pass" if r == "PASS" else "partial" if r.startswith("PARTLY TESTED") else "fail",
                    why="" if r == "PASS" else re.sub(r"^FAIL:? *", "", r))
    for e in reversed(kept_entries(lamp)):
        p, note = e.get("payload") or {}, e.get("note") or ""
        done = last_mode(p)
        run = re.search(r"factory (unset|selftest)(?=$| \(history| record)", note)
        if run:                             # a run; one from before the kit sent its own carries no time of its own
            at = p.get(f"RESULT_{run[1].upper()}_AT")
            add((run[1], at) if at else e["id"], "backend", record=p, what=run[0], overall=e.get("overall", "?"),
                at=epoch(at) or epoch(p.get("SEEN_AT")) or epoch(e.get("started_at")) or 0,
                why="" if not done or e.get("overall") == "pass" else re.sub(r"^FAIL(?: unset)?:? *", "", done[1]))
        else:
            detail = p.get("result") or p.get("SEN63C") or ""
            add(e["id"], "backend", at=epoch(e.get("date_created")) or 0, what=note[:60], record=p,
                overall=e.get("overall", "?"), why=str(detail))
    base = lamp_dir(lamp)
    for path, _, _ in records_here(lamp):
        add_run(read_env(path), "Mac")
    for d in (os.path.join(base, "before"), base):
        for f in sorted(os.listdir(d)) if os.path.isdir(d) else []:
            for path in (os.path.join(d, f), os.path.join(d, f, "lamp-test/factory.env")):
                if path.endswith(".env") and os.path.isfile(path):
                    add_run(read_env(path), "Mac")
    return sorted(out.values(), key=lambda t: t["at"])


def when(at):
    return time.strftime("%Y-%m-%d %H:%M", time.localtime(at)) if at else "?"


def last_of(lamp):
    """(the last factory run, or the last test of a lamp with none; its last full record)."""
    tests = tests_of(lamp)
    runs = [t for t in tests if t["what"].startswith("factory ")]
    here = read_env(os.path.join(lamp_dir(lamp), "lamp-test/factory.env"))
    run = (runs or tests or [None])[-1]
    done = last_mode(here)
    record = here if here and (not run or (done and done[2] >= run["at"])) else (run or {}).get("record") or here
    return run, record


def lamps(args):
    out = []
    for lamp in sorted(os.listdir(RECORDS)) if os.path.isdir(RECORDS) else []:
        if not re.fullmatch(r"lamp-[0-9a-f]{4}", lamp):
            continue
        run, record = last_of(lamp)
        if (args.failed or args.passed) and (not run or run["overall"] != ("fail" if args.failed else "pass")):
            continue
        if args.since and (not run or time.strftime("%Y-%m-%d", time.localtime(run["at"])) < args.since):
            continue
        out.append((lamp, run, record))
    return out


def show_all(args):
    rows = sorted(lamps(args), key=lambda r: r[1]["at"] if r[1] else 0)
    for lamp, run, record in rows:
        if run:
            note = "" if run["what"].startswith("factory ") else f"({run['what']}) "
            print(f"{lamp}  {run['overall']:<7}  {when(run['at'])}  build {record.get('BUILD', '?'):<6} "
                  f"{'+'.join(sorted(run['where'])):<12} {note}{run['why'][:90]}")
        else:
            print(f"{lamp}  no test on record")
    runs = [r[1]["overall"] if r[1] else "none" for r in rows]
    print(f"{len(rows)} lamps: " + ", ".join(f"{runs.count(k)} {k}" for k in ("pass", "fail", "partial", "none") if k in runs))


def show_lamp(lamp):
    tests = tests_of(lamp)
    if not tests:
        print(f"results: nothing about {lamp} on this Mac (results.py pull fetches the backend's)")
        return 1
    for t in tests:
        print(f"{when(t['at'])}  {t['overall']:<7}  {t['what']:<20}  {'+'.join(sorted(t['where'])):<12} {t['why'][:140]}")
    print()
    for k, v in sorted(last_of(lamp)[1].items()):
        print(f"{k}={v}")
    return 0


def show_keys(args):
    keys = [k.strip().upper() for k in args.key.split(",")]
    for lamp, _, record in lamps(args):
        if any(k in record for k in keys):
            print(f"{lamp}  " + "  ".join(f"{k}={record.get(k, '-')}" if len(keys) > 1 else record.get(k, "-") for k in keys))
    return 0


def main():
    ap = argparse.ArgumentParser(description="Every lamp's test results (see the header).")
    ap.add_argument("what", nargs="?", help="save, pull, boards, stress, or a lamp's ID")
    ap.add_argument("rest", nargs="*", help="save: ID [IP]; boards: ID [END0]; stress: ID END0")
    ap.add_argument("--key")
    ap.add_argument("--fail", dest="failed", action="store_true")
    ap.add_argument("--pass", dest="passed", action="store_true")
    ap.add_argument("--since", metavar="YYYY-MM-DD")
    args = ap.parse_args()
    def lamp_name(t):
        m = re.fullmatch(r"(?:lamp-)?([0-9a-f]{4})", t.lower())
        return f"lamp-{m[1]}" if m else ap.error(f"'{t}' is not a lamp's ID (four hex digits)")
    if args.what == "save":
        if not 1 <= len(args.rest) <= 2:
            ap.error("save ID [IP]")
        return save(lamp_name(args.rest[0]), args.rest[1] if len(args.rest) > 1 else None)
    if args.what == "pull":
        try:
            pull()
        except Failed as e:
            print(f"results: {e}", file=sys.stderr)
            return 2
        return 0
    if args.what == "stress":
        if len(args.rest) != 2:
            ap.error("stress ID END0")
        try:
            print(stress_on_record(lamp_name(args.rest[0]), args.rest[1]), end="")
        except Failed as e:
            print(e, file=sys.stderr)
            return 1
        return 0
    if args.what == "boards":
        if not 1 <= len(args.rest) <= 2:
            ap.error("boards ID [END0]")
        print(",".join(boards(lamp_name(args.rest[0]), args.rest[1] if len(args.rest) > 1 else None)))
        return 0
    if args.what:
        return show_lamp(lamp_name(args.what))
    return show_keys(args) if args.key else show_all(args)


if __name__ == "__main__":
    sys.exit(main())
