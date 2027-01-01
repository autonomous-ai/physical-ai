#!/usr/bin/env python3
"""Somebody turned to the lamp and looked at it. Ten seconds later the clock asks again, and our Qwen says "no". Is the look over, or does a later question in the same turn say "looks at you" after all? No model is asked; numbers alone are printed.

    python3 -B a_no_ends_the_look.py --day YYYY-MM-DD --from HH:MM --to HH:MM FILE_OR_FOLDER...      the bus (`bus*.jsonl`) and the thinking's `day.*.jsonl`, packed or not
    python3 -B a_no_ends_the_look.py --test

Why: with the mouth's width on the bus the clock is silent, but not while somebody is known to be looking (`Faces::looking`, `face.rs`). Today a "no" doesn't end that: whoever glances once and works on with their face to the lamp is asked on every ten seconds.
If a "no" ended it, those questions would go, and with them each later "looks at you" that no new turn came before: that is what would be lost.

As the program has it: a look begins with "looks at you" behind a turn (`new: turned`), of whoever was `facing` then. It ends as the clock's answer says it again, as all of them are `turned: away`, or as the eyes have lost them.
An answer that failed says nothing. **Bars, before any run: lost 0;** under 20 looks with a "no" it says nothing.
**What a record can't show:** a question that wasn't put as the picture was the same, which the program takes for "they look on"; whether the "no" or the later "looks at you" was the right one; and a mouth, as no build in the record measures it."""
import argparse, base64, collections, datetime, glob, gzip, json, os, re, sys, tempfile  # noqa: E401

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPIC = re.compile(r'"(?:t|topic)"\s*:\s*"([^"]+)"')
AT_YOU = re.compile(r"\blooks at you\b", re.I)
LEAST = 20


def lines_of(path):
    with open(path, "rb") as plain:
        packed = plain.read(2) == b"\x1f\x8b"
    with (gzip.open if packed else open)(path, "rt", encoding="utf-8", errors="replace") as lines:
        try:
            yield from lines
        except EOFError:        # one still being written
            pass


def of_the_bus(text):
    """(when, {visit: (facing, away)}) of one `world/state`"""
    one = json.loads(text)
    at, world = (one["header"]["at_unix_ms"], json.loads(base64.b64decode(one["payload_b64"]))) if "payload_b64" in one else (one["at"], one["b"])
    people = {(her.get("visit") or {}).get("id"): (her.get("facing") is True, her.get("turned") == "away") for her in world.get("people") or []}
    people.pop(None, None)
    return at, people


def read(names, since, until):
    """What happened, in order: (when, "world", people) · (when, "asked", id, turned) · (when, "answered", id, "looks" | "no" | None)"""
    files = [path for name in names for path in (sorted(glob.glob(os.path.join(name, "*.jsonl*"))) if os.path.isdir(name) else [name])]
    out, last = [], None
    for path in files:
        for line in lines_of(path):
            try:
                if '"world/state"' in line[:600] or '"world/state"' in line[-300:]:
                    found = TOPIC.search(line[:600]) or TOPIC.search(line[-300:])
                    if found and found[1] == "world/state":
                        at, people = of_the_bus(line)
                        if since <= at < until and people != last:
                            out.append((at, 0, "world", people))
                            last = people
                elif '-face"' in line:
                    row = json.loads(line)
                    if not str(row.get("id")).endswith("-face") or not since <= row.get("at_ms", 0) < until:
                        continue
                    facts = row.get("facts") or {}
                    if row.get("what") == "asked":
                        out.append((row["at_ms"], 1, "asked", row["id"], facts.get("new") == "turned"))
                    elif row.get("what") == "answered":
                        text = (row.get("words") or {}).get("text") or ""
                        whole = facts.get("ended") == "whole" and text.strip()
                        out.append((row["at_ms"], 2, "answered", row["id"], None if not whole else "looks" if AT_YOU.search(text) else "no"))
            except (ValueError, KeyError, TypeError):
                continue
    return sorted(out, key=lambda one: one[:2])


def count(story):
    out, world, asked, look = collections.Counter(), {}, {}, None
    for _, _, what, *more in story:
        if what == "world":
            world = more[0]
            if look and all(world.get(visit, (False, True))[1] for visit in look["who"]):
                out["ended: away, or lost"] += 1
                look = None
        elif what == "asked":
            out["questions"] += 1
            asked[more[0]] = (more[1], {visit for visit, (facing, _) in world.items() if facing})
            if look and not more[1]:
                out["asked while a look went on"] += 1
                out["of these behind a no"] += look["no"]
        else:
            turned, who = asked.pop(more[0], (None, None))
            if turned is None or more[1] is None:
                out["no answer, or not asked here"] += 1
            elif turned:
                if more[1] == "looks":
                    if not who:
                        out["looks, and the world says of nobody that they face it"] += 1
                    elif not look:
                        out["looks"] += 1
                        look = {"who": who, "no": False}
                    elif look["no"]:
                        look["no"] = False      # A new turn finds them by itself: nothing behind it is lost.
            elif look and more[1] == "looks":
                out["said again at once" if not look["no"] else "LOST: said again behind a no"] += 1
                look = None
            elif look and not look["no"]:
                out["a no first"] += 1
                look["no"] = True
    return out


def show(out, hours):
    print(f"{hours:.1f} h\n\n| | all |\n|---|---:|")
    for name in ("questions", "looks", "looks, and the world says of nobody that they face it", "said again at once", "a no first", "LOST: said again behind a no", "ended: away, or lost", "asked while a look went on", "of these behind a no", "no answer, or not asked here"):
        print(f"| {name} | {out[name]} |")
    lost = out["LOST: said again behind a no"]
    said = "MISSED" if lost else "too few to say" if out["a no first"] < LEAST else "held"
    print(f"\n**A \"no\" may end the look: {said}.** Lost {lost}, allowed 0, of {out['a no first']} looks with a \"no\"; it would save {out['of these behind a no'] / hours:.0f} questions an hour")
    return said


def test():
    def record(looks):
        """Each: [what the clock's answers say], and whether they turn again behind the first"""
        bus, day, now, n = [], [], 1_000, 0
        def world(facing, turned):
            bus.append(json.dumps({"t": "world/state", "at": now, "b": {"people": [{"visit": {"id": "v1"}, "facing": facing, "turned": turned}]}}))
        def ask(new, text):
            nonlocal n
            n += 1
            day.append(json.dumps({"what": "asked", "id": f"r-{n}-face", "at_ms": now + 10, "facts": {"new": new}}))
            day.append(json.dumps({"what": "answered", "id": f"r-{n}-face", "at_ms": now + 900, "facts": {"ended": "whole" if text else "failed"}, "words": {"text": text}}))
        for answers in looks:
            world(True, "to")
            ask("turned", "them: looks at you")
            for answer in answers:
                now += 10_000
                ask("turned" if answer == "turns" else "another", "looks at you" if answer == "turns" else answer)
            now += 5_000
            world(False, "away")
            now += 5_000
            ask("another", "them: looks at you")     # Away: nobody is looking any more.
            now += 5_000
        return bus, day
    with tempfile.TemporaryDirectory() as folder:
        def counted(looks):
            bus, day = record(looks)
            with gzip.open(os.path.join(folder, "bus.jsonl"), "wt") as file:
                file.write("\n".join(bus) + "\n{broken \"world/state\"\n")
            with open(os.path.join(folder, "day.1.jsonl"), "w", encoding="utf-8") as file:
                file.write("\n".join(day) + "\n")
            return count(read([folder], 0, 10**12))
        out = counted([["looks at you (at the left)"], ["no", "looks at the screen", "no"], ["no", "looks at you"], ["no", "turns", "looks at you"], ["", "looks at you"], []])
        assert out["looks"] == 6 and out["said again at once"] == 3 and out["a no first"] == 3 and out["LOST: said again behind a no"] == 1, out
        assert out["ended: away, or lost"] == 2 and out["of these behind a no"] == 3, out
        assert show(out, 1) == "MISSED" and show(counted([["no"]] * 19), 1) == "too few to say" and show(counted([["no", "no"]] * 20), 1) == "held"
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("names", nargs="*")
    given.add_argument("--day")
    given.add_argument("--from", dest="begin")
    given.add_argument("--to")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    since, until = (int(datetime.datetime.fromisoformat(f"{given.day}T{time}").replace(tzinfo=ZONE).timestamp() * 1000) for time in (given.begin, given.to))
    until += 86_400_000 * (until < since)     # past midnight
    story = read(given.names, since, until)
    kinds = {one[2] for one in story}
    if not {"world", "asked"} <= kinds:
        sys.exit(f"this record has only {', '.join(sorted(kinds)) or 'nothing'} in that time: it needs the bus and the thinking's day")
    show(count(story), (until - since) / 3_600_000)


if __name__ == "__main__":
    main()
