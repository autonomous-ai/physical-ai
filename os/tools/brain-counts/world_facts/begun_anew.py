#!/usr/bin/env python3
"""`pai-world` begins anew: what stood in `world/state` right before, and doesn't stand there after?

    python3 -B -I begun_anew.py [--from HH:MM] [--to HH:MM] [--silent-under S] [--after 1,10,60] [--every 600] [--each] [--where] FILE...        begun_anew.py --test

FILE: a record with `world/state`, plain, gz or xz, a row `{"t", "at", "b"}` or as `pai-bus record` has it; a scene's messages as well. No model. It prints paths, counts and seconds, and no value: no word and no name.

It began anew where the state's own number `seq` falls. The last state before is laid beside the first at or after 1, 10 and 60 s behind the first new one, field by field:
  kept     the field is there with the same value
  other    it is there with another value
  gone     it isn't there, or is null, an empty list or an empty text
Of a list each entry is a field of its own, found again by what names it (NAMED), wherever it stands in the list. **An entry may come back under another name:** so beside each list stands how many entries it has after, of 100 before.
Is that near 100 with all of them gone, they were most likely named anew and not lost. Whatever only tells how long ago something was, or counts up, is left out (AGES): it is another value each time.

**The control.** Much changes within a minute by itself: somebody stops talking, an old entry falls out of a list. So the same is done where nothing began anew, every ten minutes, with the same time between. **Lost by the
restart is only what goes oftener than there.** Each path stands with both shares, and is named as lost where 60 s behind the restart it is gone in at least two restarts and in twice as large a share as in the control.

**What else began anew?** The record of one topic can't say. As a build is laid the world is silent for 16 s and more, and every other program begins anew too; what is gone then may be another's to keep. By `systemctl restart` alone it was 1.5 to 3.2 s (30 December). So
`--silent-under 5` counts only those, and they are what `pai-world` itself is held to.

**A play is short:** `--after 1,5,15 --every 20` looks sooner and takes a control every twenty seconds; give it the plays with nothing gone as well, as the control.

`--where`: of each list, what went as its oldest entry, which a full list does for every new one, and what went though older ones stayed. An entry without a time goes by its
place: at either end of the list it counts as the oldest.

**The bar, for "begins anew without losing one" (the PM, 8250042919): no path is lost.** `other` stands beside it and is for a reader: a `since_us` that begins anew says that somebody has only just come."""
import argparse, base64, bisect, collections, datetime, gzip, json, lzma, os, re, sys, tempfile

ZONE = datetime.timezone(datetime.timedelta(hours=7))
AFTER = [1, 10, 60]
EVERY_S, AWAY_S = [600], 180
SEQ = re.compile(rb'"seq":(\d+)')
# What names an entry of a list, the first of these that it has.
NAMED = (("face", "n"), ("ref",), ("ask",), ("id",), ("track",), ("person",), ("name",), ("app",), ("skill",), ("part",), ("line",), ("what",), ("kind",))
AGES = re.compile(r"((^|_)(ago|age|left)(_s|_ms)?|^at_ms|^seq|^stamp|^here_s|^away_s|^for_s|^watching_s|^n_since)$")
UNSET = (None, "", [], {})


def opened(path):
    with open(path, "rb") as file:
        first = file.read(6)
    return (gzip.open if first[:2] == b"\x1f\x8b" else lzma.open if first == b"\xfd7zXZ\x00" else open)(path, "rb")


def states(path):
    """(ms, the state's bytes) of each `world/state`, unparsed: a day of them is large."""
    with opened(path) as rows:
        for row in rows:
            if b'"world/state"' not in row[:900]:
                continue
            try:
                one = json.loads(row)
            except ValueError:
                continue
            if "header" in one:
                if one["header"].get("topic") == "world/state":
                    yield one["header"]["at_unix_ms"], base64.b64decode(one["payload_b64"])
            elif one.get("t") == "world/state" and "b" in one:
                # What else names the topic is the recorder's: its declaration, that some came late.
                yield one["at"], json.dumps(one["b"], separators=(",", ":")).encode()


def number(raw):
    found = SEQ.findall(raw)
    if len(found) == 1:
        return int(found[0])
    return json.loads(raw).get("seq", 0)


def name_of(entry):
    for way in NAMED:
        value = entry
        for key in way:
            value = value.get(key) if isinstance(value, dict) else None
        if value not in UNSET:
            when = entry.get("at_us") or entry.get("since_us") if way[-1] in ("what", "kind") else ""
            return f"{way[-1]}={value}@{when}"
    return json.dumps(entry, sort_keys=True)


def fields(value, path="", shown=""):
    """{path with each entry's name: (path as printed, value)}"""
    out = {}
    if isinstance(value, dict):
        for key, one in value.items():
            if not AGES.search(key):
                out.update(fields(one, f"{path}.{key}", f"{shown}.{key}"))
    elif isinstance(value, list) and value and all(isinstance(one, dict) for one in value):
        for one in value:
            its = f"{path}[{name_of(one)}]"
            out[its] = (f"{shown}[]", True)
            out.update(fields(one, its, f"{shown}[]"))
    elif value not in UNSET:
        out[path] = (shown, json.dumps(value, sort_keys=True))
    return {key.lstrip("."): (name.lstrip("."), one) for key, (name, one) in out.items()}


def beside(before, after):
    """{path as printed: [kept, other, gone]}"""
    was, now, out = fields(json.loads(before)), fields(json.loads(after)), collections.defaultdict(lambda: [0, 0, 0, 0])
    for key, (name, _) in now.items():
        if key.endswith("]"):
            out[name][3] += 1
    lost = [key for key in was if key.endswith("]") and key not in now]
    for key, (name, value) in was.items():
        # An entry that is gone is one thing gone, and not each of its fields as well.
        if any(key.startswith(one + ".") for one in lost):
            continue
        out[name][2 if key not in now else 0 if now[key][1] == value else 1] += 1
    return out


def looked(path, since, until):
    """[(restart or control, ms of the last before, [the state at each of AFTER])]"""
    all_, last = [], None
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M")
    restarts, controls, waiting, next_control = [], [], [], None
    for at, raw in states(path):
        if (since and clock(at) < since) or (until and clock(at) >= until):
            continue
        seq = number(raw)
        if last and seq < last[2]:
            one = {"before": last[1], "at": last[0], "from": at, "gap": (at - last[0]) / 1000, "after": []}
            restarts.append(one)
            waiting = [other for other in waiting if other in restarts] + [one]
            next_control = at + min(AWAY_S, EVERY_S[0]) * 1000
        elif last and (next_control is None or at >= next_control):
            one = {"before": last[1], "at": last[0], "from": at, "gap": (at - last[0]) / 1000, "after": []}
            controls.append(one)
            waiting.append(one)
            next_control = at + EVERY_S[0] * 1000
        for one in waiting:
            while len(one["after"]) < len(AFTER) and at >= one["from"] + AFTER[len(one["after"])] * 1000:
                one["after"].append(raw)
        waiting = [one for one in waiting if len(one["after"]) < len(AFTER)]
        last = (at, raw, seq)
    # A second restart within the minute, or the record's end: that one can't be told.
    whole = lambda some: [one for one in some if len(one["after"]) == len(AFTER)]
    starts = [one["from"] for one in restarts]
    clean = lambda one: not any(one["from"] < at <= one["from"] + AFTER[-1] * 1000 for at in starts)
    return [one for one in whole(restarts) if clean(one)], [one for one in whole(controls) if clean(one)], len(restarts)


def summed(some):
    """{path: at each of AFTER [kept, other, gone], in how many of `some` it was gone at the last}"""
    out = collections.defaultdict(lambda: [[0, 0, 0, 0] for _ in AFTER] + [0])
    for one in some:
        for nth, raw in enumerate(one["after"]):
            for path, counts in beside(one["before"], raw).items():
                for at in range(4):
                    out[path][nth][at] += counts[at]
                out[path][len(AFTER)] += nth == len(AFTER) - 1 and counts[2] > 0
    return out


def lists(value, path=""):
    """{path of each list of entries: [(its entry's name, its time, its kind)], in the list's order}. Two entries of one line have its `ref` both, so
    the name here has the kind and the time as well. Time None: what a look found, which has places of its own in front and doesn't give way with its age."""
    out = {}
    if isinstance(value, dict):
        for key, one in value.items():
            out.update(lists(one, f"{path}.{key}".lstrip(".")))
    elif isinstance(value, list) and value and all(isinstance(one, dict) for one in value):
        when = lambda one: one.get("at_us") or one.get("since_us") or 0
        out[path + "[]"] = [(f"{name_of(one)}|{one.get('kind')}|{one.get('at_us')}", None if one.get("found") else when(one), str(one.get("kind") or "-") + " found" * bool(one.get("found")), one.get("n")) for one in value]
    return out


def where(some):
    """{list: its entries before, after, new ones, gone as the oldest, gone though older ones stayed: {kind: how many}}, at the last of AFTER"""
    out = {}
    for one in some:
        was, now = lists(json.loads(one["before"])), lists(json.loads(one["after"][-1]))
        for path, entries in was.items():
            there, names = {name for name, *_ in now.get(path, [])}, {name for name, *_ in entries}
            back = set(json.loads(one["after"][-1]).get("happened", {}).get("taken_back") or []) if path == "happened.entries[]" else set()
            row = out.setdefault(path, [0, 0, 0, 0, collections.Counter()])
            row[0], row[1], row[2] = row[0] + len(entries), row[1] + len(now.get(path, [])), row[2] + len(there - names)
            left = [at for name, at, *_ in entries if name in there and at is not None]
            newer = [at for name, at, *_ in now.get(path, []) if name not in names and at is not None]
            stays = [nth for nth, (name, *_) in enumerate(entries) if name in there]
            for nth, (name, at, kind, n) in enumerate(entries):
                if name not in there:
                    # Where none stayed, the newer ones took the place of all.
                    oldest = at is not None and at < min(left or newer or [0]) if at else (not stays and bool(newer)) or (bool(stays) and not stays[0] < nth < stays[-1])
                    row[3] += oldest
                    if not oldest:
                        row[4][kind + (" taken back" if n in back else "")] += 1
    return out


def told_where(restarts, controls):
    its, quiet = where(restarts), where(controls)
    lines = [f"| list, {AFTER[-1]} s on | entries before | after | new ones | gone as the oldest | gone though older ones stayed, by kind | *with no restart: before, new, oldest, others* |", "|---|---:|---:|---:|---:|---|---|"]
    for path, (before, after, new, oldest, others) in sorted(its.items()):
        if oldest or others:
            usual = quiet.get(path, [0, 0, 0, 0, {}])
            lines.append(f"| {path} | {before} | {after} | {new} | {oldest} | {', '.join(f'{kind} {many}' for kind, many in sorted(others.items())) or '0'} | {usual[0]}, {usual[2]}, {usual[3]}, {sum(usual[4].values())} |")
    return "\n".join(lines)


def share(counts, which):
    return counts[which] / sum(counts[:3]) if sum(counts[:3]) else 0.0


def table(restarts, controls):
    was, quiet = summed(restarts), summed(controls)
    rows, lost = [], []
    for path, (one, ten, minute, many) in was.items():
        if not sum(minute[:3]):
            continue        # A list that had nothing before.
        control = quiet.get(path, [[0, 0, 0, 0]] * len(AFTER))[len(AFTER) - 1]
        gone, usual = share(minute, 2), share(control, 2)
        is_lost = many >= min(2, len(restarts)) and gone > 0 and gone >= 2 * usual
        lost += [path] * is_lost
        same = not any(each[1] or each[2] for each in (one, ten, minute))
        rows.append((not is_lost, -gone, path, same, f"| {'**' + path + '**' if is_lost else path} | {sum(minute[:3])} | " + " | ".join(f"{100 * share(each, 2):.0f}" for each in (one, ten, minute))
                     + f" | {100 * usual:.0f} | {100 * share(minute, 1):.0f} | {100 * share(control, 1):.0f} | " + (f"{100 * share(minute, 3):.0f}" if path.endswith("[]") else "") + " |"))
    one, ten, last = AFTER
    head = (f"| field | stood before | gone after {one} s, of 100 | {ten} s | {last} s | *the same with no restart* | another value after {last} s | *the same with no restart* | entries after {last} s, of 100 before |\n"
            "|---|---:|---:|---:|---:|---:|---:|---:|---:|")
    changed = [row[4] for row in sorted(rows) if not row[3]]
    return "\n".join([head, *changed]), lost, len(rows) - len(changed)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--from", dest="since"), parser.add_argument("--to", dest="until"), parser.add_argument("--each", action="store_true"), parser.add_argument("--silent-under", type=float), parser.add_argument("files", nargs="+")
    parser.add_argument("--after", default="1,10,60"), parser.add_argument("--every", type=int, default=600)
    parser.add_argument("--where", action="store_true")
    asked = parser.parse_args()
    AFTER[:], EVERY_S[:] = [int(one) for one in asked.after.split(",")], [asked.every]
    restarts, controls, many = [], [], 0
    for path in asked.files:
        its, usual, all_ = looked(path, asked.since, asked.until)
        its = [one for one in its if asked.silent_under is None or one["gap"] < asked.silent_under]
        restarts, controls, many = restarts + its, controls + usual, many + all_
    print(f"it began anew {many} times, {len(restarts)} of them with {AFTER[-1]} s behind{f' and silent for under {asked.silent_under:g} s' if asked.silent_under else ''}; {len(controls)} moments without")
    if not restarts:
        print("NO VERDICT: no restart to look at")
        return
    if asked.each:
        for one in restarts:
            print(f"  {datetime.datetime.fromtimestamp(one['at'] / 1000, ZONE):%H:%M:%S}, nothing said for {one['gap']:.1f} s")
    text, lost, same = table(restarts, controls)
    print(text)
    print(f"{same} more fields stood there each time as before.")
    if asked.where:
        print(told_where(restarts, controls))
    if not controls:
        print("NO VERDICT: no moment without a restart to hold it against; a field that is gone may have gone by itself")
    elif lost:
        print(f"MISSED: {len(lost)} lost by beginning anew: {', '.join(sorted(lost))}")
    else:
        print("held: nothing is lost by beginning anew" + ("" if len(restarts) >= 10 else f", over {len(restarts)} restarts: fewer than ten, no verdict yet"))


def test():
    def state(seq, people, said, **more):
        return {"at_ms": seq, "seq": seq, "here": {"someone": bool(people), "since_us": more.get("since", 5)}, "people": [{"track": f"f{n}", "face": {"n": n}, "here_s": seq, "visit": {"id": f"v-{n}"}} for n in people],
                "happened": {"entries": [{"ref": ref, "kind": "heard", "at_us": 7} for ref in said]}, "room": "busy" if seq > 5 else None}

    def written(rows):
        file = tempfile.NamedTemporaryFile("w", suffix=".jsonl", delete=False)
        file.write("\n".join(json.dumps({"t": "world/state", "at": at, "b": body}) for at, body in rows))
        file.close()
        return file.name
    # One state a second for an hour. Whatever stands there stays, but each old entry falls out by itself; at two moments it begins anew without its people and with its room unknown.
    rows, seq = [], 100
    for second in range(3_600):
        seq += 1
        anew = second in (1_200, 2_400)
        seq = 1 if anew else seq
        since_anew = min((second - at for at in (1_200, 2_400) if second >= at), default=9_999)
        rows.append((1_767_160_000_000 + second * 1000 + (4_000 if second >= 1_200 else 0), state(seq, [] if since_anew < 90 else [1, 2], ["h-1", "h-2"] if since_anew > 5 else [], since=9 if second >= 1_200 else 5)))
    path = written(rows)
    restarts, controls, many = looked(path, None, None)
    assert (len(restarts), many) == (2, 2) and len(controls) >= 4, (len(restarts), many, len(controls))
    text, lost, _ = table(restarts, controls)
    assert sorted(lost) == ["people[]"], (lost, text)       # its lines are back within 10 s, its room within 5
    assert "| happened.entries[] | 4 | 100 | 0 | 0 | 0 | 0 | 0 | 100 |" in text, text
    assert "here.since_us" in text and "| 50 |" in text, text  # another since, the first time alone
    # Named anew: gone by its name, and as many stand there.
    named = beside(json.dumps({"timers": [{"id": "a"}, {"id": "b"}]}), json.dumps({"timers": [{"id": "c"}, {"id": "d"}]}))
    assert named["timers[]"] == [0, 0, 2, 2], named
    # With none begun anew there is nothing to say, and what is gone in both is not the restart's.
    os.unlink(path)
    one = fields({"a": [{"what": "x", "at_us": 1, "b": None}], "seq": 4, "left_ms": 1, "x_left_s": 2, "ago_ms": 5, "c": {"spoke_ms_ago": 3, "d": 0}})
    assert set(one) == {"a[what=x@1]", "a[what=x@1].what", "a[what=x@1].at_us", "c.d"}, one
    # A full list: two new ones came, the oldest went for one of them, and one from among the younger for the other.
    def full(refs):
        return json.dumps({"happened": {"entries": [{"ref": f"h-{n}", "kind": "act" if n == 3 else "heard", "at_us": n} for n in refs]}})
    gone = where([{"before": full([1, 2, 3, 4]), "after": [full([2, 4, 5, 6])]}])
    assert gone == {"happened.entries[]": [4, 4, 2, 1, {"act": 1}]}, gone
    # A part that is unwell for another reason by now is the same part.
    unwell = beside(json.dumps({"self": {"unwell": [{"part": "ears", "why": "x"}]}}), json.dumps({"self": {"unwell": [{"part": "ears", "why": "y"}]}}))
    assert unwell["self.unwell[]"] == [1, 0, 0, 1] and unwell["self.unwell[].why"] == [0, 1, 0, 0], unwell
    # What a look found stays in front with its own places; two entries of one line are two; one that was let go of on purpose says so.
    entry = lambda n, kind, **more: {"n": n, "ref": "h-1", "kind": kind, "at_us": n, **more}
    gone = where([{"before": json.dumps({"happened": {"entries": [entry(1, "found", found={"x": 1}), entry(2, "heard"), entry(3, "judged"), entry(4, "said"), entry(5, "heard")]}}),
                   "after": [json.dumps({"happened": {"entries": [entry(1, "found", found={"x": 1}), entry(3, "judged"), entry(5, "heard"), entry(6, "anew")], "taken_back": [4]}})]}])
    assert gone == {"happened.entries[]": [5, 4, 1, 1, {"said taken back": 1}]}, gone
    # Without a time by its place.
    acts = lambda asks: json.dumps({"self": {"last": [{"ask": ask} for ask in asks]}})
    gone = where([{"before": acts("abcd"), "after": [acts("bde")]}, {"before": acts("ab"), "after": [acts("cd")]}])
    assert gone == {"self.last[]": [6, 5, 3, 3, {"-": 1}]}, gone
    print("test: green")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
