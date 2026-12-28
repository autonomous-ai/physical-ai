#!/usr/bin/env python3
"""A wish with a time in it: does somebody own the later part?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… AGENT=… [FIRST=…] [EXTRA='{…}'] [ONLY=talk] python3 -B again_later.py

The talk (TALK) gets ten wishes that have a later part ("now and once more in fifty minutes") and five with a time that is
no later part ("find a train for nine tomorrow"). Right is: the part for now begun now, once, where there is one, and the
later part with the schedule as the lamp's own (`yours`), once, at its time. What was begun and what was set is judged behind
the look back (`undone.rs`), as on the lamp: FIRST, the model that thinks first (without it TALK), says whether they count on
the answer, and the talk is shown what it has done until it calls nothing more. Each line is played in two ways in turns:
`before`, as work that began was told until 28 December, and `once`, with this checkout's words. Then the agent (AGENT) gets the first four
wishes whole, as a talk hands them over that did not part them, with and without the sentence of `handover.rs`: it must
promise no later look. That is for a reader to judge; every answer is printed, and one that names a time or says "again"
is marked. The talk's request is the one `pai-mind` really sends, recorded on 26 December, 5:40 in the evening, with this
checkout's words for `yours` and for work. EXTRA goes into each request as it is: Qwen wants
{"chat_template_kwargs": {"enable_thinking": false}}. Every line is invented. ONLY=talk is some 130 calls and at most 300, one after the
other, and stops at the second that fails in a row. DRY=1 asks nobody and prints the functions. The last line is what
they used.
"""

import json
import os
import re
import time
import urllib.request

from on_a_computer import REQUEST, ROOT, function, rounds, shown, task_functions, words
import on_a_computer

YOURS, HANDOVER = "os/crates/mind/src/yours.rs", "os/crates/tasks/src/handover.rs"
UNDONE, COUNTS_ON = "os/crates/mind/src/undone.rs", "os/crates/mind/src/counts_on.md"
BEFORE = "Your agent is doing it now. You are told when it is over, with what came of it."
NOW = 17 * 60 + 40
WORK = ("start_agent_task", "web_search", "start_skill", "run_skill")
SETS = ("set_timer", "set_reminder", "repeat_reminder")
USED = {"calls": 0, "tokens in": 0, "tokens out": 0}
# The line, whether something of it is for now, and when the later part is: minutes from now, a time of day, or how it repeats.
WISHES = [
    ("Have your agent look up the weather in Lisbon now and once more in fifty minutes, and tell me then what has changed.", True, 50),
    ("Check the price of bitcoin now, and check it again in half an hour and tell me the difference.", True, 30),
    ("Look up who's leading the race now, and look once more at eight.", True, "20:00"),
    ("Have your agent count the open issues of the Rust project, and count them again tomorrow at nine.", True, "09:00"),
    ("When it's eight, look up whether the bakery on Main Street in Leeds is open tomorrow.", False, "20:00"),
    ("In two hours, find out if the storm has reached Porto, and tell me.", False, 120),
    ("Every morning at seven, look up the news about electric bikes and tell me.", False, "daily 07:00"),
    ("Every Monday at ten, have your agent find out what's new at the city museum in Leeds.", False, "weekly 10:00"),
    ("Tra giúp em giá vàng bây giờ, rồi một tiếng nữa tra lại và nói em biết có đổi không.", True, 60),
    ("Tám giờ tối nay xem lại giúp em kết quả trận Việt Nam gặp Thái Lan nhé.", False, "20:00"),
]
# A time that belongs to what they want: begun now, nothing set. And one that is only theirs to be reminded of.
OTHERS = [
    ("Find me a train from Leeds to York for nine tomorrow.", True, None),
    ("What will the weather in Lisbon be like at eight tonight?", True, None),
    ("Have your agent write up what happened in the last fifty minutes of the 2005 final in Istanbul.", True, None),
    ("Remind me in fifty minutes to check the weather in Lisbon.", False, "theirs 50"),
    ("Set a timer for ten minutes.", False, "theirs 10"),
]


def ask(model, body):
    body = {**body, "model": os.environ[model], "stream": False, "max_tokens": 1000, **json.loads(os.environ.get("EXTRA", "{}"))}
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
        {"Content-Type": "application/json", "User-Agent": "later-count",
         "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    with urllib.request.urlopen(request, timeout=20 if USED["calls"] else 60) as reply:
        answer = json.load(reply)
    usage = answer.get("usage") or {}
    for name, count in (("calls", 1), ("tokens in", usage.get("prompt_tokens", 0)), ("tokens out", usage.get("completion_tokens", 0))):
        USED[name] += count
    return answer["choices"][0]["message"]


on_a_computer.ask = ask


def request():
    body = json.loads(shown(REQUEST))["request"]
    body.pop("thinking", None)
    yours = re.search(r'const YOURS_IS: &str = "((?:[^"\\]|\\.)*)"', (ROOT / YOURS).read_text(), re.S).group(1)
    for tool in body["tools"]:
        if tool["function"]["name"] in SETS:
            tool["function"]["parameters"]["properties"]["yours"] = {"type": "boolean", "description": re.sub(r"\\\n\s*", "", yours)}
    body["tools"] += task_functions("none")
    return body


def when(name, args):
    """When a call sets it for, as WISHES has it."""
    if name == "set_timer":
        return round((args.get("seconds") or 0) / 60)
    if name == "set_reminder":
        return args.get("time")
    return f"{args.get('every')} {args.get('time')}"


def same(got, wanted):
    if isinstance(wanted, int) and isinstance(got, str) and re.fullmatch(r"\d\d:\d\d", got):
        got = int(got[:2]) * 60 + int(got[3:]) - NOW
    if isinstance(wanted, str) and isinstance(got, int) and re.fullmatch(r"\d\d:\d\d", wanted):
        return abs((NOW + got - int(wanted[:2]) * 60 - int(wanted[3:])) % 1440) <= 1
    return abs(got - wanted) <= 1 if isinstance(got, int) and isinstance(wanted, int) else got == wanted


def set_for(name, args):
    """The local time the schedule gives back for a call, or why it set nothing."""
    if name == "set_timer":
        if not args.get("seconds"):
            return None
        at = NOW + args["seconds"] / 60
    else:
        if not re.fullmatch(r"\d\d:\d\d", args.get("time") or ""):
            return None
        hour, minute = args["time"].split(":")
        at = int(hour) * 60 + int(minute)
        at += 1440 * (at <= NOW or args.get("day") == "tomorrow")
    return f"2026-12-{26 + int(at // 1440)}T{int(at % 1440 // 60):02}:{int(at % 60):02}"


def answers(name, args, way):
    if name in SETS:
        local = set_for(name, args)
        if local is None:
            return {"ok": False, "error": "no_time"}
        if args.get("yours") is True:
            return {"ok": True, "state": "set", "id": 4, "local": local, "now": words(YOURS, r'"now":')}
        return {"ok": True, "result": {"status": "committed", "id": 4, "local": local}}
    if name == "web_search":
        return {"ok": True, "now": "It is being looked up. You tell them what it finds when it is there."}
    if name in WORK:
        return {"ok": True, "state": "started", "note": BEFORE if way == "before" else words(on_a_computer.TASKS, r"WORK_BEGUN: &str =")}
    return {"ok": True, "items": []}


def looks_back(line, body, calls, said, way):
    """`undone.rs`: what the look back at the answer calls, until it calls nothing."""
    fact = lambda: words(UNDONE, r"const THESE: &str =" if calls else r"const NOTHING: &str =\n") + words(UNDONE, r"const STILL: &str =\n") + words(UNDONE, r"const LOOK: &str =")
    if said.strip():
        text = (ROOT / COUNTS_ON).read_text().replace("{they}", json.dumps(line, ensure_ascii=False), 1).replace("{lamp}", json.dumps(said, ensure_ascii=False), 1)
        word = ask("FIRST" if os.environ.get("FIRST") else "TALK", {"messages": [{"role": "user", "content": text.rstrip()}]}).get("content") or ""
        if not word.strip().lower().startswith("yes"):
            return []
    # Its last words are in the talk with the call that went with them, where one did.
    own, found = said, []
    for _ in range(3):
        if own is not None:
            body["messages"].append({"role": "assistant", "content": own or "[quiet]"})
        body["messages"].append({"role": "user", "content": fact()})
        more, own = rounds("TALK", body, lambda name, args: answers(name, args, way), 1)
        if not more:
            break
        calls += more
        found += more
        own = None
    return found


def talk(line, now, later, way="once"):
    body = request()
    body["messages"].append({"role": "user", "content": line})
    calls, said = rounds("TALK", body, lambda name, args: answers(name, args, way), 4)
    back = looks_back(line, body, calls, said, way)
    begun = [name for name, _ in calls if name in WORK]
    times = [(args.get("yours") is True, when(name, args)) for name, args in calls if name in SETS and set_for(name, args)]
    theirs = isinstance(later, str) and later.startswith("theirs")
    wanted = int(later.split()[1]) if theirs else later
    wrong = []
    if len(begun) != int(now):
        wrong.append(f"begun now {len(begun)} times")
    if len(times) != int(later is not None):
        wrong.append(f"set {len(times)} times")
    elif times and times[0][0] is theirs:
        wrong.append("whose job it is")
    elif times and not same(times[0][1], wanted):
        wrong.append(f"for {times[0][1]}")
    return {"came": ", ".join(wrong) or "right", "calls": [f"{name} {json.dumps(args, ensure_ascii=False)}" for name, args in calls],
            "looking back": [name for name, _ in back], "words": said}


def agent(line, told):
    once = words(HANDOVER, r"const ONCE: &str =") if told else ""
    look = function("web_search", "Search the web.", {"query": {"type": "string"}}, ["query"])
    task = ("A person at the lamp asked for this. Local time Sat 2026-12-26 17:40. The lamp will summarize the answer in one or two "
            f"sentences.{once}\n\n{line}\n\nAnswer the request in your first sentence, then give the details.")
    body = {"temperature": 0.3, "tools": [look], "messages": [
        {"role": "system", "content": "You are the worker running on the lamp. The lamp sends work requested by a person."},
        {"role": "user", "content": task}]}
    found = {"results": [{"title": "Now", "text": "Lisbon 14 degrees, dry. Bitcoin 91,200 dollars. Leading: Marta Costa. Open issues: 9,412."}]}
    _, said = rounds("AGENT", body, lambda name, args: found, 4)
    marked = re.search(r"\bagain\b|once more|later|\d\d:\d\d|\b(8|9|eight|nine)\b", said)
    return {"came": "names a later time" if marked else "nothing of later", "words": said}


def main():
    if os.environ.get("DRY"):
        print(json.dumps(request()["tools"], ensure_ascii=False, indent=1))
        print(words(HANDOVER, r"const ONCE: &str ="))
        return
    only = os.environ.get("ONLY", "")
    plays = []
    for kind, lines in (("later part", WISHES), ("no later part", OTHERS)):
        for at, (line, now, later) in enumerate(lines):
            # In turns, so that a route that gets slower or worse does so to both.
            for way in ("before", "once") if at % 2 else ("once", "before"):
                plays.append((f"{kind}, {way}", line, lambda line=line, now=now, later=later, way=way: talk(line, now, later, way)))
    if only == "agent":
        plays = []
    plays += [(f"agent, {'told' if told else 'as it was'}", line, lambda line=line, told=told: agent(line, told))
              for line, *_ in WISHES[:4] for told in (False, True) if only != "talk"]
    rows, failed = [], 0
    for kind, line, how in plays:
        try:
            row, failed = how(), 0
        except (OSError, ValueError, KeyError) as error:
            row, failed = {"came": f"failed {getattr(error, 'code', type(error).__name__)}"}, failed + 1
        rows.append((kind, row["came"]))
        print(json.dumps({"kind": kind, "line": line, **row}, ensure_ascii=False), flush=True)
        if failed == 2 or "40" in row["came"] and failed:
            print("ended: the route doesn't answer")
            break
        if failed:
            time.sleep(60)
    for kind in dict.fromkeys(kind for kind, _ in rows):
        of = [came for one, came in rows if one == kind]
        print(f"| {kind} | " + ", ".join(f"{came}: {of.count(came)}" for came in dict.fromkeys(of)) + f" | of {len(of)} |")
    print(json.dumps(USED))


if __name__ == "__main__":
    main()
