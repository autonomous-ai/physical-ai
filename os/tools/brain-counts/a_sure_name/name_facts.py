#!/usr/bin/env python3
"""Every name the sound was sure of: what became of it, and what was measured at that moment that nobody is told.

    python3 -B -I name_facts.py [--from HH:MM] [--to HH:MM] RUN...

RUN: a folder with bus.jsonl(.gz), a line {"t": topic, "at": unix ms, "b": body}, or a file of `pai-bus record`. Topics: name/heard, hearing/line,
call/verdict, ears/level, mind/decision, act/progress; world/state and speaker/played if they are there. If a cases.jsonl(.gz) lies beside it
(a list played by our Mac), a call that was being played then is a real one, whatever was read. It prints counts and numbers, no word anybody said.

A name is one hearing (`name/heard`'s `hearing`) that reached 0.9. It is laid to the line it lies in, and is one of
  read      the name stands in a reading of that line (the last one is the better one)
  not read  the line has words, and the name isn't in them
  no words  no line, or none with words
The facts, each from the lamp's own record:
  loud      the loudest 100 ms from 0.7 s before its first sign to 0.3 s after it, in dB over the room's own quiet
  over_talk the same, over the loudest of the 4 s before that: the talk around it, or nothing
  into      ms from the line's first speech to the first sign: small, if it is the first thing said
  usual     its line's loudness over the middle one of the same voice's lines before it, in dB: a call is said louder than one speaks
  others    how many of the same voice's last five lines were for somebody else, of 1
  alone     ms of quiet (under 6 dB over the room) before it
"How well it parts them" is, of 100 pairs of one `read` and one `not read`, in how many the first has more; 50 is no use, 0 and 100 are the best."""
import argparse, bisect, collections, datetime, gzip, importlib.util, json, os, re

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("slow", os.path.join(HERE, "..", "slow_answers", "slow.py"))
S = importlib.util.module_from_spec(spec)
spec.loader.exec_module(S)
S.WANTED = ("name/heard", "hearing/line", "call/verdict", "ears/level", "mind/decision", "act/progress", "world/state", "speaker/played")
NAME = re.compile(r"\blamp\b", re.I)
SURE, QUIET_DB = 0.9, 6
FACTS = ("loud", "over_talk", "into", "usual", "others", "alone")
GROUPS = ("read", "not read", "no words")


def names(told, played=()):
    """Each sure name with its group, what became of it and its facts. `played`: (from, to) of each call our Mac played, unix ms."""
    told = sorted(told, key=lambda one: one[0])
    clocks = [(at, at * 1000 - body["at_us"]) for at, topic, body in told if topic in ("call/verdict", "act/progress") and body.get("at_us")]
    if not clocks:
        return []
    times = [at for at, _ in clocks]

    def offset(at):
        here = bisect.bisect(times, at)
        some = sorted(clock for _, clock in clocks[max(0, here - 10):here + 10])
        return some[len(some) // 2]

    heard, lines, levels, faces, decided, spoken = {}, {}, [], [], {}, set()
    for at, topic, body in told:
        if topic == "name/heard" and body.get("hearing"):
            one = heard.setdefault(body["hearing"], {"at": at, "score": 0})
            one["score"] = max(one["score"], body.get("score") or 0)
        elif topic == "hearing/line" and body.get("line") and not body.get("since_name"):
            line = lines.setdefault(body["line"], {"start": None, "end": None, "read": [], "dB": None, "voice": None, "verdict": None})
            line["start"] = line["start"] or body.get("start_us")
            sound = body.get("sound") or {}
            if line["start"] and sound.get("for_ms") is not None:
                line["end"] = line["start"] + sound["for_ms"] * 1000
            line["dB"], line["voice"] = sound.get("over_room_db", line["dB"]), sound.get("voice", line["voice"])
            if body.get("words"):
                line["read"].append(bool(NAME.search(body["words"])))
        elif topic == "call/verdict" and body.get("settled") and body.get("line") in lines:
            lines[body["line"]]["verdict"] = body
        elif topic == "ears/level":
            if body.get("floor_db") is not None:
                levels.append((at * 1000 - offset(at), body["level_db"] - body["floor_db"], bool(body.get("own_voice"))))
        elif topic == "world/state" and "facing_lamp" in body:
            faces.append((at * 1000 - offset(at), body["facing_lamp"]))
        elif topic == "mind/decision" and body.get("cause") == "line":
            for name in [body["cause_id"], *body.get("also", [])]:
                decided.setdefault(body["id"], name)
        elif topic == "act/progress" and body.get("kind") == "speech" and body.get("status") == "started" and body.get("cause"):
            spoken.add(body["cause"])
    answered = {decided.get(cause, cause) for cause in spoken}
    when = [us for us, *_ in levels]
    looked = [us for us, _ in faces]
    ordered = sorted((line for line in lines.items() if line[1]["start"]), key=lambda one: one[1]["start"])

    def loudest(a, b):
        some = [db for _, db, _ in levels[bisect.bisect_left(when, a):bisect.bisect_right(when, b)]]
        return max(some) if some else None

    out = []
    for first, one in sorted(heard.items()):
        if one["score"] < SURE:
            continue
        # The line it lies in: the name can be the first thing said, up to a second and a half before the line begins.
        near = [(name, line) for name, line in ordered if line["start"] - 1_500_000 <= first <= max(line["end"] or line["start"], line["start"] + 500_000) + 300_000]
        name, line = min(near, key=lambda found: abs(found[1]["start"] - first), default=(None, None))
        words = bool(line and line["read"])
        group = "no words" if not words else "read" if any(line["read"]) else "not read"
        now = bisect.bisect(when, first)
        facts = dict.fromkeys(FACTS)
        facts["loud"] = loudest(first - 700_000, first + 300_000)
        around = loudest(first - 4_700_000, first - 700_000)
        facts["over_talk"] = None if None in (facts["loud"], around) else facts["loud"] - around
        back = bisect.bisect_left(when, first - 700_000)
        while back > 0 and levels[back - 1][1] < QUIET_DB and first - when[back - 1] < 30_000_000:
            back -= 1
        facts["alone"] = (first - 700_000 - when[back]) / 1000 if when and back < len(when) and when[back] <= first - 700_000 else 0 if when else None
        if line:
            facts["into"] = (first - line["start"]) / 1000
            same = [other for _, other in ordered if line["voice"] is not None and other["voice"] == line["voice"] and other["start"] < line["start"]]
            loud = sorted(other["dB"] for other in same if other["dB"] is not None)
            facts["usual"] = line["dB"] - loud[len(loud) // 2] if loud and line["dB"] is not None else None
            judged = [other["verdict"] for other in same if other["verdict"]][-5:]
            facts["others"] = sum(not said["called"]["open"] for said in judged) / len(judged) if judged else None
        said = line and line["verdict"]
        became = "no line" if not line else "not judged" if not said else f"called by {said['called'].get('why')}" if said["called"]["open"] else f"for {said.get('said_to') or 'nobody'}"
        face = [facing for _, facing in faces[max(0, bisect.bisect(looked, first) - 1):bisect.bisect(looked, first + 500_000)]]
        wall = (first + offset(one["at"])) / 1000
        out.append({"at": one["at"], "hearing": first, "line": name, "group": group, "better": bool(line and line["read"] and line["read"][-1]), "became": became,
                    "answered": name in answered, "own": any(own for _, _, own in levels[max(0, now - 7):now + 3]), "facing": bool(face and max(face)) if face else None,
                    "real": any(a - 300 <= wall <= b + 300 for a, b in played) if played else None, **facts})
    return out


def parts(more, less):
    """Of 100 pairs, in how many the first has more; a tie is half of one."""
    if not more or not less:
        return None
    less = sorted(less)
    won = sum((bisect.bisect_left(less, one) + bisect.bisect_right(less, one)) / 2 for one in more)
    return 100 * won / (len(more) * len(less))


def row(values):
    values = sorted(values)
    return f"{values[len(values) // 4]:.0f} / {values[len(values) // 2]:.0f} / {values[3 * len(values) // 4]:.0f} ({len(values)})" if values else "-"


def tell(name, some, a="read", b="not read", of=lambda one: one["group"]):
    out = [f"## {name}: {len(some)} sure names", "", "| | names | in the better words | for somebody else | called, and answered aloud | called, no answer aloud | no verdict | into its own voice | somebody faced it |", "|---|" + "---:|" * 8]
    for group in GROUPS:
        of_it = [one for one in some if one["group"] == group]
        called = [one for one in of_it if one["became"].startswith("called")]
        out.append(f"| {group} | {len(of_it)} | {sum(one['better'] for one in of_it)} | {sum(one['became'].startswith('for ') for one in of_it)} | {sum(one['answered'] for one in called)} | "
                   f"{sum(not one['answered'] for one in called)} | {sum(one['became'] in ('no line', 'not judged') for one in of_it)} | {sum(one['own'] for one in of_it)} | {sum(bool(one['facing']) for one in of_it)} of {sum(one['facing'] is not None for one in of_it)} |")
    out += ["", "| how it was settled | " + " | ".join(GROUPS) + " |", "|---|" + "---:|" * 3]
    for became in sorted({one["became"] for one in some}):
        out.append(f"| {became} | " + " | ".join(str(sum(one["became"] == became and one["group"] == group for one in some)) for group in GROUPS) + " |")
    out += ["", f"| a quarter under / the middle / a quarter over (how many) | {a} | {b} | how well it parts them |", "|---|---:|---:|---:|"]
    # Its own voice makes the room loud and is nobody's.
    clean = [one for one in some if not one["own"]]
    for fact in FACTS:
        left, right = ([one[fact] for one in clean if of(one) == group and one[fact] is not None] for group in (a, b))
        well = parts(left, right)
        out.append(f"| {fact} | {row(left)} | {row(right)} | {'-' if well is None else f'{well:.0f}'} |")
    return out


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins")
    asks.add_argument("--to", dest="ends")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    told, played = [], []
    for run in args.runs:
        told += list(S.rows(run))
        for cases in (os.path.join(run, "cases.jsonl"), os.path.join(run, "cases.jsonl.gz")):
            if os.path.isdir(run) and os.path.exists(cases):
                with (gzip.open(cases, "rt") if cases.endswith(".gz") else open(cases)) as file:
                    for text in file:
                        played += [(said["from"], said["to"]) for said in json.loads(text).get("said") or [] if isinstance(said, dict) and said.get("from") and said.get("to") and NAME.search(said.get("words") or "")]
    had = collections.Counter(topic for _, topic, _ in told)
    print(f"read: {dict(had)}; calls played by our Mac {len(played)}")
    some = names(told, played)
    if not some:
        print("no sure name in it")
        return
    day = datetime.datetime.fromtimestamp(some[-1]["at"] / 1000, S.ZONE).date()
    at = lambda text: datetime.datetime.combine(day, datetime.time.fromisoformat(text)).replace(tzinfo=S.ZONE).timestamp() * 1000
    begins, ends = at(args.begins) if args.begins else 0, at(args.ends) if args.ends else float("inf")
    some = [one for one in some if begins <= one["at"] < ends]
    print("\n".join(tell(f"{args.begins or 'from the first'} to {args.ends or 'the last'}", some)))
    if played:
        print()
        only = [one for one in some if one["group"] == "not read"]
        print("\n".join(tell("by what our Mac played; those without the name in the words alone", only, "a call was playing", "none was", lambda one: "a call was playing" if one["real"] else "none was")))
    print("\nthose without the name in the words that were called:")
    for one in some:
        if one["group"] == "not read" and one["became"].startswith("called"):
            print(f"  {S.clock(one['at'])}  {one['became']}, {'answered' if one['answered'] else 'no answer aloud'}   " + " ".join(f"{fact} {one[fact]:.1f}" for fact in FACTS if one[fact] is not None) + f"   {str(one['line'])[-22:]}")


if __name__ == "__main__":
    main()
