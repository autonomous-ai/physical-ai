#!/usr/bin/env python3
"""The lamp's own nights over a made-up month kept as Brain v3 keeps it, and every page entry beside the lines it came from.

    night_pages.py PAI_MEMORY PAI_VOICE BROKER LINES OUT [DAYS]

LINES is `lines.jsonl` of `memory-arms/harder.py` (nobody in it is real). Each line is kept with the room, with who said it;
every twentieth without a speaker, as a voice nobody saw. DAYS (10) days from the first are then read, each person's, by
`pai-voice probe-tools ... --nightly`: the voice's own night, its prompt and its model. BROKER is `http://127.0.0.1:PORT/v1`,
`memory-arms/broker.py` of whoever holds the key: the key stays there, and this script and `pai-voice` have a made-up one.

OUT/pages.md is to be read: is each entry right by its lines, and is it about the person whose page it stands on?
OUT/pages.jsonl is the same for a program. The counts printed are what a program can tell: entries that rest on another
person's line, or on a line of nobody's, which must both be 0. Nothing here says that an entry is right."""
import collections, datetime, json, os, socket, sqlite3, subprocess, sys, tempfile, time

DAY = 86_400_000
NOBODY = "nobody known"
AS_ON_THE_LAMP = {"PAI_MEMORY_NIGHTLY_PATTERNS": "on", "PAI_MEMORY_NIGHTLY_FEELINGS": "on"}  # pai-voice.service: what its night asks for


def ask(door, body):
    with socket.socket(socket.AF_UNIX) as line:
        line.connect(door)
        line.sendall(json.dumps(body).encode() + b"\n")
        line.shutdown(socket.SHUT_WR)
        return json.loads(b"".join(iter(lambda: line.recv(1 << 20), b"")).splitlines()[0])


def exchanges(lines):
    """Each line of a person's with the lamp's answer to it, if the next line is one."""
    for one, after in zip(lines, lines[1:] + [{"who": None}]):
        if one["who"] != "lamp":
            yield one, after["text"] if after["who"] == "lamp" else ""


def written(store, ids):
    """Every page entry in the store: whose page, what, and the lines at its roots with who said each."""
    db = sqlite3.connect(f"file:{store}?mode=ro", uri=True)
    names = {**{person: name for name, person in ids.items()}, None: NOBODY}
    rows = db.execute("SELECT e.rid,e.person,n.night,n.kind,e.text FROM nightly_items n JOIN entries e ON e.rid=n.rid ORDER BY e.rid").fetchall()
    for rid, person, night, kind, text in rows:
        roots = db.execute("""WITH RECURSIVE up(rid) AS (SELECT parent FROM sources WHERE child=? UNION SELECT s.parent FROM sources s JOIN up ON s.child=up.rid)
            SELECT coalesce(s.speaker, nullif(e.person,'everyone')), e.heard FROM up JOIN entries e USING (rid) LEFT JOIN speakers s USING (rid)
            WHERE e.kind='exchange' ORDER BY e.rid""", (rid,)).fetchall()
        yield {"rid": rid, "page": names[person], "night": night, "kind": kind, "text": text,
               "from": [{"who": names.get(who, who), "words": words} for who, words in roots]}
    db.close()


def main(memory, voice, broker, month, out, days="10"):
    os.umask(0o077)
    os.makedirs(out)
    out = os.path.abspath(out)
    key, config = os.path.join(out, "no.key"), os.path.join(out, "second.json")
    with open(key, "w") as file:
        file.write("made-up-the-broker-has-the-real-one")
    with open(config, "w") as file:
        json.dump({"llm_base_url": "https://llm.example.invalid/v1", "llm_model": "m", "llm_credential_file": key, "deepseek_base_url": broker}, file)
    lines = [json.loads(line) for line in open(month, encoding="utf-8")]
    ids = {name: f"p-{n:016x}" for n, name in enumerate(sorted({line["who"] for line in lines} - {"lamp"}), 1)}
    shift = (int(time.time() * 1000) // DAY - 1 - lines[-1]["at_ms"] // DAY) * DAY  # the month ends yesterday: every day of it is over
    door = os.path.join(tempfile.mkdtemp(prefix="np-", dir="/tmp"), "s")  # a socket's path is short
    log = open(os.path.join(out, "memory.log"), "w")
    server = subprocess.Popen([memory, "--dir", os.path.join(out, "store"), "--socket", door, "--zone", "system", "--memory-days"], stdout=log, stderr=log)
    try:
        for _ in range(200):
            if os.path.exists(door) and os.path.exists(os.path.join(os.path.dirname(door), "ready")):
                break
            time.sleep(0.05)
        talk = collections.defaultdict(set)
        for n, (one, answer) in enumerate(exchanges(lines), 1):
            at = one["at_ms"] + shift
            line = {"op": "append", "at_unix_ms": at, "heard": one["text"], "said": answer}
            if n % 20:
                line["speaker"] = ids[one["who"]]
                talk[time.strftime("%Y-%m-%d", time.localtime(at / 1000))].add(one["who"])
            if ask(door, line)["ok"] is not True:
                sys.exit("night_pages: the memory refused a line")
        found, ends = {}, collections.Counter()
        store = os.path.join(out, "store", "memory-days.sqlite3")
        env = {**os.environ, **AS_ON_THE_LAMP, "PAI_VOICE_LOOPBACK_SERVICES": "on"}
        with open(os.path.join(out, "nights.log"), "w") as nights:
            for day in sorted(talk)[:int(days)]:
                for name in sorted(talk[day]):
                    ran = subprocess.run([voice, "probe-tools", "-", config, "--nightly", "--socket", door, "--person", ids[name], "--day", day],
                                         stdout=subprocess.PIPE, stderr=nights, text=True, env=env)
                    nights.write(ran.stdout)
                    looks = [line for line in ran.stdout.splitlines() if line.startswith("day ")]
                    unread = any("ended Un" in line for line in looks)  # Unread, Unanswered: the model gave nothing to keep
                    ends["not read" if ran.returncode or not any("accepted" in line for line in looks) else "read in part" if unread else "read"] += 1
                    # Now, not at the end: a plan's day may pass, and an entry may give way to a newer one.
                    found.update((entry["rid"], entry) for entry in written(store, ids))
            # Then each whole week of those days, as its text is told to them: only a week that is over has one.
            read = sorted(talk)[:int(days)]
            for monday in sorted({datetime.date.fromisoformat(day) - datetime.timedelta(datetime.date.fromisoformat(day).weekday()) for day in read}):
                if str(monday + datetime.timedelta(6)) > read[-1]:
                    continue
                for name in sorted({who for day in read if str(monday) <= day for who in talk[day]}):
                    ran = subprocess.run([voice, "probe-tools", "-", config, "--nightly", "--socket", door, "--person", ids[name], "--chapters", "--week", str(monday)],
                                         stdout=subprocess.PIPE, stderr=nights, text=True, env=env)
                    nights.write(ran.stdout)
            found.update((entry["rid"], entry) for entry in written(store, ids))
    finally:
        server.terminate()
        server.wait()
    kinds, others, nobodys = collections.Counter(), 0, 0
    with open(os.path.join(out, "pages.jsonl"), "w", encoding="utf-8") as rows, open(os.path.join(out, "pages.md"), "w", encoding="utf-8") as page:
        page.write("| # | page of | kind | what the night wrote | the lines it came from | right? | about them? |\n|---|---|---|---|---|---|---|\n")
        for n, entry in enumerate(found.values(), 1):
            said_by = {line["who"] for line in entry["from"]}
            others += bool(said_by - {entry["page"], NOBODY})
            nobodys += NOBODY in said_by
            kinds[entry["kind"]] += 1
            rows.write(json.dumps(entry, ensure_ascii=False) + "\n")
            came = "<br>".join(f"{line['who']}: {line['words']}" for line in entry["from"][:8])
            page.write(f"| {n} | {entry['page']} | {entry['kind']} | {entry['text']} | {came} |  |  |\n".replace("\n", " ").rstrip() + "\n")
    print(json.dumps({"days of one person": dict(ends), "entries": len(found), "kinds": kinds, "resting on another person's line": others,
                      "resting on nobody's line": nobodys, "with no line at all": sum(not e["from"] for e in found.values())}))


if __name__ == "__main__":
    if len(sys.argv) not in (6, 7):
        sys.exit(__doc__)
    main(*sys.argv[1:])
