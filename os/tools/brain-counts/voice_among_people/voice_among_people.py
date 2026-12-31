#!/usr/bin/env python3
"""The lamp's voice among people: does it begin while somebody speaks, does it break off with nobody meaning it, does it say a thing twice, is it
drowned by the room, and does its sound have holes?

    python3 -B -I voice_among_people.py [--from HH:MM] [--to HH:MM] RUN...

RUN: a folder with bus.jsonl[.gz|.xz] or day.*.jsonl[.gz|.xz], or such a file; {"t": topic, "at": unix ms, "b": body} a line, or `pai-bus record`'s own. It wants
act/progress, call/verdict, hearing/line, hearing/turn, mind/decision, speaker/played, voice/saying, and for the room ears/level, speaker/volume.
No model, no sound. It prints counts, clocks and ids, and no word of anybody's, the lamp's neither.

Everything is laid on the lamp's own clock, by what each message says of itself, and never by when it came. The lamp speaks where the speaker
played it (`speaker/played`), somebody else where the ears had a line open and not pausing (`hearing/turn`).

The bars, written before any run, for a day among people:
  1. begins while somebody speaks who goes on for a second and more: at most 1 in 20 of its answers, and 1 in 20 of what it says by itself
  2. broken off though the line that did it wasn't for the lamp, or had no words: at most 1 in 20 of all it began
  3. most of the same words within two minutes, though the first were said whole and nobody asked again: none
  4. at the lamp's own microphone louder than the room was right before by 6 dB: 19 of 20. That is the lamp's side: whoever sits further
     away hears it softer against the room, so missed here it is certainly drowned, and held here it needn't be heard
  5. a hole of a tenth of a second and more in a sentence, with nobody holding it: at most 1 in 50"""
import argparse, base64, bisect, collections, datetime, glob, gzip, json, lzma, os, re, sys

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ("act/progress", "call/verdict", "hearing/line", "hearing/turn", "mind/decision", "speaker/played", "voice/saying", "ears/level", "speaker/volume")
S = 1_000_000
SOUNDS = 0.02           # of speaker/played's level: under it are its own pauses
bare = lambda text: re.findall(r"\w+", text.lower())


# Counts of 30 December alone: a second lamp stood in the room, and ours answered it. With this word anywhere behind the script's name every script that reads through `rows` leaves those answers out.
LEAVE_OUT = "--without-the-other-lamp"
WITHOUT = LEAVE_OUT in sys.argv[1:]
if WITHOUT:
    sys.argv.remove(LEAVE_OUT)
# Its trouble sentences, by their words: hear-m2's `their_lines.py`, 8 of 2,988 lines of a day without it.
ITS = set("sorry i couldn't could you ask me again in a moment my thoughts are slow just now answer that asking the to i'm can't reach internet".split())
KEY = {"sorry", "again", "slow", "answer", "thoughts", "ask"}


def whose(words):
    """`its` where three words in four are of those sentences, `perhaps` where half are: a scrap of it, or a person by chance."""
    all_ = re.findall(r"[a-z']+", words.lower())
    part = sum(one in ITS for one in all_) / len(all_) if all_ else 0
    return "its" if part >= 0.75 and KEY & set(all_) else "perhaps" if part >= 0.5 else "others"


def rows(name):
    """All messages of a record. Without the other lamp: what was decided behind its lines alone is no answer to a line any more, so it's in no count of answers. Its lines stay, as they were heard."""
    if not WITHOUT:
        yield from messages(name)
        return
    all_ = list(messages(name))
    said = {body["line"]: whose(body["words"]) for _, topic, body in all_ if topic == "hearing/line" and body.get("final") and body.get("words")}
    left = collections.defaultdict(set)
    for at, topic, body in all_:
        if topic == "mind/decision" and body["cause"] == "line":
            to = {said.get(line, "others") for line in (body["cause_id"], *body.get("also", []))}
            if "others" not in to:
                if body.get("said"):
                    # It's told again as it is over.
                    left["its" if "its" in to else "perhaps"].add(body["id"])
                body = {**body, "cause": "the other lamp"}
        yield at, topic, body
    print(f"left out: {len(left['its'])} times it answered the other lamp, {len(left['perhaps'])} times what may have been a scrap of it")


def opened(name):
    """A record, plain or packed, told by its first bytes and not by its name. Packed in a way unknown here it ends the count: read as text it would look like an hour in which nothing was said."""
    with open(name, "rb") as file:
        first = file.read(6)
    if first[:2] == b"\x1f\x8b":
        return gzip.open(name, "rt", encoding="utf-8", errors="replace")
    if first == b"\xfd7zXZ\x00":
        return lzma.open(name, "rt", encoding="utf-8", errors="replace")
    if first[:3] == b"BZh" or first[:4] in (b"\x28\xb5\x2f\xfd", b"\x04\x22\x4d\x18", b"PK\x03\x04") or b"\0" in first:
        sys.exit(f"{os.path.basename(name)}: packed in a way this doesn't know: NOT COUNTED")
    return open(name, encoding="utf-8", errors="replace")


def messages(name):
    names, seen = [name], set()
    if os.path.isdir(name):
        # All of it: beside a `bus.jsonl` some topics may lie in files of their own, and what lies in both is one message.
        names = sorted(glob.glob(os.path.join(name, "**", "*.jsonl*"), recursive=True))
    for name in names:
        here = set()
        with opened(name) as file:
            for text in file:
                if not any(topic in text[:600] for topic in TOPICS):
                    continue
                try:
                    one = json.loads(text)
                    if "header" in one:
                        topic, at = one["header"]["topic"], one["header"]["at_unix_ms"]
                        body = json.loads(base64.b64decode(one["payload_b64"])) if topic in TOPICS else None
                    else:
                        topic, at, body = one["t"], one["at"], one["b"]
                    if topic in TOPICS and isinstance(body, dict):
                        # In one file what comes twice was said twice. In two it is one message, which they may stamp a little apart.
                        said = json.dumps(body, sort_keys=True)
                        here.add((topic, at // 1000, said))
                        if not any((topic, at // 1000 + near, said) in seen for near in (-1, 0, 1)):
                            yield at, topic, body
                except (ValueError, KeyError, TypeError):
                    continue
        seen |= here


def spoken(told):
    """When somebody spoke, by the ears: (from, to, line, whether as another voice that goes on)."""
    out, state = [], {}
    for body in told:
        line, now, since = body["line"], body["state"], body["since_us"]
        before = state.get(line)
        if before and before[0] == now and before[1] == since:
            continue
        if before and before[0] in ("speaking", "resumed", "goes_on") and since > before[1]:
            out.append((before[1], since, line, before[0] == "goes_on"))
        state[line] = (now, since)
    return sorted(out)


def alike(one, other):
    """Most of the words are the same."""
    one, other = collections.Counter(one), collections.Counter(other)
    return sum((one & other).values()) >= 0.7 * max(sum(one.values()), sum(other.values()))


def read(told):
    """All the lamp said aloud: each ask with its sound, its words, what it was and how it ended."""
    told = sorted(told, key=lambda one: one[0])
    of = collections.defaultdict(list)
    for at, topic, body in told:
        of[topic].append((at, body))
    # The lamp's clock against the wall's, for what is printed.
    clocks = [(body["at_us"], at * 1000 - body["at_us"]) for at, body in of["act/progress"] if body.get("at_us")]
    lines, verdicts, answers = {}, {}, {}
    for _, body in of["hearing/line"]:
        if body.get("final"):
            lines[body["line"]] = bool(body.get("words"))
    for _, body in of["call/verdict"]:
        if body.get("settled") and body.get("line"):
            verdicts[body["line"]] = bool(body["called"]["open"])
    for _, body in of["mind/decision"]:
        answers[body["id"]] = (body["cause"], {body["cause_id"], *body.get("also", [])})
    says = {}
    for _, body in of["speaker/played"]:
        if body.get("of") and body["to"] > body["from"]:
            says.setdefault(body["of"], {"id": body["of"], "parts": [], "ended": None, "words": {}, "act": None})["parts"].append(body)
        if body.get("of") in says and body.get("ended"):
            says[body["of"]]["ended"] = body["ended"]
    for _, body in of["voice/saying"]:
        if body["of"] in says:
            says[body["of"]]["words"][body["at"]] = body["words"]
    for _, body in of["act/progress"]:
        if body["kind"] == "speech" and body["id"] in says:
            one = says[body["id"]]
            if body.get("cause") or not one.get("cause"):
                one["cause"] = body.get("cause")
            if body["status"] not in ("started", "waits"):
                one["act"] = body
    # An answer may be said in several asks: it is one time that it spoke.
    whole = {}
    for one in says.values():
        one["parts"].sort(key=lambda part: part["start_us"])
    for one in sorted(says.values(), key=lambda one: one["parts"][0]["start_us"]):
        first = whole.setdefault(one.get("cause") or one["id"], one)
        one["asks"] = [one["parts"]]
        if first is not one:
            first["asks"] += one["asks"]
            first["parts"] = first["parts"] + one["parts"]
            first["words"].update({(len(first["asks"]), at): words for at, words in one["words"].items()})
            first["ended"] = one["ended"] if first["ended"] in (None, "whole") else first["ended"]
            first["act"] = one["act"] if not first["act"] or first["act"]["status"] == "done" else first["act"]
        else:
            one["words"] = {(1, at): words for at, words in one["words"].items()}
    out = []
    for one in whole.values():
        loud = [part for part in one["parts"] if part["level"] >= SOUNDS]
        if not loud:
            continue
        one["begins"], one["ends"] = min(part["start_us"] for part in loud), max(part["end_us"] for part in loud)
        cause, whose = answers.get(one.get("cause"), (None, set()))
        one["answers"], one["kind"] = whose if cause == "line" else set(), "an answer" if cause == "line" else "by itself"
        one["words"] = bare(" ".join(words for _, words in sorted(one["words"].items())))
        near = min(clocks, key=lambda clock: abs(clock[0] - one["begins"]))[1] if clocks else 0
        one["clock"] = datetime.datetime.fromtimestamp((one["begins"] + near) / S, ZONE).strftime("%H:%M:%S")
        out.append(one)
    return sorted(out, key=lambda one: one["begins"]), spoken([body for _, body in of["hearing/turn"]]), lines, verdicts, of


def for_whom(line, lines, verdicts):
    if verdicts.get(line):
        return "for the lamp"
    if line in lines and not lines[line]:
        return "no words in it"
    return "not for the lamp" if line in verdicts else "nobody judged it"


def middle(values, of=0.5):
    values = sorted(values)
    return values[min(int(len(values) * of), len(values) - 1)] if values else 0


def tell(told):
    says, others, lines, verdicts, of = read(told)
    kinds = collections.Counter(one["kind"] for one in says)
    print(f"it spoke {len(says)} times: " + ", ".join(f"{kind} {count}" for kind, count in kinds.items()))
    if not says:
        return

    print("\n## 1. It began while somebody spoke\n\n| what it said | began into somebody's words | of these they went on for 1 s and more | bar 1 in 20 |\n|---|---:|---:|---|")
    into = []
    for one in says:
        there = [(to - one["begins"], line, goes_on) for since, to, line, goes_on in others if since < one["begins"] < to]
        if there:
            into.append((one, *max(there)))
    for kind, count in kinds.items():
        some = [on for one, on, _, _ in into if one["kind"] == kind]
        long = sum(on >= S for on in some)
        print(f"| {kind} | {len(some)} of {count} | {long} | {'held' if long * 20 <= count else 'MISSED'} |")
    whose = collections.Counter("whoever it answers" if line in one["answers"] else "another voice, the ears knew" if goes_on else for_whom(line, lines, verdicts)
                                for one, on, line, goes_on in into if on >= S)
    print("whose words, where they went on: " + (", ".join(f"{who} {count}" for who, count in whose.most_common()) or "–"))
    for one, on, line, _ in sorted(into, key=lambda each: -each[1])[:8]:
        print(f"  {one['clock']}  {one['kind']}, {on / S:.1f} s more  {one['id'][-20:]}  into {line[-14:]}")

    print("\n## 2. It broke off\n\n| ended by | how often | the line that did it |\n|---|---:|---|")
    broken = [one for one in says if one["act"] and one["act"]["status"] != "done" or one["ended"] not in (None, "whole")]
    why = collections.defaultdict(list)
    for one in broken:
        act = one["act"] or {}
        reason = act.get("why") or f"told no reason ({one['ended']})"
        line = None
        if reason == "user_interrupted":
            end = max(one["ends"], act.get("at_us", 0))
            there = [(since, line) for since, to, line, _ in others if since <= end and to > one["begins"]]
            line = for_whom(max(there)[1], lines, verdicts) if there else "no line was open"
        why[reason].append((one, line))
    for reason, some in sorted(why.items(), key=lambda each: -len(each[1])):
        by = collections.Counter(line for _, line in some if line)
        print(f"| {reason} | {len(some)} | {', '.join(f'{who} {count}' for who, count in by.most_common()) or '–'} |")
    nobody = [(one, line) for some in why.values() for one, line in some if line and line != "for the lamp"]
    print(f"nobody meant it: {len(nobody)} of {len(says)}, bar 1 in 20: {'held' if len(nobody) * 20 <= len(says) else 'MISSED'}")
    for one, line in nobody[:12]:
        print(f"  {one['clock']}  {one['kind']}, after {(one['ends'] - one['begins']) / S:.1f} s: {line}  {one['id'][-20:]}")

    print("\n## 3. It said a thing twice, within two minutes\n")
    twice = []
    for at, one in enumerate(says):
        for before in reversed(says[:at]):
            if one["begins"] - before["ends"] > 120 * S:
                break
            if len(one["words"]) >= 3 and alike(one["words"], before["words"]):
                twice.append((one, before))
                break
    # Two people, or one who asks twice, may each be told the same: that is no fault, and is told beside it.
    asked = [each for each in twice if each[0]["answers"] and each[1]["answers"] and not each[0]["answers"] & each[1]["answers"]]
    whole = [(one, before) for one, before in twice if before not in broken and (one, before) not in asked]
    print(f"the first said whole: {len(whole)}, bar none: {'held' if not whole else 'MISSED'}. The first broken off, and said anew: {len(twice) - len(whole) - len(asked)}. Each the answer to a line of its own, so no fault: {len(asked)}. Without its words in the record: {sum(not one['words'] for one in says)}")
    for one, before in whole[:12]:
        same = "for the same line" if one["answers"] & before["answers"] else f"{before['kind']}, then {one['kind']}"
        print(f"  {before['clock']} and {one['clock']}, {len(one['words'])} words: {same}")

    print("\n## 4. The room drowned it\n")
    level = [(body_at, body) for body_at, body in of["ears/level"]]
    if level and says:
        # `ears/level` has no time of its own: it comes ten times a second, so its coming is laid on the lamp's clock.
        # By whatever was told nearest: after a power cut the lamp counts anew.
        clocks = [(body["at_us"], at * 1000 - body["at_us"]) for at, body in of["act/progress"] if body.get("at_us")]
        wall = lambda us: us + (min(clocks, key=lambda clock: abs(clock[0] - us))[1] if clocks else 0)
        times = [at * 1000 for at, _ in level]
        between = lambda since, to, own: [body["level_db"] for _, body in level[bisect.bisect(times, wall(since)):bisect.bisect(times, wall(to))] if bool(body.get("own_voice")) == own]
        over = []
        for one in says:
            room, its = between(one["begins"] - 2 * S, one["begins"], False), between(one["begins"], one["ends"] + 100_000, True)
            if len(room) >= 5 and len(its) >= 3:
                over.append((middle(its) - middle(room), one))
        if over:
            loud = sum(db >= 6 for db, _ in over)
            print(f"{len(over)} times both are known. Louder than the room right before: the middle {middle([db for db, _ in over]):.0f} dB, one in ten under {middle([db for db, _ in over], 0.1):.0f} dB")
            print(f"by 6 dB and more: {loud} of {len(over)}, bar 19 of 20: {'held' if loud * 20 >= 19 * len(over) else 'MISSED'}")
            for db, one in sorted(over, key=lambda each: each[0])[:8]:
                print(f"  {one['clock']}  {db:+.0f} dB  {one['kind']}, {(one['ends'] - one['begins']) / S:.1f} s")
        volumes = collections.Counter(str(body["volume"]) + (" muted" if body["muted"] else "") for _, body in of["speaker/volume"])
        print("its volume, by how often it was told: " + (", ".join(f"{volume} {count}" for volume, count in volumes.most_common(5)) or "not in the record"))
    else:
        print("ears/level isn't in the record")

    print("\n## 5. Holes in its sound\n")
    holes = []
    for one in says:
        for part, after in ((part, after) for parts in one["asks"] for part, after in zip(parts, parts[1:])):
            gap = after["start_us"] - part["end_us"]
            if gap >= 100_000 and after["from"] == part["to"]:
                stood = any(since < after["start_us"] and to > part["end_us"] - S // 2 for since, to, _, _ in others)
                holes.append((gap, one, stood))
    alone = [hole for hole in holes if not hole[2]]
    bad = {hole[1]["id"] for hole in alone}
    print(f"a tenth of a second and more: {len(holes)}, {len(holes) - len(alone)} of them as somebody spoke, for which it stands still. The others lie in {len(bad)} of {len(says)}, bar 1 in 50: {'held' if len(bad) * 50 <= len(says) else 'MISSED'}")
    for gap, one, _ in sorted(alone, key=lambda each: -each[0])[:8]:
        print(f"  {one['clock']}  {gap / S:.2f} s  {one['kind']}  {one['id'][-20:]}")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M")
    tell([row for run in args.runs for row in rows(run) if args.begins <= clock(row[0]) < args.ends])


if __name__ == "__main__":
    main()
