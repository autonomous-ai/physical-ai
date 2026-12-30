#!/usr/bin/env python3
"""A look finds something new. Does the lamp's head go there? The chain behind it, link by link: the look's answer, the thought it began, what that thought attends to, the head sent to it (`pai-attention` beside the door, the PM's list of 30 Dec, 8219789151 on #13196).
No model, no picture, no word, no name of a thing.
topics: body/gaze_command attention/focus

    head_to_whats_new.py --day YYYY-MM-DD --from HH:MM --to HH:MM RECORD BUS...
    head_to_whats_new.py --test

RECORD: the folder of the thinking's day.*.jsonl, with each look in it as the door writes it: `asked` by the cause `look` and `answered`, their ids ending in `-look` (Moves, 8220256791). Without one it says so and nothing else.
**A look counts** when it says of a thing that it came, moved, is open or lit or done (`thing: yes`, or by the fields `new, …`, `moved, …`, `changed, …`). Never below a `changed: no`, as the program reads nothing there either. Apart are counted: what's gone, as there is nothing there to look at, and what it isn't sure of (`sure: no`), as that begins no thought on purpose.
**Its end**, until the next such look or for a minute, whichever comes first:
- *no thought*: none began behind it · *the thought failed*: the first one that did was cut or failed, and none came whole
- *it named nothing* · *it named a person* · *it named a thing*, by `attending:` of the first whole thought behind it
- *the head was sent there*: `body/gaze_command` has a thing under another number than before, behind such a thought · *it stayed with somebody*: the thing was named, and no such number came
- *the same thing*: whether the thing named shares a word of three letters and more with what the look said is new. A help for reading, no measure: "cup" and "mug" share none
And how long from the look's asking to its answer, to the thought's beginning, to its end and to the head.
**Bars, set before any run,** over 20 such looks: of those that found a thing, half and more end with the head sent there: it looks where something is new. A fifth and fewer: it doesn't, and then the link where most are lost is the one to mend. In the middle within 5 s of the look's answer: as quick as somebody who looks up; over 10 s it's no looking up any more.
**What it can't say:** whether the head was there already (then no new number is sent, by its making: such a one stands under *stayed*), and whether anybody would have looked."""
import argparse
import collections
import datetime
import json
import pathlib
import re
import statistics
import sys
import tempfile

sys.path[:0] = [str(pathlib.Path(__file__).resolve().parent), str(pathlib.Path(__file__).resolve().parent.parent / "who-it-turns-to")]
import one_thing as ot  # noqa: E402
import with_me  # noqa: E402

SOON = 60_000
FIELD = re.compile(r"^[\s\-*]*\**{}\**\s*:\s*\**\s*(.*)$", re.I)
HOW = ("new", "moved", "changed")
ENDS = ("no thought", "the thought failed", "it named nothing", "it named a person", "it named a thing, and the head stayed", "the head was sent there")
WORD = re.compile(r"[^\W\d_]{3,}")
PLAIN = {"the", "and", "with", "that", "this", "thing", "yes", "one", "new", "moved", "changed", "their", "desk", "left", "right", "near", "from", "its", "beside", "under", "over", "there"}


def field(text, name):
    # From the end upwards, as the program: what it says while it works it out isn't the answer.
    for line in reversed((text or "").splitlines()):
        found = re.match(FIELD.pattern.replace("{}", name), line, re.I)
        if found:
            return found[1].strip().strip("*").strip()
    return ""


def found(text):
    """(what it says of a thing: "new", "gone", "not sure" or None; the words for it)"""
    if field(text, "changed").lower().startswith("no"):
        return None, ""
    thing = field(text, "thing")
    how = (re.split(r"[\s,]", thing.strip(), maxsplit=1)[0]).lower().strip('".:')
    if field(text, "sure").lower().startswith("no") and how not in ("", "no"):
        return "not sure", ""
    if how == "yes":
        words = field(text, "new")
        return ("gone" if re.search(r"\b(gone|left|removed|no longer|taken away)\b", words, re.I) else "new"), words
    if how in HOW:
        return "new", thing
    return ("gone", thing) if how == "gone" else (None, "")


def words(text):
    return {word.lower().rstrip("s") for word in WORD.findall(text)} - PLAIN


def read(folder, since, until):
    """([(asked at, answered at, words)], [(began, ended, state, attending)], how many looks there are at all, {how many found something gone, or weren't sure})"""
    looks, asked, thoughts, every, gone, looking = [], {}, [], 0, collections.Counter(), {}
    for row in with_me.rows(folder):
        facts, name = row.get("facts") or {}, row.get("id")
        if row.get("by") != "stream":
            continue
        if (name or "").endswith("-look"):
            if row.get("what") == "asked":
                looking[name] = row["at_ms"]
            elif row.get("what") == "answered" and facts.get("ended") == "whole" and since <= row["at_ms"] < until:
                every += 1
                how, said = found(with_me.of(row, "words", "text"))
                gone[how] += how in ("gone", "not sure")
                if how == "new":
                    looks.append((looking.get(name, row["at_ms"] - (facts.get("took_ms") or 0)), row["at_ms"], said))
        elif facts.get("round", 1) == 1 and row.get("what") == "asked" and facts.get("cause") in ("clock", "change"):
            asked[name] = row["at_ms"]
        elif row.get("what") == "answered" and name in asked:
            thoughts.append((asked.pop(name), row["at_ms"], facts.get("ended"), field(with_me.of(row, "words", "text"), "attending")))
    return sorted(looks), sorted(thoughts), every, gone


def sent(rows):
    """[when the head was sent to a thing under another number]"""
    out, last = [], None
    for at, topic, body in rows:
        if topic == ot.GAZE:
            look = (body.get("thing") or {}).get("look")
            if look is not None and look != last:
                out.append(at)
            last = look if look is not None else last
    return out


def chain(looks, thoughts, heads):
    out = []
    for n, (asked, answered, said) in enumerate(looks):
        end = min(answered + SOON, looks[n + 1][1] if n + 1 < len(looks) else answered + SOON)
        behind = [one for one in thoughts if answered <= one[0] < end]
        whole = next((one for one in behind if one[2] == "whole"), None)
        one = {"look": answered - asked, "end": ENDS[0], "same": None}
        if behind:
            one.update(end=ENDS[1], begun=behind[0][0] - answered)
        if whole:
            kind = whole[3].split(",", 1)[0].strip().lower().strip('".')
            one.update(end=ENDS[4] if kind == "thing" else ENDS[3] if kind == "person" else ENDS[2], whole=whole[1] - answered)
            if kind == "thing":
                one["same"] = bool(words(whole[3]) & words(said))
                # The place is asked for behind the answer, and one said again is no other number.
                head = next((at for at in heads if whole[1] <= at < whole[1] + SOON and at < max(end, whole[1] + 10_000)), None)
                if head is not None:
                    one.update(end=ENDS[5], head=head - answered)
        out.append(one)
    return out


def tell(ends, every, gone):
    if not every:
        print("**No row of a look in this record: it was written by a build without them. Nothing can be said.**")
        return None
    print(f"{every} looks answered, {len(ends)} found a thing that came, moved or is another now, {gone['gone']} one that's gone, {gone['not sure']} weren't sure\n\n| behind a look that found one | times | of 100 | the thing named is the one found |\n|---|---:|---:|---:|")
    many = collections.Counter(one["end"] for one in ends)
    for name in ENDS:
        same = sum(bool(one["same"]) for one in ends if one["end"] == name)
        print(f"| {name} | {many[name]} | " + (f"{100 * many[name] / len(ends):.0f}" if ends else "–") + f" | {same if name in ENDS[4:] else ''} |")
    middle = lambda key: f"{statistics.median(one[key] for one in ends if key in one) / 1000:.1f} s" if any(key in one for one in ends) else "–"  # noqa: E731
    print(f"\nin the middle: the look itself {middle('look')} · from its answer to a thought's beginning {middle('begun')}, to its end {middle('whole')}, **to the head {middle('head')}**")
    lost = max(ENDS[:5], key=lambda name: many[name])
    share = many[ENDS[5]] / len(ends) if ends else 0
    said = "too few to say" if len(ends) < 20 else "yes" if share >= 0.5 else "no" if share <= 0.2 else "between"
    late = [one["head"] for one in ends if "head" in one]
    quick = "" if not late or said == "too few to say" else " · as quick as somebody who looks up" if statistics.median(late) <= 5_000 else " · no looking up any more, too late" if statistics.median(late) > 10_000 else " · slow"
    print(f"\n**it looks where something is new: {said}{quick}**" + (f" · most are lost at: {lost} ({many[lost]})" if said in ("no", "between") else ""))
    return said, lost


def test():
    assert found("changed: yes\nthing: new, a red cup at the left") == ("new", "new, a red cup at the left") and found("thing: gone, the cup")[0] == "gone" and found("thing: no")[0] is None and found("thing: covered, the cup")[0] is None
    assert found("new: a cup stands there\nthing: yes")[0] == "new" and found("new: the cup is gone\nthing: yes")[0] == "gone" and found("")[0] is None
    assert found("changed: no\nthing: new, a cup")[0] is None and found("thing: new, a cup\nsure: no")[0] == "not sure" and found("thing: no\nsure: no")[0] is None
    assert found("thing: new cup at the left")[0] == "new" and found("thing: nothing new")[0] is None
    assert found("I think thing: maybe\nthing: gone, a cup\nchanged: yes\nthing: new, a mug") == ("new", "new, a mug")
    assert words("thing, the red cups") & words("new, a red cup at the left") == {"red", "cup"}

    def lamp(named, sends=True, state="whole", begins=True, answers="changed: yes\nthing: new, a cup", looked="whole"):
        """Thirty looks, two minutes apart, each with its thought and what the head did."""
        rows, bus = [], []
        for n in range(30):
            at = 1_000_000 + 120_000 * n
            rows += [{"by": "stream", "what": "asked", "id": f"r1-{n}-look", "at_ms": at - 900, "facts": {"round": 1, "cause": "look", "new": "another"}},
                     {"by": "stream", "what": "answered", "id": f"r1-{n}-look", "at_ms": at, "facts": {"round": 1, "ended": looked, "took_ms": 900}, "words": {"text": answers}}]
            if begins:
                rows += [{"by": "stream", "what": "asked", "id": f"s{n}", "at_ms": at + 200, "facts": {"round": 1, "cause": "change"}},
                         {"by": "stream", "what": "answered", "id": f"s{n}", "at_ms": at + 3_200, "facts": {"round": 1, "ended": state}, "words": {"text": f"thought: hm\nattending: {named}\nactions: none"}}]
            bus += [(at + 100, ot.GAZE, {"thing": {"look": n - 1}} if n else {}), (at + 4_000, ot.GAZE, {"thing": {"look": n}} if sends else {})]
        with tempfile.TemporaryDirectory() as folder:
            (pathlib.Path(folder) / "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
            looks, thoughts, every, gone = read(folder, 0, 10**12)
        return tell(chain(looks, thoughts, sent(bus)), every, gone)
    assert lamp("thing, the cup") == ("yes", ENDS[0])
    assert lamp("thing, the cup", sends=False) == ("no", ENDS[4])
    assert lamp("person, the one at the desk", sends=False) == ("no", ENDS[3])
    assert lamp("nothing", sends=False) == ("no", ENDS[2])
    assert lamp("thing, the cup", state="failed") == ("no", ENDS[1]) and lamp("", begins=False) == ("no", ENDS[0])
    for none in ("changed: yes\nthing: no", "changed: no\nthing: new, a cup", "changed: yes\nthing: new, a cup\nsure: no"):
        assert lamp("thing, the cup", answers=none)[0] == "too few to say"
    assert lamp("thing, the cup", looked="failed") is None
    # The first thought failed and the next came whole: that one counts, and the head by it.
    ends = chain([(0, 1_000, "a cup")], [(1_100, 2_000, "failed", ""), (7_000, 10_000, "whole", "thing, a cup")], [500, 11_000])
    assert ends == [{"look": 1_000, "end": ENDS[5], "same": True, "begun": 100, "whole": 9_000, "head": 10_000}], ends
    assert tell([], 0, collections.Counter()) is None
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("bus", nargs="*")
    for name in ("--day", "--from", "--to"):
        given.add_argument(name, dest=name.strip("-") if name != "--from" else "begin")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    since, until = (datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=with_me.ZONE).timestamp() * 1000 for clock in (given.begin, given.to))
    looks, thoughts, every, gone = read(given.record, since, until)
    rows = ot.need(sorted((one for name in given.bus for one in ot.messages(name) if since <= one[0] <= until + SOON), key=lambda one: one[0]), ot.GAZE) if every else []
    tell(chain(looks, thoughts, sent(rows)), every, gone)


if __name__ == "__main__":
    main()
