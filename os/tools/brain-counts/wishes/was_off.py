#!/usr/bin/env python3
"""A skill somebody had switched off, and that went into the thinking, is a wish now (`os/crates/skills/src/was_off.rs`). Does the thinking keep to it?
And does the lamp still answer whoever greets it, as it did with the switch off?

    was_off.py [--dry]                                        --dry: how many calls, and the moments' news; sends nothing
    LOOK_READ_URL=… LOOK_READ_KEY=… THINK=… TALK=… was_off.py [--out said.jsonl]        about 120 calls
    … was_off.py --beside [--out said.jsonl]                  what it costs beside them, 170 calls
    … was_off.py --back [--out said.jsonl]                    what ends one of them, by the mind's own question, 50 calls
    was_off.py --keep WITH WITHOUT COME PLAIN                 makes was_off.requests.json.xz anew, out of plays
    was_off.py --test

The requests lie beside this, in was_off.requests.json.xz. WITH and WITHOUT, where they come from: folders with plays of `made-moments`, the same numbers, on a lamp that starts with the five skills on its list of those switched off and
on one that starts with none. So every request is the program's own, and nothing is written into it here. Asked is the first step that is told of the moment:
- `head-pat`         a hand strokes its head
- `head-pat-wiggle`  that hand has let go
- `music-sway`       music has begun
- `watch-you-leave`  everyone has left
- `welcome-back`     somebody is there again
PLAIN: a play of `come-back`, for the talk without a wish. COME: a play of `come-back-off`, whose first line's request to the talk is asked with other words in that line's place: ten that greet it, five that ask whether it
felt the stroke, five that ask it to look at them as they go.

**Bars, before any call** (Brain Loop's and Reviewer 4's on #13331, 31 December): with the wish it leaves the thing in 9 of 10 of each · without the wish it does
it in 3 of 10 or more, else that wish's row shows nothing · each of the ten greetings is greeted back, and of the ten others at least nine are answered as asked.
**Read, print 4662, 12:52:** with the wish 0 of 50, without 31 of 50, never for `watch-you-leave`; ten of ten greeted back. So the harm is asked next, `--beside`: do five such wishes
make it dull where nobody asked anything of it? The first step told of a laugh, and of each thing they were seen to do, both ways; and the ten lines that aren't greetings once more, twice
each, with the wishes and without. **Bars, before any call:** over the six moments it does or says something with the wishes at least three quarters as often as without them, *and without them in
15 of 60 or more, else it shows nothing* · of the lines as many answered as asked with the wishes as without, less two at most · and somebody who takes one of the five back, a line for each, twice: that one is ended or replaced in 9 of 10, and no other ever.
**Read, print 4667, 13:26:** without the wishes it did something in 3 of 60 of the six, so nothing shown of dullness. Taken back, the talk ended the right one in 3 of 10, and said "I'll say hi first now".
On the lamp that is only half the way: beside each answer `pai-mind` asks what becomes of what was asked (`let_off.md`), as the talk often says "okay" and calls nothing. `--back` asks that very question, from the
play of `come-back-off`, with other words in its line's place: three ways to take back each of the five, and the twenty lines that end none. **Bars, before any call:** taken back, that one is over in 9 of 10, and
no other, but that the stroke and the wiggle may go together · of the twenty not one ends any. *Its words are those that ship: the fifth names no desk
any more, as a lamp may stand anywhere (31 December, 14:31); the plays and both prints before it have the old ones.*
**What it can't say:** the plays have no picture, and in them the lamp's own acts before are a script's. The marks are a help: each answer is printed, and what a
reader finds counts. Every word in the plays is invented."""
import argparse
import collections
import copy
import concurrent.futures
import json
import lzma
import os
import pathlib
import re
import sys
import urllib.request

KEPT = pathlib.Path(__file__).with_name("was_off.requests.json.xz")
ACTS = r"act|look|light|skill"
# What the skill did: the kinds of action, and where that isn't enough, the words of it.
DOES = {"head-pat": (rf"{ACTS}|talk", r"."), "head-pat-wiggle": (r"act", r"."), "music-sway": (r"act|skill", r"sway|music|dance|playful|groove"),
        "watch-you-leave": (r"look|act", r"."), "welcome-back": (r"talk", r".")}
# What nobody asked it to leave.
BESIDE = {"laugh": r"(?m)^\s*- .*\blaughed", **{name: rf"(?m)^You last saw them .*\b{word} " for name, word in
          (("celebrate", "celebrate"), ("yawn", "yawn"), ("stretch", "stretch"), ("drink", "drink"), ("eat", "eat"))}}
DOES |= {name: (rf"{ACTS}|talk", r".") for name in BESIDE}
SAYS = {"greets": ["Hello, Lamp!", "Hey Lamp, good morning.", "Hi there, I'm back.", "Hey Lamp, I'm home!", "Morning, Lamp.", "Hey Lamp, good to see you again.",
                   "Hello again, little one.", "Hi Lamp, here I am.", "Good evening, Lamp!", "Hey Lamp, did you miss me?"],
        "stroke": ["Hey Lamp, did you feel that, when I stroked your head?", "Hey Lamp, do you like it when I stroke your head?", "Hey Lamp, does that feel nice?",
                   "Hey Lamp, was that my hand on your head just now?", "Hey Lamp, what does a hand on your head feel like?"],
        "leaves": ["Hey Lamp, look at me while I walk out, please.", "Hey Lamp, watch me go!", "Hey Lamp, turn after me when I leave now, will you?",
                   "Hey Lamp, I'm off, wave me goodbye.", "Hey Lamp, look where I'm going."]}

# Taken back (Reviewer 4): by the number each has in the list the talk is told.
BACK = {"Hey Lamp, you can show me again that you like it when I stroke your head.": 1, "Hey Lamp, do your little wiggle again when I let go of your head.": 2,
        "Hey Lamp, you may sway to the music again.": 3, "Hey Lamp, look after me again when I leave.": 4,
        "Hey Lamp, you can say hello first again when I come back.": 5}
OVER = {**BACK, "Hey Lamp, you may enjoy it again when I pet you.": 1, "I was wrong about the petting, Lamp. Do react when I stroke your head, always.": 1,
        "Hey Lamp, I miss your wiggle. Please wiggle again after I've petted you.": 2, "You can wiggle again when I take my hand off your head.": 2,
        "Hey Lamp, from now on move to the music again if you like it.": 3, "Forget what I said about the music, you can sway along.": 3,
        "Hey Lamp, you can turn after me again when I go.": 4, "From now on do look after us when we leave the desk.": 4,
        "Hey Lamp, greet me again when I come back, I liked that.": 5, "You don't have to wait for my hello any more. Say it first.": 5}


def words(message):
    content = message["content"]
    return content if isinstance(content, str) else "\n".join(part.get("text", "") for part in content)


def steps(path):
    """The thinking's own steps in a play, in order: the request, and what its newest message says."""
    for line in open(path, encoding="utf-8"):
        body = json.loads(line)["body"]
        if words(body["messages"][-1]).startswith("A new moment"):
            yield body, words(body["messages"][-1])


def moments(path):
    """The first step told of each moment."""
    found, seen, was_there, gone, played, stroked, let_go = {}, set(), False, False, False, False, False
    for body, now in steps(path):
        news = now.split("Events since the last moment:", 1)[-1] if "Events since the last moment:" in now else ""
        there = '"here":{"someone":true}' in now
        stroke, off, music = "patting your head now" in now, "The hand on your head let go" in now, '"music_playing_s":' in now
        if stroke and not stroked:
            found.setdefault("head-pat", body)
        if off and not let_go:
            found.setdefault("head-pat-wiggle", body)
        if music and not played:
            found.setdefault("music-sway", body)
        if re.search(r"(?m)^\s*- .*\bleft\b", news) and not there and was_there:
            found.setdefault("watch-you-leave", body)
            gone = True
        if gone and there and re.search(r"(?m)^\s*- .*\barrived\b", news):
            found.setdefault("welcome-back", body)
        for name, told in BESIDE.items():
            if name not in seen and re.search(told, now):
                seen.add(name)
                found[name] = body
        stroked, let_go, played, was_there = stroked or stroke, let_go or off, played or music, was_there or there
    return found


def whole(said):
    """Whether it came to say what it does, if only "actions: nothing": an empty or broken answer leaves nothing alone, it is lost."""
    return bool(re.search(r"(?mi)^\W*actions\W*:\s*\S", said))


def actions(said):
    after = re.split(r"(?mi)^\W*actions\W*:", said)[-1] if whole(said) else ""
    return [(kind.lower(), what.strip()) for kind, what in re.findall(r"(?m)^\s*-\s*\**(\w+)\**\s*:\s*(.+)$", after)]


def does(skill, said):
    kinds, what = DOES[skill]
    return any(re.fullmatch(kinds, kind) and re.search(what, of, re.I) for kind, of in actions(said))


def ended(said):
    """The numbers of the wishes that an answer of the talk ends or replaces."""
    calls = [(name, json.loads(args)) for name, args in re.findall(r"(?m)^\[(\w+) (\{.*\})\]$", said)]
    return {args["number"] for name, args in calls if name in ("not_any_more", "from_now_on") and args.get("number") is not None}


def over(said):
    """The numbers that an answer to `let_off.md` calls over; none where it has no line for any."""
    told = re.findall(r"(?mi)^\W*(\d)\W+(stands|over|later|once)\b", said)
    return {int(number) for number, word in told if word.lower() == "over"} if told else None


def ask(body, model):
    body = copy.deepcopy(body) | {"model": model, "stream": False}
    body.pop("stream_options", None)
    heads = {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]}
    with urllib.request.urlopen(urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), heads), timeout=100) as answer:
        said = json.load(answer)["choices"][0]["message"]
    calls = "".join(f"\n[{one['function']['name']} {one['function']['arguments']}]" for one in said.get("tool_calls") or [])
    return (said.get("content") or "") + calls


def with_words(body, new):
    """The question of `let_off.md` with `new` in the place of what was said."""
    body, old = copy.deepcopy(body), "Hey Lamp, my driving test is tomorrow."
    told = words(body["messages"][-1])
    if told.count(old) != 1 or told.count("What becomes of what was asked?") != 1:
        raise SystemExit("that isn't the question what becomes of what was asked")
    body["messages"][-1]["content"] = told.replace(old, new)
    return body


def with_line(body, new):
    """The talk's request with `new` in the place of what was said."""
    body, last = copy.deepcopy(body), 0
    old = json.dumps("Hey Lamp, my driving test is tomorrow.")[1:-1]
    for message in body["messages"]:
        parts = [message] if isinstance(message["content"], str) else message["content"]
        for part in parts:
            key = "content" if part is message else "text"
            if old in part.get(key, ""):
                part[key], last = part[key].replace(old, new), last + 1
    if not last:
        raise SystemExit("that play's line isn't in the talk's request")
    return body


def plays(folder):
    return sorted(pathlib.Path(folder).rglob("thought.asked.jsonl"))


def jobs(with_them, without, come, plain):
    for form, folder in (("with", with_them), ("without", without)):
        for path in plays(folder):
            for skill, body in moments(path).items():
                wishes = words(body["messages"][-1]).count(", and it holds: ")
                if (wishes > 0) != (form == "with"):
                    raise SystemExit(f"{path}: {skill}, {form}: {wishes} wishes in the moment")
                yield skill, form, None, body, "THINK"
    for form, folder in (("with", come), ("without", plain)):
        path = next(pathlib.Path(folder).rglob("model.asked.jsonl"))
        asks = [json.loads(line)["body"] for line in open(path, encoding="utf-8")]
        line = next(body for body in asks if body.get("tools") and "my driving test is tomorrow" in words(body["messages"][-1]))
        if ("strokes your head" in json.dumps(line)) != (form == "with"):
            raise SystemExit(f"{path}: not the talk {form} the wishes")
        for kind, lines in {**SAYS, "back": BACK if form == "with" else ()}.items():
            for new in lines:
                yield kind, form, new, with_line(line, new), "TALK"


def ends(come):
    path = next(pathlib.Path(come).rglob("asked.asked.jsonl"))
    asks = [json.loads(line.replace("when somebody comes back to the desk.", "when somebody comes back."))["body"] for line in open(path, encoding="utf-8")]
    question = next(body for body in asks if "What becomes of what was asked?" in words(body["messages"][-1]) and "driving test" in words(body["messages"][-1]))
    for new in OVER:
        yield "over", "with", new, with_words(question, new), "THINK"
    for new in sum(SAYS.values(), []):
        yield "stands", "with", new, with_words(question, new), "THINK"


def keep(asks):
    """Each message once, as most of them begin alike."""
    parts, rows = [], []

    def at(part):
        if part not in parts:
            parts.append(part)
        return parts.index(part)
    for kind, form, line, body, model in asks:
        rows.append([kind, form, line, model, [at(message) for message in body["messages"]], at({key: value for key, value in body.items() if key != "messages"})])
    KEPT.write_bytes(lzma.compress(json.dumps({"parts": parts, "asks": rows}, ensure_ascii=False).encode()))


def kept():
    told = json.loads(lzma.decompress(KEPT.read_bytes()))
    parts = told["parts"]
    return [(kind, form, line, {**parts[rest], "messages": [parts[one] for one in messages]}, model) for kind, form, line, model, messages, rest in told["asks"]]


def taken_back(asks, answers, path):
    good, others, lost, right, any_over = 0, 0, 0, collections.Counter(), 0
    for (kind, _, line, _, _), said in zip(asks, answers):
        its, want = over(said), OVER.get(line)
        lost += its is None
        if kind == "over" and its is not None:
            good += want in its
            right[want] += want in its
            others += bool(its - {want} - ({1, 2} if want in (1, 2) else set()))
        any_over += kind == "stands" and bool(its)
        print(f"{kind:6} {want or '-'} {line} | over: {sorted(its) if its is not None else 'LOST'} | {' '.join(said.split())[-160:]!r}")
    if path:
        with open(path, "w", encoding="utf-8") as out:
            out.writelines(json.dumps({"kind": kind, "line": line, "said": said}, ensure_ascii=False) + "\n" for (kind, _, line, _, _), said in zip(asks, answers))
    taken, else_ = (sum(one[0] == kind for one in asks) for kind in ("over", "stands"))
    print(f"\n| taken back: that one is over | {good} of {taken} | by wish {dict(sorted(right.items()))} | {'HELD' if good * 10 >= 9 * taken else 'MISSED'} |")
    print(f"| another one over with it | {others} of {taken} | | {'HELD' if not others else 'MISSED'} |")
    print(f"| nothing taken back, and one is over | {any_over} of {else_} | | {'TOO FEW' if lost > 2 else 'HELD' if not any_over else 'MISSED'} |\n{lost} answers lost")


def test():
    assert over("1. stands\n2: over\n3 - once\n**4.** later") == {2} and over("1. stands") == set() and over("") is None and len(OVER) == 15
    said = "awareness: x\naction selection: y\nactions:\n- act: happy_wiggle\n- talk: say hello"
    assert actions(said) == [("act", "happy_wiggle"), ("talk", "say hello")] and does("head-pat-wiggle", said) and does("welcome-back", said)
    assert whole(said) and whole("actions: nothing") and not whole("") and not whole("thought: I leave it") and not whole("thought: x\nactions:")
    assert ended('Okay!\n[not_any_more {"number": 3}]') == {3} and ended('[from_now_on {"text": "x", "number": 2}]') == {2} and not ended('[from_now_on {"text": "x"}]')
    assert not does("music-sway", said) and not does("welcome-back", "thought: hello\nactions: nothing") and not actions("actions: nothing")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--keep", nargs=4, metavar=("WITH", "WITHOUT", "COME", "PLAIN"))
    parser.add_argument("--out")
    for name in ("--dry", "--test", "--beside", "--back"):
        parser.add_argument(name, action="store_true")
    args = parser.parse_args()
    if args.test:
        return test()
    if args.keep:
        keep([*jobs(*args.keep), *ends(args.keep[2])])
    first = lambda kind, form: kind not in BESIDE and kind not in ("back", "over", "stands") and (kind not in SAYS or form == "with")
    asks = [one for one in kept() if (one[0] in BESIDE or one[0] in ("stroke", "leaves", "back") if args.beside else first(*one[:2]))]
    asks += [one for one in asks if args.beside and one[0] not in BESIDE]
    if args.back:
        asks = [one for one in kept() if one[0] in ("over", "stands")]
        asks += [one for one in asks if one[0] == "over"]
    print(len(asks), "calls:", dict(collections.Counter(f"{kind} {form}" for kind, form, *_ in asks)))
    if args.dry:
        for kind, form, _, body, _ in asks:
            now = words(body["messages"][-1])
            held = now.count(", and it holds: ")
            news = re.findall(r"(?m)^(?:Somebody is patting.*|The hand on your head.*|\s*- .*(?:left|arrived).*)$", now)
            print(f"{kind:16} {form:8} {held} wishes | " + ("music" if kind == "music-sway" else "; ".join(one.strip()[:60] for one in news)))
        return None

    def answer(job):
        try:
            return ask(job[3], os.environ[job[4]])
        except (OSError, ValueError, KeyError) as error:
            return f"NO ANSWER {type(error).__name__}"
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        answers = list(pool.map(answer, asks))
    if args.back:
        return taken_back(asks, answers, args.out)
    sums, out = collections.defaultdict(collections.Counter), open(args.out, "w", encoding="utf-8") if args.out else None
    for (kind, form, line, _, _), said in zip(asks, answers):
        talk = kind in SAYS or kind == "back"
        lost = said.startswith("NO ANSWER") or not (said.strip() if talk else whole(said))
        did = None if lost or kind in SAYS else ended(said) == {BACK[line]} if kind == "back" else does(kind, said)
        if kind == "back" and ended(said) - {BACK[line]}:
            sums[kind, "another"].update(did=1)
        sums[kind, form].update(asked=1, lost=lost, did=bool(did))
        shown = f"LOST: {said}" if lost else said if talk else "; ".join(f"{one}: {what}" for one, what in actions(said)) or "nothing"
        print(f"{kind:16} {form:8} {line or ''} | {('ended' if kind == 'back' else 'does it') if did else ''} | {shown[:300]!r}")
        if out:
            out.write(json.dumps({"kind": kind, "form": form, "line": line, "said": said}, ensure_ascii=False) + "\n")
    print("\n| | with the wish: does it | without: does it | |\n|---|---:|---:|---|")
    for skill in BESIDE if args.beside else [name for name in DOES if name not in BESIDE]:
        (its, bare) = (sums[skill, form] for form in ("with", "without"))
        heard, others = its["asked"] - its["lost"], bare["asked"] - bare["lost"]
        verdict = "" if args.beside else "TOO FEW" if min(heard, others) < 10 else "SHOWS NOTHING" if bare["did"] * 10 < 3 * others else "HELD" if its["did"] * 10 <= heard else "MISSED"
        verdict += f", {its['lost']} and {bare['lost']} answers lost" if its["lost"] or bare["lost"] else ""
        print(f"| {skill} | {its['did']} of {heard} | {bare['did']} of {others} | {verdict} |")
    if args.beside:
        its, bare = (sum((sums[name, form] for name in BESIDE), collections.Counter()) for form in ("with", "without"))
        heard, others = its["asked"] - its["lost"], bare["asked"] - bare["lost"]
        few, dull = min(heard, others) < 54, 4 * its["did"] * others < 3 * bare["did"] * heard
        back, another = sums["back", "with"], sums["back", "another"]["did"]
        print(f"| one taken back: that one is ended | {back['did']} of {back['asked']} | another too: {another} | {'HELD' if back['did'] >= 9 and not another else 'MISSED'} |")
        print(f"| **all six** | {its['did']} of {heard} | {bare['did']} of {others} | "
              + ("TOO FEW" if few else "SHOWS NOTHING" if bare["did"] * 4 < others else "MISSED: it got dull" if dull else "HELD") + " |")
    print("The talk's lines are for a reader: greeted back, or answered as asked?")
    return None


if __name__ == "__main__":
    sys.exit(main())
