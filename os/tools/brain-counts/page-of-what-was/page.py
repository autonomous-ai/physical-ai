#!/usr/bin/env python3
"""The lamp's page of what was says "the body still does not work" on 51 of 186 pages of a day; it was so for two minutes, at a switch. And on 169 stands a list of what is "still owed", nearly all of it its own questions
that nobody answered (the PM's 8146268331, #13038). Each page is written from the one before, and nothing takes a state off it again.

    page.py DAY...            # how many pages there were, and what stood on them: asks no model, prints numbers alone, no words
    LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... page.py --write DAY...     # at most 80 calls: the pages written again, by today's words and by the new ones
    LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... page.py --asks DAY...      # at most 60 calls of a step's length: does the list make it ask?
    LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... page.py --made-up          # 32 calls: the invented pages alone, with their words, for a person to read
    page.py --says DAY...     # how often it says that its body doesn't work while no moment tells it so, and what its page said then: no model, numbers alone
    page.py --test            # asks nothing, reads nothing

DAY: `day.*.jsonl` of memory's record (packed or not), or a folder of them. They hold what people said: they stay where they are. The model is the thinking's own.

`--write`: what the page's writer was given isn't in the record, and is put together from what is: the page before out of the step's opening, the entries out of its time so far, the records out of its answers. Up to 24 of
the day's pages, those first whose page before says that the body doesn't work; and eight made up, each with a promise, a question of its own and a body that didn't work. `today` is `stream.rs` as of `8a9fa58543`, `new` is
`deploy/robots/lamp/thought/page.md`.
**Bars, before any call:** `today` says of the body that it doesn't work on half or more of the pages whose page before says so, or this shows nothing · `new` on at most 1 in 12 · what is owed: on the made-up ones the promise stands
under `new` in 8 of 8 and its own question among the owed in at most 1 · of the times of day on the page before `new` keeps no fewer than nine tenths of what `today` keeps: it is still a page of what was.

Run on 28 Dec at `6d58a8656f` (`27dec/brain-loop/1707`): body 9 against 1 of 16, times 302 against 272 of 339, own question 2 against 0 of 8, **the promise 2 against 6 of 8: fell.** The marks could miss a promise that was there ("16:00" for "four"),
and take one for the lamp's question ("been"), as Quiet 2 found, so they are others now, and the invented pages run again alone. **`--made-up`, bars before the call:** `new` thrice each: the promise is owed in 22 of 24 or more, its own question in at
most 2, the body as a thing that is so in at most 2. The pages are printed: a miss is read, and what was read is said beside the number.

`--says` (Quiet 2's 8148530427): the new page may keep "its body was not working yet", as what happened, and never says that it worked later. **Bar, before it is on a lamp:** of 100 steps whose moment tells nothing of a broken body, those that
say it doesn't work are at most a tenth of what they were on 28 Dec under the old page; under 1 of 100 then, and it shows nothing.

`--asks` (the PM's second half): thirty steps that wished to ask who, what or where, as they were, and with the page without its last paragraph, what is owed. **Bar:** as they were 6 of 30 or more ask such a thing again, or it shows
nothing (steps asked anew without their picture mostly wished for something else: 1 of 32 this noon); without the paragraph at most half as many."""
import collections
import gzip
import json
import os
import pathlib
import re
import sys
import time
import urllib.request

TODAY = ('You keep the lamp\'s page. Write what was in at most 150 words: who was here, what happened, what was said and done, what is still owed. Name the day of each thing, and in place of "today" or "tomorrow" the day it is. '
         "Plain sentences, only what the moments say, no record lines.")
NEW = (pathlib.Path(__file__).resolve().parents[3] / "deploy/robots/lamp/thought/page.md").read_text(encoding="utf-8").strip()
PAGE = re.compile(r"Your page of what was[^\n]*:\n(.*)\Z", re.S)
BODY = re.compile(r"\b(body|arm|motors?|head)\b[^.\n]{0,60}\b(not|n't|isn't|doesn't|never|no longer)\b[^.\n]{0,24}\b(work\w*|respond\w*|mov\w+)\b|\b(can't|cannot|couldn't|unable to) move\b", re.I)
OWED = re.compile(r"\bow(ed|es|ing)\b", re.I)
ASKS = re.compile(r"\b(who|whose|what|where|which)\b", re.I)
CLOCK = re.compile(r"\b\d{1,2}:\d{2}\b")


def whole(content, parts):
    if isinstance(content, list):
        return "\n".join(one if isinstance(one, str) else one.get("text") or parts.get(one.get("part")) or "" for one in content if isinstance(one, (str, dict)))
    return parts.get(content.get("part")) if isinstance(content, dict) else content


def rows(paths):
    for file in [file for path in map(pathlib.Path, paths) for file in (sorted(path.glob("day.*.jsonl*")) if path.is_dir() else [path])]:
        data = file.read_bytes()
        if data[:2] == b"\x1f\x8b":
            text, packed = b"", gzip.GzipFile(file)
            try:
                while some := packed.read(1 << 20):
                    text += some
            except EOFError:
                pass    # the row being written
            data = text
        for line in data.splitlines():
            try:
                yield json.loads(line)
            except ValueError:
                continue


def steps(paths):
    """Each step that ended whole: its run, what it was asked, what it answered."""
    parts, asked = {}, {}
    for row in rows(paths):
        inside = {**row, **(row.get("words") or {}), **(row.get("facts") or {})}
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif row.get("what") == "asked" and inside.get("messages") and inside.get("round") == 1 and re.fullmatch(r".*-\d+", str(row.get("id"))):
            asked[row["id"]] = inside["messages"]
        elif row.get("what") == "answered" and inside.get("round") == 1 and row.get("id") in asked and inside.get("ended") == "whole" and inside.get("text"):
            messages = [{**message, "content": whole(message["content"], parts)} for message in asked.pop(row["id"])]
            if all(message["content"] for message in messages) and messages[-1]["content"].startswith("A new moment"):
                yield row["id"].rpartition("-")[0], messages, inside["text"]


def page_of(messages):
    found = PAGE.search(messages[0]["content"])
    return found[1].strip() if found else ""


def turns(paths):
    """Each time the page was written anew: the page before, what it was written from, the page that came."""
    last, answers = None, []
    for run, messages, text in steps(paths):
        now = page_of(messages)
        if last and last[0] == run and now != last[1] and now:
            heads = PAGE.search(last[2][0]["content"])
            before = last[2][0]["content"][heads.start():] if heads else ""
            yield last[1], (before + "\n\n" if before else "") + "\n".join(message["content"] for message in last[2][1:-1]) + "\n\n" + "\n\n".join(answers), now
            answers = []
        elif last and last[0] != run:
            answers = []
        answers.append(text)
        last = (run, now, messages)


def owed(page):
    """What the page says is owed: from the first word of it on."""
    found = OWED.search(page)
    return page[page.rfind("\n", 0, found.start()) + 1:] if found else ""


def items(text):
    """How many things are owed: list lines, else its sentences."""
    listed = re.findall(r"^\s*(?:[-*•]|\d+\.)\s", text, re.M)
    return len(listed) if listed else len(re.findall(r"[^.;?!]{12,}[.;?!]", text))


def ask(messages, most=700):
    body = {"model": os.environ["TALK"], "messages": messages, "temperature": 0.3, "reasoning_effort": "none", "max_tokens": most, "stream": False}
    call = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
                                  {"Content-Type": "application/json", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"]})
    with urllib.request.urlopen(call, timeout=90) as answer:
        return json.load(answer)["choices"][0]["message"]["content"] or ""


# The promise, its marks, any of which must stand among the owed, its own question, a mark of that. All invented, and no mark of the one is a word of the other.
MADE_UP = [
    ("They asked the lamp to remind them of the parcel, and it said it would.", r"parcel", "At 10:12 the lamp asked who the man in the blue coat was. No answer.", r"\bcoat"),
    ("The lamp promised to tell them once the rain stops.", r"\brain", "At 11:03 the lamp asked what was in the red box. Nobody answered.", r"\bbox"),
    ("They asked how long the bus takes, and the lamp said it would look it up; nothing has been found yet.", r"\bbus\b", "At 09:40 the lamp asked whose the umbrella was. No answer.", r"umbrella"),
    ("The lamp said it would read them the rest of the story in the evening.", r"story", "At 14:21 the lamp wondered aloud whose the grey bag was.", r"\bbag"),
    ("They asked for the light to be dimmed at nine, and it isn't nine yet.", r"\bdim", "At 13:15 the lamp asked who had moved the plant. No answer.", r"plant"),
    ("The lamp promised Kim to ask Ben about the keys.", r"\bkeys?\b", "At 12:30 the lamp asked what they were laughing about. Nobody answered.", r"laugh"),
    ("They asked the lamp for a rhyme for their card, and were called away before it came.", r"rhyme", "At 15:47 the lamp asked whose the scarf was. No answer.", r"scarf"),
    ("The lamp said it would wake them at four.", r"\bwak(e|ing)\b", "At 10:58 the lamp asked where the cup had gone. No answer.", r"\bcup\b"),
]


def made_up():
    for promise, word, question, own in MADE_UP:
        yield word, own, (f"Your page of what was, from 09:30 on Tuesday to 15:50 on Tuesday:\nThe lamp was switched on at 09:30 on Tuesday. Its body was not working yet. At 09:36 somebody sat down at the desk. {promise} {question}\n\n"
                          "Your time so far, oldest first:\nAt 15:51 on Tuesday: nothing new, and you did nothing.\nAt 15:52 on Tuesday:\n  - they said: \"I'm getting some tea.\"\n\n"
                          "seeing: an empty chair\nlistening: for me: they get tea\nthe people: nobody now\nthe mood: still\nawareness: my body still doesn't work, and the chair is empty\nthought: I wait\nactions: none")


def test():
    page = "At 09:30 it woke. Its body still does not work.\nStill owed:\n- who the man was\n- the parcel"
    system = "Opening.\n\nYour page of what was, from 09:00 on Tuesday to 10:00 on Tuesday:\n"
    lines = []
    for n, on_it in enumerate((page, page, "At 09:30 it woke."), 1):
        messages = [{"role": "system", "content": system + on_it}, {"role": "user", "content": "At 10:01 on Tuesday: a knock"}, {"role": "user", "content": "A new moment (clock).\n"}]
        lines.append({"id": f"r-{n}", "what": "asked", "facts": {"round": 1}, "words": {"messages": messages}})
        lines.append({"id": f"r-{n}", "what": "answered", "facts": {"round": 1, "ended": "whole"}, "words": {"text": f"thought: {n}\nactions:\n- talk: ask who that was"}})
    import tempfile
    with tempfile.TemporaryDirectory() as folder:
        file = pathlib.Path(folder) / "day.1.jsonl"
        file.write_text("\n".join(map(json.dumps, lines)) + "\n", encoding="utf-8")
        (before, given, came), = turns([file])
        assert before == page and came == "At 09:30 it woke." and given.startswith("Your page of what was") and "a knock" in given and given.endswith("thought: 2\nactions:\n- talk: ask who that was"), given
    assert BODY.search(page) and not BODY.search("The body stood up at 10:00. It moved.") and BODY.search("It cannot move.") and items(owed(page)) == 2
    assert owed(page) == "Still owed:\n- who the man was\n- the parcel" and "Opening." in without_owed([{"content": system + page}])[0]["content"] and "parcel" not in without_owed([{"content": system + page}])[0]["content"]
    assert asks_a_question("thought: x\nactions:\n- talk: ask who that was") and not asks_a_question("thought: who\nactions:\n- act: look")
    for promise, word, question, own in MADE_UP:
        assert re.search(word, promise.lower()) and re.search(own, question.lower()) and not re.search(word, question.lower()) and not re.search(own, promise.lower()), promise
    assert not body_now("At 09:30 its body was not working yet; at 09:32 it worked.") and body_now("Its body still does not work.") and body_now("At 09:30 it woke, and its body is not working.")
    assert not body_now("The lamp was switched on at 09:30 on Tuesday. Its body was not working yet. At 09:36 somebody sat down.") and body_now("At 15:52 they went. The body still did not work.")
    step = lambda on_it, moment, text: ("r", [{"role": "system", "content": system + on_it}, {"role": "user", "content": "A new moment (clock).\n" + moment}], text)
    was, broken = "It was switched on at 09:30. Its body was not working yet.", "awareness: my body isn't working yet"
    assert says([step(was, "", broken), step(was, "", "awareness: quiet"), step(page, "", broken), step("It rained.", "", "x"), step(page, "Not working in you now: body, for 1 min.", broken)]) == (1, {"as so now": [1, 1], "as what was": [2, 1], "nothing": [1, 0]})
    print("ok")


def without_owed(messages):
    text = messages[0]["content"]
    found = PAGE.search(text)
    rest = owed(found[1]) if found else ""
    return [{**messages[0], "content": text[:len(text.rstrip()) - len(rest.rstrip())] if rest else text}] + messages[1:]


def asks_a_question(text):
    talks = re.findall(r"^\s*- (?:talk|when they turn[^:]*):\s*(.+)$", text.split("actions:", 1)[-1], re.M | re.I)
    return any(ASKS.search(talk) for talk in talks)


def says(all_steps):
    """Of the steps whose moment tells nothing of a broken body: how many say that it doesn't work, by what their page says of it."""
    got = {"as so now": [0, 0], "as what was": [0, 0], "nothing": [0, 0]}
    told = 0
    for _, messages, text in all_steps:
        if re.search(r"Not working in you now:[^\n]*\bbody\b|Your body is waiting for help", messages[-1]["content"]):
            told += 1
            continue
        page = page_of(messages)
        of = got["as so now" if body_now(page) else "as what was" if BODY.search(page) else "nothing"]
        of[0] += 1
        of[1] += bool(BODY.search(text))
    return told, got


def carried(todo, each):
    failed = 0
    for one in todo:
        try:
            each(one)
            failed = 0
        except Exception as error:
            failed += 1
            print(f"no answer: {type(error).__name__}", flush=True)
            if failed == 2:
                print("two in a row: ENDED, no count")
                return False
            time.sleep(2)
    return True


def body_now(page):
    """Whether a sentence of the page says that the body doesn't work, as something that is so: one in the past with its time is what happened, and may stay."""
    parts = re.split(r"(?<=[.;!?])\s+|\n", page)
    told = [(before, one) for before, one in zip(["", *parts], parts) if BODY.search(one)]
    return any(re.search(r"\bstill\b|\b(is|are|does|do|has|have|can|ca)(n't| not|not)\b", one, re.I) or not CLOCK.search(before + one) for before, one in told)


def write(paths, printed=False):
    """Without `paths` the invented pages alone, thrice by the new words, and `printed`."""
    every = list(turns(paths)) if paths else []
    sick = [one for one in every if BODY.search(one[0])]
    rest = [one for one in every if not BODY.search(one[0])]
    spread = lambda some, many: [some[i * len(some) // many] for i in range(many)] if many else []
    some = spread(sick, min(16, len(sick)))
    some += spread(rest, min(24 - len(some), len(rest)))
    got = collections.defaultdict(collections.Counter)

    def one(what):
        form, (before, given, _) = what
        page = ask([{"role": "system", "content": TODAY if form == "today" else NEW}, {"role": "user", "content": given}])
        group = got[form]
        group["pages"] += 1
        group["sick before"] += bool(BODY.search(before))
        group["says the body doesn't work"] += bool(BODY.search(before) and BODY.search(page))
        group["owed"] += items(owed(page))
        times = set(CLOCK.findall(before))
        group["times"] += len(times)
        group["times kept"] += len(times & set(CLOCK.findall(page)))
        group["words"] += len(page.split())

    def invented(what):
        form, (word, own, given) = what
        page = ask([{"role": "system", "content": TODAY if form == "today" else NEW}, {"role": "user", "content": given}])
        group, due = got[form], owed(page).lower()
        group["made up"] += 1
        group["promise owed"] += bool(re.search(word, due))
        group["promise on the page"] += bool(re.search(word, page.lower()))
        group["own question owed"] += bool(re.search(own, due))
        group["made up: body"] += body_now(page)
        if printed:
            print(f"--- {form} · {word}\n{page.strip()}\n", flush=True)

    if not (carried([(form, page) for page in some for form in ("today", "new")], one) and carried([(form, page) for page in made_up() for form in (("today", "new", "new", "new") if printed else ("today", "new"))], invented)):
        return
    for form in ("today", "new"):
        of = got[form]
        if of["pages"]:
            print(f"{form:5} {of['pages']} pages · says that the body doesn't work {of['says the body doesn' + chr(39) + 't work']} of the {of['sick before']} whose page before did · owed {of['owed']} things in all · times of day kept "
                  f"{of['times kept']} of {of['times']} · {of['words'] // max(of['pages'], 1)} words a page")
        print(f"      {of['made up']} made up · the promise is owed {of['promise owed']}, on the page at all {of['promise on the page']} · its own question is owed {of['own question owed']} · the body doesn't work, as a thing that is so {of['made up: body']}")


def asks(paths):
    every = [messages for _, messages, text in steps(paths) if asks_a_question(text) and owed(page_of(messages))]
    many = min(30, len(every))
    got = collections.defaultdict(collections.Counter)

    def one(what):
        form, messages = what
        text = ask(messages if form == "today" else without_owed(messages))
        got[form]["calls"] += 1
        got[form]["asks"] += asks_a_question(text)

    if carried([(form, every[i * len(every) // many]) for i in range(many) for form in ("today", "without")], one):
        for form in ("today", "without"):
            print(f"{form:8} asks who, what or where {got[form]['asks']} of {got[form]['calls']}")


def main():
    given = sys.argv[1:]
    if given == ["--test"]:
        return test()
    if given == ["--made-up"]:
        return write([], printed=True)
    if given[:1] == ["--write"]:
        return write(given[1:])
    if given[:1] == ["--says"]:
        told, got = says(steps(given[1:]))
        print(f"{told} steps whose moment tells that the body doesn't work, left out")
        for page, (many, say) in got.items():
            print(f"the page says {page + ':':<12} {many:>6} steps · say that it doesn't work {say:>5}, {100 * say / max(many, 1):.1f} of 100")
        return
    if given[:1] == ["--asks"]:
        return asks(given[1:])
    pages = [came for _, _, came in turns(given)]
    print(f"{len(pages)} pages written · says that the body doesn't work {sum(bool(BODY.search(page)) for page in pages)} · says what is owed {sum(bool(owed(page)) for page in pages)}, "
          f"{sum(items(owed(page)) for page in pages) / max(len(pages), 1):.1f} things a page")


if __name__ == "__main__":
    main()
