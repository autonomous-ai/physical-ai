#!/usr/bin/env python3
"""Can "does a skill fit?" be asked shorter? It goes out 258 times an hour, 23 of 607 named a skill (this morning's films, 8242492680 on #13331), and asked less often it names some too late.
So the PM, 8242531774: the same questions, with the skills' own list and the last two minutes alone.

    python3 -B a_shorter_skill_question.py RECORD --day YYYY-MM-DD --from HH:MM --to HH:MM --check      how long each part is; no model, no key
    KEY=… python3 -B a_shorter_skill_question.py RECORD --day … --from … --to …                         asks our Qwen, one at a time; URL and MODEL as with `with_me.py`
    python3 -B a_shorter_skill_question.py --test

RECORD: the folder with `day.*.jsonl`. **They are people's words. They go to the thinking's own model, as they did that day, and nowhere else: this prints numbers and the names of skills.**

**The ways**
- `whole`: word for word as the lamp asked. *The same moment asked again names the same skill perhaps one time in five (36 of 175, 30 December), so nothing is held against the lamp's own answer, only against this way.*
- `near`: the list of skills with what it says of each ("You last did it 40 min ago"), the job, all of "Now:", and of the day what its last two minutes hold. Without the page memory gives, the summary of the talk and the older day.
- `said`: that, the page (who they are, what they asked of it), and of the older day what the lamp said and what was said to it (Quiet's way, `without_the_day.py`): "not now" of an hour ago stands nowhere else.
  If `near` loses and this one doesn't, it was one of those two.
Of the day a block counts as near by its clock, which has whole minutes: so it is two to three.

**The moments:** every one that brought a skill, four times each way, and forty-eight others spread evenly over the stretch, once each. Asked in turns, so that a route that gets worse does so to all.

Asked as `fits.rs` asks (`route::thinking_first`): it thinks a little first.

**Bars, set on 31 December, 10:30, before any run:** a way is worth building if
1. it takes at most half the tokens of `whole`, by the server's own count;
2. where the lamp picked, it names that same skill at least 8 times for each 10 of `whole`;
3. among the others it names one at most 2 times in 48 oftener than `whole`.
Under 15 hits of `whole` there is no verdict on the second. *And with 20 to 30 it sees a great loss, not a small one: a way that holds is counted again over a longer stretch before it's built.*"""
import argparse, collections, datetime, json, os, pathlib, re, sys, tempfile, time, urllib.error, urllib.request  # noqa: E401

import with_me
from a_skill_by_its_own import second
from with_me import ZONE, of, rows, told

WAYS = ("whole", "near", "said")
MOST = 5_000        # The lamp gives 1,000 for the answer and room for the thought on top (`Ask::of`).
PARTS = ("the skills and the job", "the page of memory", "the summary and the day", "now")
NEAR_MIN, TIMES, OTHERS, FEW = 2, 4, 48, 15


def cut(messages):
    """[the skills and the job, the page behind them, the day before "Now:", from "Now:" on], or None for a text that isn't built so."""
    system, moment = messages[0], messages[-1]
    head, line, tail = system.partition("\nMoments, and what was right:\n")
    before, now, after = ("\n" + moment).partition("\nNow:\n")
    if not line or not now:
        return None
    examples, gap, page = tail.partition("\n\n")
    return [head + line + examples, page if gap else "", before[1:], "Now:\n" + after]


def near(day, at_ms, said_too=False):
    """The blocks of the day whose clock is of the last [`NEAR_MIN`] minutes; what is before the day, a summary, isn't of it. With `said_too`, of the others what the lamp said and what was said to it."""
    day = day.partition("Your day so far, oldest first:\n")[2]
    now = datetime.datetime.fromtimestamp(at_ms / 1000, ZONE)
    kept = []
    for block in re.split(r"\n(?=At \d|Earlier)", day.strip("\n")):
        # A block of many moments says when its last was, in its first line or in one of its own (`Entry::words`, `Entry::quiet`).
        said = "\n".join(line for n, line in enumerate(block.split("\n")) if n == 0 or re.match(r"  - \d+ moments?\b", line))
        clocks = re.findall(r"(?:At|until|the last at) (\d+):(\d\d)( [AP]M)?", said)
        ago = [(now.hour * 60 + now.minute - (int(hour) % 12 + 12 * ("P" in half) if half else int(hour)) * 60 - int(minute)) % 1440 for hour, minute, half in clocks]
        if ago and min(ago) <= NEAR_MIN:
            kept.append(block)
        elif said_too and (lines := [line for line in block.split("\n") if re.match(r"\s+- (?:you said|they said to you|said to you, to stop or to wait)\b", line)]):
            kept.append("\n".join([re.sub(r":[^\d].*$|:$", ":", block.split("\n")[0]), *lines]))
    return kept


def ask(one, way):
    system, page, day, now = one["parts"]
    if way == "whole":
        return one["messages"]
    kept = near(day, one["at"], way == "said")
    moment = ("Your day so far, oldest first:\n" + "\n".join(kept) + "\n\n" if kept else "") + now
    return [{"role": "system", "content": system + ("\n\n" + page if page and way == "said" else "")}, {"role": "user", "content": moment}]


def named(text, offered):
    """As `fits.rs`: the first word, whatever marks are around it."""
    word = re.match(r"[^A-Za-z0-9]*([A-Za-z0-9_-]*)", text or "")[1]
    return word if word in offered else None


def moments(folder, since, until):
    """(every question that was answered whole, how many weren't built as we know)"""
    parts, waits, kinds, out, strange = {}, {}, {}, [], 0
    for row in rows(folder):
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
            continue
        facts, name = row.get("facts") or {}, row.get("id")
        if row.get("what") == "asked" and facts.get("cause") == "skills" and since <= row["at_ms"] < until:
            messages = [{"role": one.get("role"), "content": told(one.get("content"), parts)} for one in of(row, "words", "messages") or []]
            pieces = cut([one["content"] for one in messages]) if len(messages) == 2 and all(one["content"] for one in messages) else None
            if not pieces:
                strange += 1
                continue
            waits[name] = {"at": row["at_ms"], "messages": messages, "parts": pieces, "offered": set(re.findall(r"^- ([a-z0-9-]+): ", pieces[0].split("\n\n")[0], re.M))}
        elif row.get("what") == "asked" and facts.get("round") == 2 and name in waits:
            kinds[name] = second([told(one.get("content"), parts) for one in of(row, "words", "messages") or []])
        elif row.get("what") == "answered" and name in waits:
            one = waits.pop(name)
            skill, each = kinds.pop(name, None) or (None, None)
            text = (of(row, "words", "text") or "").strip()
            if facts.get("ended") == "whole":
                word = re.match(r"[^a-z0-9]*([a-z0-9_-]*)", text.lower())[1]
                one["pick"] = (skill if each is None or word in each else None) if skill else named(text, one["offered"])
                out.append(one)
    return sorted(out, key=lambda one: one["at"]), strange


def spread(some, most):
    return some if len(some) <= most else [some[n * len(some) // most] for n in range(most)]


def lengths(found):
    middle = lambda each: sorted(each)[len(each) // 2]
    whole = [sum(map(len, one["parts"])) for one in found]
    print(f"| in characters, of {len(found)} questions | the middle one | the longest | of 100 of all |\n|---|---:|---:|---:|")
    for n, part in enumerate(PARTS):
        each = [len(one["parts"][n]) for one in found]
        print(f"| {part} | {middle(each)} | {max(each)} | {round(100 * sum(each) / sum(whole))} |")
    print(f"| all, as asked | {middle(whole)} | {max(whole)} | 100 |")
    for way in WAYS[1:]:
        each = [sum(len(one["content"]) for one in ask(moment, way)) for moment in found]
        print(f"| `{way}` | {middle(each)} | {max(each)} | {round(100 * sum(each) / sum(whole))} |")


def call(messages, effort="low", most=MOST):
    """The answer, its tokens in, those of them the server had kept from before, and how long it took."""
    line = next(line.split() for line in (with_me.LAMP / "models").read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))
    base = (os.environ.get("URL") or line[2]).rstrip("/").removesuffix("/chat/completions")
    body = {"model": os.environ.get("MODEL") or line[1], "stream": False, "reasoning_effort": effort, "temperature": 0.3, "max_tokens": most, "messages": messages}
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(), {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    began = time.monotonic()
    with urllib.request.urlopen(request, timeout=60 if call.first else 20) as response:
        said = json.load(response)
    call.first = False
    usage = said.get("usage") or {}
    return said["choices"][0]["message"].get("content") or "", usage.get("prompt_tokens") or 0, (usage.get("prompt_tokens_details") or {}).get("cached_tokens") or 0, time.monotonic() - began


call.first = True


def verdict(sums, skills):
    print("\n| | tokens in, each | of them kept by the server | seconds, each | the lamp's own pick named again | another skill there | a skill among the others |\n|---|---:|---:|---:|---:|---:|---:|")
    each = lambda way, what: sums[way, what] / max(1, sums[way, "calls"])
    for way in WAYS:
        print(f"| `{way}` | {each(way, 'tokens'):.0f} | {each(way, 'kept'):.0f} | {each(way, 'took'):.2f} | {sums[way, 'hit']} of {sums[way, 'at a pick']} | {sums[way, 'else']} | {sums[way, 'named']} of {sums[way, 'at none']} |")
    print("\n| the lamp's pick | " + " | ".join(f"`{way}`" for way in WAYS) + " |\n|---|" + "---:|" * len(WAYS))
    for skill in sorted({skill for _, skill, _ in skills}):
        print(f"| {skill} | " + " | ".join(f"{skills[way, skill, 'hit']} of {skills[way, skill, 'of']}" for way in WAYS) + " |")
    print()
    held = {}
    share = lambda way, what, among: sums[way, what] / max(1, sums[way, among])
    for way in WAYS[1:]:
        less = 2 * each(way, "tokens") <= each("whole", "tokens") if sums["whole", "tokens"] else None
        keeps = None if sums["whole", "hit"] < FEW else 10 * share(way, "hit", "at a pick") >= 8 * share("whole", "hit", "at a pick")
        calm = share(way, "named", "at none") - share("whole", "named", "at none") <= 2 / OTHERS + 1e-9
        held[way] = (less, keeps, calm)
        say = {True: "HELD", False: "missed", None: "says nothing"}
        print(f"- `{way}`: at most half the tokens {say[less]} · the pick 8 of 10 as often {say[keeps]} · not oftener among the others {say[calm]}")
    return held


def count(found):
    picks, others = [one for one in found if one["pick"]], spread([one for one in found if not one["pick"]], OTHERS)
    jobs = [one for one in picks for _ in range(TIMES)] + others
    # Mixed, so that no kind of moment is asked in one go.
    jobs = [jobs[n] for start in range(7) for n in range(start, len(jobs), 7)]
    print(f"\n{len(picks)} moments with a pick, {TIMES} times each way; {len(others)} others, once each: {len(jobs) * len(WAYS)} calls\n", flush=True)
    sums, skills, late = collections.Counter(), collections.Counter(), 0
    for n, one in enumerate(jobs):
        for at in range(len(WAYS)):
            way = WAYS[(at + n) % len(WAYS)]
            try:
                text, tokens, kept, took = call(ask(one, way))
                late = 0
            except (urllib.error.URLError, TimeoutError, ValueError, KeyError) as why:
                late += 1
                print(f"call failed: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
                if late > 1 or isinstance(why, urllib.error.HTTPError) and why.code < 500:
                    verdict(sums, skills)
                    sys.exit("ended: it was refused, or two failed in a row")
                time.sleep(60)
                continue
            add(sums, skills, one, way, named(text, one["offered"]), tokens, kept, took)
        if n % 40 == 39:
            print(f"{n + 1} of {len(jobs)}", flush=True)
    return verdict(sums, skills)


def add(sums, skills, one, way, name, tokens, kept, took):
    for what, much in (("calls", 1), ("tokens", tokens), ("kept", kept), ("took", took)):
        sums[way, what] += much
    if one["pick"]:
        sums[way, "at a pick"] += 1
        sums[way, "hit"] += name == one["pick"]
        sums[way, "else"] += bool(name) and name != one["pick"]
        skills[way, one["pick"], "of"] += 1
        skills[way, one["pick"], "hit"] += name == one["pick"]
    else:
        sums[way, "at none"] += 1
        sums[way, "named"] += bool(name)


def test():
    # As the lamp asked until 31 December, with the skills in front.
    prompt = (with_me.LAMP / "thought/fits.md").read_text(encoding="utf-8").strip().partition("\n\nYour skills:\n")[0]
    prompt = prompt.replace(": they stand at the end.\n\n", ":\n- stand-up: a break You last did it 40 min ago.\n- sip-of-water: a sip\n\n")
    at = int(datetime.datetime(2026, 12, 31, 9, 47, 5, tzinfo=ZONE).timestamp() * 1000)
    day = "What was said before: Ana's page\n\nYour day so far, oldest first:\nAt 9:40 on Thursday 31 December 2026:\n  - 9:40 old\n  - you said: \"A sip?\"\n  - said to you, to stop or to wait: \"Not now.\"\nAt 9:44 on Thursday 31 December 2026: nothing new, and you did nothing.\nAt 9:45 on Thursday 31 December 2026:\n  - came\n  - laughed\nAt 9:47 on Thursday 31 December 2026:\n  - sat down\n\n"
    now = "Now:\nIt is 9:47 on Thursday 31 December 2026.\nJust now, oldest first:\n  - 2 s ago, arrived\n"
    rows_ = []
    for n, (then, answer) in enumerate([(None, "none"), (None, "**sip-of-water**: they cough"), ("You are about to use one of your skills, stand-up: a break\n\nIt comes in these kinds: stand_up, stretch. You are told your day so far", "stretch"), (None, None)]):
        row = lambda what, facts, words: rows_.append({"what": what, "id": f"r-{n}-fits", "at_ms": at + n, "facts": facts, "words": words})
        row("asked", {"cause": "skills", "round": 1}, {"messages": [{"role": "system", "content": prompt + "\n\nTheir page: Ana likes tea.\n\nMore of it."}, {"role": "user", "content": day + now}]})
        if then:
            row("asked", {"round": 2}, {"messages": [{"role": "system", "content": then}, {"role": "user", "content": now}]})
        if answer:
            row("answered", {"ended": "whole", "round": 1}, {"text": answer})
    rows_.append({"what": "asked", "id": "x-fits", "at_ms": at, "facts": {"cause": "skills", "round": 1}, "words": {"messages": [{"role": "system", "content": "Another text."}, {"role": "user", "content": now}]}})
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows_)))
        found, strange = moments(folder, 0, float("inf"))
    assert [one["pick"] for one in found] == [None, "sip-of-water", "stand-up"] and strange == 1, (found, strange)
    one = found[0]
    whole, short, page = (ask(one, way) for way in WAYS)
    assert whole == one["messages"] and one["offered"] == {"stand-up", "sip-of-water"}
    assert short[0]["content"] == prompt and short[1]["content"] == "Your day so far, oldest first:\nAt 9:45 on Thursday 31 December 2026:\n  - came\n  - laughed\nAt 9:47 on Thursday 31 December 2026:\n  - sat down\n\n" + now
    older = 'At 9:40 on Thursday 31 December 2026:\n  - you said: "A sip?"\n  - said to you, to stop or to wait: "Not now."\n'
    assert page[0]["content"] == whole[0]["content"] and page[1]["content"].replace(older, "") == short[1]["content"] != page[1]["content"], page[1]
    # Midnight, and a clock of twelve hours.
    late = int(datetime.datetime(2026, 12, 31, 0, 1, tzinfo=ZONE).timestamp() * 1000)
    assert len(near("Your day so far, oldest first:\nAt 23:50 on x:\nAt 23:59 on x:\nAt 0:01 on x:", late)) == 2
    assert len(near("Your day so far, oldest first:\nAt 11:59 PM on x:\nAt 12:01 AM on x:\nAt 12:01 PM on x:", late)) == 2
    many = "Your day so far, oldest first:\nEarlier: x\nAt 9:10 on x, 9 moments alike, the last at 9:46 on x: nothing new\nAt 9:10 on x:\n  - came\n  - 8 moments, the last at 9:47 on x: nothing\nAt 9:10 on x:\n  - they said: \"until 9:46\""
    assert [len(one) for one in near(many, at)] == [len(one) for one in many.split("\nAt 9:10")[1:3] for one in ["At 9:10" + one]], near(many, at)
    assert near("", late) == [] and ask({**one, "parts": [prompt, "", "", now]}, "near")[1]["content"] == now
    lengths(found)
    sums, skills = collections.Counter(), collections.Counter()
    pick, none = {"pick": "stand-up"}, {"pick": None}
    for n in range(80):
        for way, tokens, hits, wrong in (("whole", 4000, 20, 2), ("near", 1500, 16, 5), ("said", 2100, 15, 7)):
            add(sums, skills, pick, way, "stand-up" if n < hits else None, tokens, 0, 1.0)
            add(sums, skills, none, way, "stand-up" if n < wrong else None, tokens, 0, 1.0)
    assert verdict(sums, skills) == {"near": (True, True, True), "said": (False, False, False)}
    sums["whole", "hit"] = FEW - 1
    assert verdict(sums, skills)["near"][1] is None
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)
    found, strange = moments(given.record, ms(given.begin), ms(given.to))
    picks = collections.Counter(one["pick"] for one in found if one["pick"])
    print(f"{len(found)} questions with a whole answer, {sum(picks.values())} with a skill: " + (", ".join(f"{name} {n}" for name, n in picks.most_common()) or "none") + (f". Left out, their text isn't whole or not built as we know: {strange}" if strange else "") + "\n")
    if not found:
        sys.exit("NOTHING READ: no such question in that time")
    lengths(found)
    if given.check:
        return None
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    return count(found)


if __name__ == "__main__":
    main()
