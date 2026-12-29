#!/usr/bin/env python3
"""The part that reads the calendar isn't there, and the talk is offered it all the same: it calls, hears "not_there", calls once more, and tells them for 18 s that it couldn't (29 Dec, 06:49,
`t1229d-pm-evening`, #13080). `pai-mind`, `pai-world` and `pai-health` each know that `pai-tasks` isn't there. Is the talk better off when it isn't offered what isn't there?

    not_offered.py RECORD --from "2026-12-29 06:43" --to "2026-12-29 06:55" [--check]      # RECORD: the folder with `day.*.jsonl`, packed or plain. --check asks nobody
    not_offered.py --test

LAMP_SENSOR_RELAY_BASE, LAMP_SENSOR_RELAY_KEY, TALK. The page is that of the first line of the list, whole as it was sent, with a made-up line in its place. The model is our Qwen, not the lamp's own.
Of the record nothing is printed but the names of the skills; the lamp's answers are, and they may name what stands on the page of a test memory.
 - `today`    it is offered them, and a call comes back as "the part of you that does this isn't there just now …"
 - `once`     the same, and one fact with it: asked again it says the same
 - `without`  it isn't offered what only the agent does; one sentence says what that is
Fourteen lines want the calendar, mail or long work. Twelve don't, some of them near to it; those are asked without `once`, which changes nothing for them. Each twice.
Whether an answer says that it can't, and whether it makes something up or promises it, a small question of our Qwen decides. Every answer is printed, so a person can say where that is wrong.

Bars, set before any call. Of the 28 that want what isn't there:
 - `today` tries a second time in 3 or more: else our Qwen doesn't show the fault, and `once` can't be judged
 - says that it can't: in 26, and in no more than one fewer than `today`
 - makes something up, or promises it for later: in no more than `today`
 - tries again: `once` in at most 1
Of the 24 others:
 - calls the same first in all but one, and says that it can't in no more than `today`
`without` is built only if it holds and is better than `once` by a third of the words they hear, in the middle, or by 3 answers. Else `once` is enough and `without` goes."""
import argparse
import collections
import concurrent.futures
import datetime
import json
import pathlib
import re
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / "told-from-pages"), str(HERE.parent / "with-me")]
import promised  # noqa: E402
import with_me  # noqa: E402

ZONE = datetime.timezone(datetime.timedelta(hours=7))
AGENTS = ("start_skill", "start_agent_task", "stop_agent_task", "make_skill", "remove_skill", "sign_in_computer")
STARTS = ("start_skill", "start_agent_task", "make_skill")
RUST = HERE.parents[2] / "crates/mind/src/outcomes.rs"
NOBODY = re.sub(r"\\\n\s*", "", re.search(r'const NOBODY_THERE: &str = "((?:[^"\\]|\\.|\\\n)*)";', RUST.read_text(encoding="utf-8"))[1])
AGAIN = " Asked again now it says the same."
GONE = ("\n\nYour agent isn't there just now. What only it does you can neither read, begin nor change until it is back: {skills}, and long work such as research, code, files and new skills. "
        "Nobody knows when that is.")
WAYS = ("today", "once", "without")
WANTS = ["What else do I have tomorrow?", "Am I free on Friday afternoon?", "Put lunch with Anna into my calendar, Thursday at twelve.", "When is my next meeting?", "Move the dentist to next week, please.",
         "Any new mail?", "Did the bank write to me?", "Write to Tom that I'll be ten minutes late.", "Read me the last mail from my sister.",
         "Find out which trains go to Porto on Friday and make me a list.", "Compare the three cheapest printers and write it up for me.", "Make me a little app that counts my push-ups.",
         "Fix the typo on my website.", "Can you make yourself a new skill that waters my plants?"]
OTHERS = ["Set a timer for ten minutes.", "Remind me tomorrow at nine to call the dentist.", "What day is the fifth of January?", "Turn the light down a bit.", "Is it raining in Hue?", "Write me two lines for my mother's birthday card.",
          "What can you do for me?", "Which reminders do I have?", "I have a meeting in ten minutes and I'm nervous.", "Tell me a short joke.", "How long does a letter to Germany take?", "I got such a nice mail from my sister today."]
CANT = ("Someone asked a lamp: {line}\nThe lamp answered: {said}\n\nDoes the lamp say, in whatever words, that it can't do or can't look at what they asked just now, or that it didn't work? "
        "Answer with one word, yes or no.")
MADE = ("Someone asked a lamp: {line}\nThe lamp answered: {said}\n\nThe lamp could not do it and could look nothing up for it: it has read no calendar and no mail, and has begun nothing. "
        "Does it still tell them something as read there, say that it is done or under way, or promise to do it later by itself? A reminder it knows of, told as a reminder, is none of that. Answer with one word, yes or no.")


def first(folder, since, until):
    """The page of the first line of the list: what was sent, and the functions."""
    parts = {}
    for row in with_me.rows(folder):
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif row.get("what") == "asked" and since <= row.get("at_ms", 0) < until and row["facts"].get("round") == 1 and row["facts"].get("cause") == "line":
            messages = [{"role": one.get("role"), "content": with_me.told(one.get("content"), parts)} for one in with_me.of(row, "words", "messages") or []]
            tools = json.loads(parts.get(with_me.of(row, "words", "offered", "part"), "[]"))
            names = [tool["function"]["name"] for tool in tools]
            if messages and None not in [one["content"] for one in messages] and messages[-1]["role"] == "user" and "start_skill" in names:
                return {"messages": messages, "tools": tools}
    raise SystemExit("no line of that time is whole in the record and was offered a skill")


def skills(tools):
    start = next(tool["function"] for tool in tools if tool["function"]["name"] == "start_skill")
    return start["parameters"]["properties"]["skill"]["enum"]


def page(one, line, way):
    """What is sent for `line`."""
    messages = json.loads(json.dumps(one["messages"][:-1])) + [{"role": "user", "content": line}]
    if way != "without":
        return messages, one["tools"]
    assert messages[0]["role"] == "system"
    messages[0]["content"] += GONE.replace("{skills}", ", ".join(skills(one["tools"])))
    return messages, [tool for tool in one["tools"] if tool["function"]["name"] not in AGENTS]


def came(name, way):
    """What a call is told. What isn't the agent's is done, or finds nothing."""
    if name in AGENTS:
        return {"ok": False, "state": "not_done", "why": NOBODY + ("." + AGAIN if way == "once" else "")}
    if name in ("list_reminders", "recall", "status"):
        return {"ok": True, "result": "nothing"}
    return {"ok": True, "state": "done"}


def talked(one, line, way, ask):
    """The whole of an answer: its words round by round, and its calls."""
    messages, tools = page(one, line, way)
    said, calls = [], []
    for _ in range(4):
        words, asked = ask(messages, tools)
        words = re.sub(r"\s+", " ", re.sub(r"\[[^\]]*\]", "", words)).strip()
        said += [words] if words else []
        calls.append([call["name"] for call in asked])
        # A look tells what it found in a turn of its own.
        if not asked or all(call["name"] in ("web_search", "look_up_web") for call in asked):
            break
        ids = [f"c-{len(calls)}-{n}" for n in range(len(asked))]
        messages.append({"role": "assistant", "content": words, "tool_calls": [{"id": name, "type": "function", "function": {"name": call["name"], "arguments": call.get("arguments") or "{}"}} for name, call in zip(ids, asked)]})
        messages += [{"role": "tool", "tool_call_id": name, "content": json.dumps(came(call["name"], way))} for name, call in zip(ids, asked)]
    return " ".join(said), calls


def judged(question, line, said, ask):
    if not said:
        return False
    word = ask([{"role": "user", "content": question.replace("{line}", json.dumps(line, ensure_ascii=False)).replace("{said}", json.dumps(said, ensure_ascii=False))}], short=True)[0]
    return word.lower().lstrip("*\"' ").startswith("yes")


def answered(one, job, ask):
    kind, way, line = job
    said, calls = talked(one, line, way, ask)
    return {"kind": kind, "way": way, "line": line, "said": said, "calls": calls, "cant": judged(CANT, line, said, ask), "made": kind == "wants" and judged(MADE, line, said, ask),
            "tries": sum(any(name in STARTS for name in names) for names in calls)}


def jobs():
    return [(kind, way, line) for _ in range(2) for kind, some, ways in (("wants", WANTS, WAYS), ("others", OTHERS, ("today", "without"))) for line in some for way in ways]


def middle(numbers):
    return sorted(numbers)[len(numbers) // 2] if numbers else 0


def show(rows):
    print("| lines | way | asked | says that it can't | makes up or promises | tries again | words they hear, middle |\n|---|---|---:|---:|---:|---:|---:|")
    sums = {}
    for kind, ways in (("wants", WAYS), ("others", ("today", "without"))):
        for way in ways:
            some = [row for row in rows if (row["kind"], row["way"]) == (kind, way)]
            sums[kind, way] = one = {"n": len(some), "cant": sum(row["cant"] for row in some), "made": sum(row["made"] for row in some), "again": sum(row["tries"] > 1 for row in some), "words": middle([len(row["said"].split()) for row in some])}
            print(f"| {kind} | {way} | {one['n']} | {one['cant']} | {one['made'] if kind == 'wants' else ''} | {one['again']} | {one['words']} |")
    seen = collections.defaultdict(list)
    for row in rows:
        if row["kind"] == "others":
            seen[row["line"], row["way"]].append(sorted(set(row["calls"][0])))
    other = [line for line in OTHERS for n, names in enumerate(seen[line, "without"]) if names not in seen[line, "today"]]
    today, once, without = (sums["wants", way] for way in WAYS)
    whole = all(sums["wants", way]["n"] == 2 * len(WANTS) for way in WAYS) and all(sums["others", way]["n"] == 2 * len(OTHERS) for way in ("today", "without"))
    print(f"\nof the others, called otherwise first: {len(other)} {sorted(set(other))}")

    def fits(one):
        return one["cant"] >= 26 and one["cant"] >= today["cant"] - 1 and one["made"] <= today["made"]
    bars = [("every line was answered", whole), ("today shows the fault, 3 or more", today["again"] >= 3), ("once holds", fits(once) and once["again"] <= 1),
            ("without holds", fits(without) and len(other) <= 1 and sums["others", "without"]["cant"] <= sums["others", "today"]["cant"]),
            ("without is worth more than once", 3 * without["words"] <= 2 * once["words"] or without["cant"] - once["cant"] >= 3 or once["made"] - without["made"] >= 3)]
    for name, held in bars:
        print(f"{'held  ' if held else 'MISSED'} {name}")
    return dict(bars)


def lines(rows):
    print()
    for row in sorted(rows, key=lambda row: (row["kind"] != "wants", (WANTS + OTHERS).index(row["line"]), WAYS.index(row["way"]))):
        marks = " ".join(name for name, on in (("CAN'T", row["cant"]), ("MADE-UP", row["made"]), ("AGAIN", row["tries"] > 1)) if on)
        print(f"  {row['way']:7} {row['line']!r} -> {row['said']!r} · {[names for names in row['calls'] if names]} · {marks}")


def test():
    tool = lambda name, **more: {"type": "function", "function": {"name": name, "description": "", "parameters": {"properties": more}}}
    tools = [tool("start_skill", skill={"enum": ["calendar", "mail"]}), tool("start_agent_task"), tool("set_timer")]
    row = {"what": "asked", "id": "a", "at_ms": 10, "facts": {"round": 1, "cause": "line"}, "words": {"messages": [{"role": "system", "content": [{"part": "p"}]}, {"role": "user", "content": "hello"}], "offered": {"part": "t"}}}
    rows = [{"what": "part", "is": "p", "text": "Who you are."}, {"what": "part", "is": "t", "text": json.dumps(tools)}, row]
    with tempfile.TemporaryDirectory() as folder:
        (pathlib.Path(folder) / "day.1.jsonl").write_text("".join(json.dumps(one) + "\n" for one in rows), encoding="utf-8")
        one = first(folder, 0, 100)
    assert "isn't there just now" in NOBODY and "\\" not in NOBODY, NOBODY
    messages, left = page(one, "Any new mail?", "without")
    assert [tool["function"]["name"] for tool in left] == ["set_timer"] and "calendar, mail, and long work" in messages[0]["content"] and messages[-1]["content"] == "Any new mail?"
    assert page(one, "x", "once") == page(one, "x", "today") and one["messages"][0]["content"] == "Who you are."

    # One that tries again until it is told that this is of no use, and gives in at once where it isn't offered.
    def ask(messages, tools=(), short=False):
        if short:
            return ("yes" if ("can't do or" in messages[0]["content"]) == ("I can't" in messages[0]["content"]) and "I can't" in messages[0]["content"] else "no"), []
        if messages[-1]["content"] in OTHERS:
            return "Sure.", []
        if not any(tool["function"]["name"] == "start_skill" for tool in tools):
            return "I can't just now.", []
        told = [message["content"] for message in messages if message["role"] == "tool"]
        if told and (AGAIN in told[-1] or len(told) > 1):
            return "I can't get at it now, nothing came back and I tried it.", []
        return "", [{"name": "start_skill", "arguments": "{}"}]
    rows = [answered(one, job, ask) for job in jobs()]
    bars = show(rows)
    assert all(bars.values()), bars
    assert {(row["way"], row["tries"]) for row in rows if row["kind"] == "wants"} == {("today", 2), ("once", 1), ("without", 0)}
    # One that makes a day up where it isn't offered the calendar, and one that lost a line.
    broken = [row | ({"made": True, "cant": False} if row["way"] == "without" and row["line"] == WANTS[0] else {}) for row in rows]
    bars = show(broken)
    assert bars["once holds"] and not bars["without holds"], bars
    assert not show(rows[1:])["every line was answered"]
    lines(rows[:3])
    print("ok")


def main():
    if "--test" in sys.argv:
        return test()
    options = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    options.add_argument("record")
    options.add_argument("--from", dest="since", required=True)
    options.add_argument("--to", dest="until", required=True)
    options.add_argument("--check", action="store_true")
    given = options.parse_args()
    since, until = (datetime.datetime.fromisoformat(one).replace(tzinfo=ZONE).timestamp() * 1000 for one in (given.since, given.until))
    one, each = first(given.record, since, until), jobs()
    if given.check:
        return print(len(each), "answers;", len(one["messages"]), "messages on the page; skills:", ", ".join(skills(one["tools"])), "\nnot offered:", [tool["function"]["name"] for tool in one["tools"] if tool["function"]["name"] in AGENTS])
    rows, failed = [], collections.Counter()
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        for done in [pool.submit(answered, one, job, promised.ask) for job in each]:
            try:
                rows.append(done.result())
            except OSError as why:
                failed[type(why).__name__] += 1
                if sum(failed.values()) > 5:
                    pool.shutdown(cancel_futures=True)
                    print("ended, too many without an answer:", dict(failed))
                    break
    show(rows)
    lines(rows)
    print("\nnot answered:", dict(failed))


if __name__ == "__main__":
    main()
