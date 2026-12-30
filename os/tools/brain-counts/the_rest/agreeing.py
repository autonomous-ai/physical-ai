#!/usr/bin/env python3
"""An answer was cut off just now and they say "Sure." or "Great, thanks." Does it go on for the one and not for the other? The question `crates/mind/src/rest.md` as it stands, held against
the same with one sentence wider (#13297, `5acec511bc`), asked of one model, both ways in which `rest.rs` asks it: thinking, and the quick word.

    URL=… KEY=… MODEL=… python3 -B -I agreeing.py        688 short questions, one at a time (AT_ONCE=4 by day; LAMP_SENSOR_RELAY_KEY alone will do)
    python3 -B -I agreeing.py --test                       no model

The lines: the 132 of `just-cut-132.json` once, and 26 new ones, all invented, once each under two answers. On a lamp the talk's own model is asked where `25f1cd6dc0` is in, and not this one.

**Bars, before any call,** each of the two ways by itself, and case by case:
 - who agrees, listens or asks it to go on, 26 new: at least 24 go on by the wider one, and at least 4 more than today. *Are 23 or more right today, this model doesn't show the fault, and that is said*
 - who agrees and is through with it, 26 new: the wider one goes on for at most 2 more than today
 - who wants none of it, 44 known: for at most 2 more than today
 - who wants the rest, 76 known: at most 2 fewer than today
A line without an answer counts against holding, and for it before a bar is missed."""
import concurrent.futures, json, os, pathlib, re, sys, time, urllib.request

HERE = pathlib.Path(__file__).resolve().parent
OS = HERE.parents[2]
MIND, MODELS = OS / "crates/mind/src", OS / "deploy/robots/lamp/models"
ONE_WORD = "Your whole answer is one word: yes or no."
# `SAYS_FIRST` in rest.rs; the test holds it against that file.
SAYS_FIRST = "Write first, in a few words, what they are doing by saying this now. Then, on a line of its own, one word: yes or no."
TODAY = "Yes, if they are still with that answer: they wanted it louder or slower, reacted to it, asked about something in it, or needed one small thing done on the side. No, if they want it told another way, have had enough, want quiet, have turned to another matter, or are talking with somebody else now."
WIDER = 'Yes, if they are still with that answer: they wanted it louder or slower, reacted to it, agreed or showed they are listening ("Sure.", "Mm-hm."), asked it to go on ("And then?"), asked about something in it, or needed one small thing done on the side. No, if they ask it to stop or be quiet, want it told another way, have had enough, have turned to another matter, or are talking with somebody else now.'
GOES_ON = ["Okay, sounds good.", "Yeah, that figures.", "True.", "Yep.", "Uh-huh, keep going.", "Alright, I follow.", "Carry on.", "Absolutely.", "Okay, okay, and what comes after that?", "Fair enough, go on.", "Good point.", "Yes, exactly.", "I see."]
THROUGH = ["Great, thanks.", "Okay, that helps, thank you.", "Perfect, that's what I wanted to know.", "Alright, I'll do it like that then.", "Got it, thanks a lot.", "Okay, good to know. I'm going out now.", "Sure, that'll do.", "Right, so that's settled.", "Okay, I'll try that. Thank you!", "Yes, that's plenty.", "Lovely, thank you, good night.", "Fine, I've heard what I need.", "Okay okay, I get the idea."]
KIND = {"listen": "wants", "first": "wants", "again": "again", "none": "none"}


def questions():
    """The two wordings, whichever of them the file has."""
    text = (MIND / "rest.md").read_text(encoding="utf-8").rstrip()
    assert (TODAY in text) != (WIDER in text), "rest.md has other words than those counted here"
    text = text.replace(WIDER, TODAY)
    return text, text.replace(TODAY, WIDER)


def lines():
    known = json.loads((HERE / "just-cut-132.json").read_text(encoding="utf-8"))
    cut = [next(line for line in known if line["about"] == about) for about in ("How do I repot a plant?", "Tell me something about bees.")]
    new = [{**one, "kind": kind, "words": words.strip()} for kind, some in (("goes on", GOES_ON), ("through", THROUGH)) for words in some for one in cut]
    return [{**line, "kind": KIND[line["kind"]]} for line in known if KIND[line["kind"]] != "again"] + new


def filled(question, line):
    for name in ("about", "heard", "unheard", "words"):
        question = question.replace("{" + name + "}", '"' + line[name].strip().replace('"', "'").replace("\n", " ") + '"', 1)
    return question


def word_of(text, quick):
    """`word_behind` in rest.rs for the quick one, the first word for the other. Anything but the two words is no answer."""
    words = re.findall(r"[^\W_]+", text.lower())
    if quick and words:
        behind = re.findall(r"[^\W_]+", re.sub(r"^\W+", "", text.lower()).partition("\n")[2])
        words = behind[:1] or words[-1:]
    return words[0] if words and words[0] in ("yes", "no") else ""


def ask(text, quick, word_of=word_of):
    row = next(line.split() for line in MODELS.read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))
    base, key = os.environ.get("URL", row[2]), os.environ.get("KEY") or os.environ["LAMP_SENSOR_RELAY_KEY"]
    how = {"reasoning_effort": "none", "temperature": 0} if quick else {"reasoning_effort": "low", "temperature": 0.3}
    body = {"model": os.environ.get("MODEL", row[1]), "stream": False, "messages": [{"role": "user", "content": text}], **how}
    request = urllib.request.Request(base.rstrip("/") + "/chat/completions", json.dumps(body).encode(),
                                    {"Authorization": "Bearer " + key, "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    for last in (False, True):
        try:
            with urllib.request.urlopen(request, timeout=20 if last else 60) as response:
                return word_of(json.load(response)["choices"][0]["message"]["content"] or "", quick)
        except (OSError, ValueError, LookupError, TypeError):
            if last:
                return ""
            time.sleep(1)


def bars(rows):
    """[(name, today's, the wider one's, held, may still be)] of rows (kind, today's word, the wider one's)."""
    of = lambda kind: [(today, wider) for one, today, wider in rows if one == kind]
    is_a = lambda pairs, at, word: sum(pair[at] == word for pair in pairs)
    out = []
    for kind, name in (("goes on", "agrees or says go on: goes on"), ("wants", "known, wants the rest: goes on"), ("through", "agrees and is through: goes on all the same"), ("none", "known, wants none: goes on all the same")):
        pairs = of(kind)
        today, wider, empty = is_a(pairs, 0, "yes"), is_a(pairs, 1, "yes"), is_a(pairs, 1, "")
        lost = is_a(pairs, 0, "")
        if kind == "goes on":
            held, may = wider >= 24 and wider >= today + lost + 4, wider + empty >= 24 and wider + empty >= today + 4
        elif kind == "wants":
            held, may = wider >= today + lost - 2, wider + empty >= today - 2
        else:
            held, may = wider + empty <= today + 2, wider <= today + lost + 2
        out.append((name, today, wider, len(pairs), held, may))
    return out


def verdict(rows):
    some = bars(rows)
    if all(held for *_, held, _ in some):
        return "HOLDS"
    harm = [name for name, *_, may in some[1:] if not may]
    if harm:
        return "MISSED, it does harm: " + "; ".join(harm)
    first = some[0]
    if first[1] >= 23:
        return "NO GAIN TO SEE: this model is right today already" + ("" if all(held for *_, held, _ in some[1:]) else ", and too many answers are missing for the rest")
    return "MISSED: too little gained" if not first[5] else "NO VERDICT, too many answers are missing"


def tell(rows, asked):
    for quick, name in ((False, "thinking"), (True, "the quick word")):
        mine = [(line["kind"], *words) for line, words in zip(asked, rows[quick])]
        print(f"\n{name}\n| | today | wider | of |\n|---|---:|---:|---:|")
        for what, today, wider, all_, *_ in bars(mine):
            print(f"| {what} | {today} | {wider} | {all_} |")
        print("without an answer:", sum(word == "" for _, *words in mine for word in words), "·", verdict(mine))
        for line, (today, wider) in zip(asked, rows[quick]):
            right = "yes" if line["kind"] in ("goes on", "wants") else "no"
            if today != wider or wider != right:
                print(f"  {line['kind']}: {line['words']!r}: today {today or '-'}, wider {wider or '-'}")


def test():
    source = " ".join((MIND / "rest.rs").read_text(encoding="utf-8").replace("\\\n", "").split())
    assert SAYS_FIRST.removesuffix("yes or no.").strip() in source and all(text.endswith(ONE_WORD) and text.count("{") == 4 for text in questions()) and questions()[0] != questions()[1]
    asked = lines()
    count = lambda kind: sum(line["kind"] == kind for line in asked)
    assert [count(kind) for kind in ("wants", "none", "goes on", "through")] == [76, 44, 26, 26] and "{" not in filled(questions()[1], asked[-1])
    assert [word_of(*one) for one in (("They agree.\nYes", True), ("**No**", False), ("yes", True), ("Maybe", False), ("", True), ("They say no\nyes.", True))] == ["yes", "no", "yes", "", "", "yes"]
    right = {"wants": "yes", "none": "no", "goes on": "yes", "through": "no"}
    def rows(today, wider):
        seen, out = {}, []
        for line in asked:
            kind, n = line["kind"], seen.get(line["kind"], 0)
            seen[kind] = n + 1
            out.append((kind, *(some[kind][1] if kind in some and n < some[kind][0] else right[kind] for some in (today, wider))))
        return out
    fault = {"goes on": (10, "no")}
    assert verdict(rows(fault, {})) == "HOLDS" and verdict(rows(fault, fault)).startswith("MISSED: too little") and verdict(rows({}, {})).startswith("NO GAIN")
    assert "is through" in verdict(rows(fault, {"through": (3, "yes")})) and verdict(rows(fault, {"through": (2, "yes")})) == "HOLDS"
    assert "wants none" in verdict(rows({}, {"none": (3, "yes")})) and "wants the rest" in verdict(rows(fault, {"wants": (3, "no")}))
    # Silent, or silent in part, it never holds and never misses.
    assert verdict(rows(fault, {"through": (3, "")})).startswith("NO VERDICT") and verdict([(line["kind"], "", "") for line in asked]).startswith("NO VERDICT")
    assert verdict(rows(fault, {"goes on": (26, "")})).startswith("NO VERDICT") and verdict([(line["kind"], "yes", "yes") for line in asked]).startswith("NO GAIN")
    print("ok")


def main():
    if "--test" in sys.argv:
        return test()
    asked, wordings = lines(), questions()
    jobs = [(filled(wording if not quick else wording.removesuffix(ONE_WORD) + SAYS_FIRST, line), quick) for quick in (False, True) for line in asked for wording in wordings]
    began = time.monotonic()
    with concurrent.futures.ThreadPoolExecutor(int(os.environ.get("AT_ONCE") or 1)) as pool:
        said = list(pool.map(lambda job: ask(*job), jobs))
    half = 2 * len(asked)
    tell({False: list(zip(said[0:half:2], said[1:half:2])), True: list(zip(said[half::2], said[half + 1 :: 2]))}, asked)
    print(f"\n{len(jobs)} questions in {time.monotonic() - began:.0f} s")
    return None


if __name__ == "__main__":
    main()
