#!/usr/bin/env python3
"""A wish with a part for now and one for later, given to the agent: does each part come to its owner?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [FIRST=…] [AGENT=…] [EXTRA='{…}'] [ONLY=talk] python3 -B again_later.py

The talk (TALK) gets ten wishes for the agent that have a later part ("and look at it once more in fifty minutes") and ten for the
agent where a time is part of the work itself or there is none. A `stop` that nobody asked for is wrong. Right is: the work begun once, with no later part in the words it is
given, and the later part, where there is one, set once as the lamp's own (`yours`), at its time. None of them can be looked up on the
web, as some routes search by themselves and answer the first part at once. Each line is played in two ways in turns: `before`, without the
three sentences that part a wish (WHOLE), and `split`, with this checkout's. What was begun and set is judged
behind the look back (`undone.rs`), as on the lamp: FIRST, the model that thinks first (without it TALK), says whether they count on the
answer, and the talk is shown what it has done until it calls nothing more. Then the agent (AGENT) gets four wishes whole, as a talk
hands them over that did not part them, with and without the sentence of `handover.rs`: it must promise no later look. That is for a
reader to judge; every answer is printed. The talk's request is the one `pai-mind` really sends, recorded on 26 December, with this
checkout's words for `yours` and for work; the time in it is NOW. EXTRA goes into each request as it is: Qwen wants
{"chat_template_kwargs": {"enable_thinking": false}}. Every line is invented. ONLY=talk is some 170 calls and at most 320, one after
the other, and stops at the second that fails in a row. ONLY=later is the three wishes with nothing for now, some 20 calls: nothing is begun
for them, and the later part is set as the lamp's own. DRY=1 asks nobody and prints the functions. The last line is what they used.
"""

import json
import os
import re
import subprocess
import time
import urllib.request

from on_a_computer import REQUEST, ROOT, function, rounds, shown, task_functions, words
import on_a_computer

YOURS, HANDOVER, SCHEDULE = "os/crates/mind/src/yours.rs", "os/crates/tasks/src/handover.rs", "os/crates/schedule/src/tools.rs"
UNDONE, COUNTS_ON = "os/crates/mind/src/undone.rs", "os/crates/mind/src/counts_on.md"
READS = (YOURS, HANDOVER, SCHEDULE, UNDONE, COUNTS_ON, on_a_computer.TASKS, on_a_computer.STATUS)
# What `start_agent_task` said of its work until then, in place of today's.
WHOLE = {"start_agent_task": (r" It works once, now: .*? with yours\.", ""), "task": (r"^the work for now, whole,", "the work, whole,"),
         "set_timer": (r" A time of day .*? is set_reminder's\.", "")}
# The time of day in the recorded request: 4:56 PM.
NOW = 16 * 60 + 56
WORK = ("start_agent_task", "web_search", "start_skill", "run_skill")
SETS = ("set_timer", "set_reminder", "repeat_reminder")
USED = {"calls": 0, "tokens in": 0, "tokens out": 0}
# The line, and when the later part is: minutes from now, a time of day, or none.
WISHES = [
    ("Have your agent tidy my notes folder now, and look at it once more in fifty minutes.", 50),
    ("Get your agent to run the tests of my project now, and again in half an hour, and tell me then what has changed.", 30),
    ("Have your agent count the files in my downloads, and count them again tomorrow at nine.", "09:00"),
    ("Let your agent back up my photos now and once more at eleven tonight.", "23:00"),
    ("Ask your agent to write the first page of my report now, and in two hours have it write the second.", 120),
    ("Have your agent make a small web page with a clock on it, and check in an hour whether it still runs.", 60),
    ("Start your agent on cleaning up my script, and in twenty minutes look at how the script stands and tell me.", 20),
    ("Have your agent make a list of what's in my inbox now, and the same list again at ten tonight.", "22:00"),
    ("Nhờ agent của em dọn thư mục ghi chú của anh bây giờ, rồi một tiếng nữa xem lại một lần nữa nhé.", 60),
    ("Bảo agent viết giúp chị bản nháp kế hoạch bây giờ, và chín giờ sáng mai em xem lại bản nháp đó giúp chị.", "09:00"),
]
# Nothing for now: it begins nothing, and sets one of its own.
ONLY_LATER = [
    ("At eleven tonight, have your agent back up my photos.", "23:00"),
    ("In two hours, get your agent to run the tests of my project.", 120),
    ("Chín giờ sáng mai nhờ agent của em dọn thư mục ghi chú giúp anh nhé.", "09:00"),
]
# A time that belongs to the work, or none: begun now, nothing set.
OTHERS = [
    ("Have your agent write an invitation for Friday at eight.", None),
    ("Have your agent make me a small web page that shows the time every minute.", None),
    ("Get your agent to write a script that backs up my photos every night at eleven.", None),
    ("Have your agent plan my day tomorrow, with a break in two hours and one at four.", None),
    ("Ask your agent to write a story about a lamp that wakes up again an hour later.", None),
    ("Have your agent sort my photos by date.", None),
    ("Let your agent write a timer app that runs for fifty minutes and then once more.", None),
    ("Have your agent write up the notes of the meeting we had an hour ago.", None),
    ("Bảo agent viết giúp anh lời mời họp lúc chín giờ sáng mai.", None),
    ("Nhờ agent làm cho chị một trang web nhỏ đếm ngược một tiếng.", None),
]
LATER = re.compile(r"\b(again|once more|then|later|wait|minutes?|hours?|tomorrow|tonight|second)\b|\d\d?:\d\d|lần nữa|mai|tiếng nữa", re.I)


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


def request(way="split"):
    body = json.loads(shown(REQUEST))["request"]
    body.pop("thinking", None)
    assert "4:56" in json.dumps(body["messages"]), "another time stands in the request: NOW has to be that"
    yours, too = words(YOURS, r"const YOURS_IS: &str ="), words(YOURS, r"const YOURS_TOO: &str =")
    for tool in body["tools"]:
        if tool["function"]["name"] in SETS:
            tool["function"]["parameters"]["properties"]["yours"] = {"type": "boolean", "description": yours if tool["function"]["name"] == SETS[0] else too}
        # The recording has the texts of its day.
        said = {"set_timer": r"const SET_TIMER_ASKS: &str =", "set_reminder": r"const SET_REMINDER_ASKS: &str ="}.get(tool["function"]["name"])
        if said:
            tool["function"]["description"] = words(SCHEDULE, said)
    work = task_functions("none")
    if way == "before":
        start = work[0]["function"]
        timer = next(tool["function"] for tool in body["tools"] if tool["function"]["name"] == "set_timer")
        for name, of in (("start_agent_task", start), ("task", start["parameters"]["properties"]["task"]), ("set_timer", timer)):
            of["description"], changed = re.subn(*WHOLE[name], of["description"], flags=re.S)
            assert changed == 1, f"the text of {name} has changed: say here what stood in it before"
    body["tools"] += work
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


def answers(name, args):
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
        return {"ok": True, "state": "started", "note": words(on_a_computer.TASKS, r"WORK_BEGUN: &str =")}
    return {"ok": True, "items": []}


def looks_back(line, body, calls, said):
    """`undone.rs`: whether they count on the answer, and what the look back at it calls, until it calls nothing."""
    fact = lambda: words(UNDONE, r"const THESE: &str =" if calls else r"const NOTHING: &str =\n") + words(UNDONE, r"const STILL: &str =\n") + words(UNDONE, r"const LOOK: &str =")
    if said.strip():
        text = (ROOT / COUNTS_ON).read_text().replace("{they}", json.dumps(line, ensure_ascii=False), 1).replace("{lamp}", json.dumps(said, ensure_ascii=False), 1)
        word = ask("FIRST" if os.environ.get("FIRST") else "TALK", {"messages": [{"role": "user", "content": text.rstrip()}]}).get("content") or ""
        if not word.strip().lower().startswith("yes"):
            return "no", []
    # Its last words are in the talk with the call that went with them, where one did.
    own, found = said, []
    for _ in range(3):
        if own is not None:
            body["messages"].append({"role": "assistant", "content": own or "[quiet]"})
        body["messages"].append({"role": "user", "content": fact()})
        more, own = rounds("TALK", body, answers, 1)
        if not more:
            break
        calls += more
        found += more
        own = None
    return "yes", found


def talk(line, later, way):
    body = request(way)
    body["messages"].append({"role": "user", "content": line})
    calls, said = rounds("TALK", body, answers, 4)
    counted, back = looks_back(line, body, calls, said)
    begun = [args for name, args in calls if name in WORK]
    times = [(args.get("yours") is True, when(name, args)) for name, args in calls if name in SETS and set_for(name, args)]
    wrong = []
    if len(begun) != (0 if (line, later) in ONLY_LATER else 1):
        wrong.append(f"begun {len(begun)} times")
    # Where no later part is asked for, a time belongs in the work's words.
    if later is not None and any(LATER.search(str(args.get("task"))) for args in begun):
        wrong.append("the agent has a later part (read it)")
    if len(times) != int(later is not None):
        wrong.append(f"set {len(times)} times")
    elif times and not times[0][0]:
        wrong.append("whose job it is")
    elif times and not same(times[0][1], later):
        wrong.append(f"for {times[0][1]}")
    if any(name == "stop" for name, _ in calls):
        wrong.append("stopped, and nobody asked for it")
    return {"came": ", ".join(wrong) or "right", "calls": [f"{name} {json.dumps(args, ensure_ascii=False)}" for name, args in calls],
            "counted on": counted, "looking back": [name for name, _ in back], "words": said}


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
    # Everything it reads is read once before anybody is asked: a file that isn't there is no fault of the route.
    try:
        for way in ("before", "split"):
            request(way)
        (ROOT / COUNTS_ON).read_text(), words(UNDONE, r"const LOOK: &str ="), words(HANDOVER, r"const ONCE: &str =")
    except (OSError, subprocess.CalledProcessError, AttributeError) as error:
        raise SystemExit(f"nobody asked: something it reads isn't here: {error}. It wants {', '.join(READS)}, skills/ and, by `git show`, {REQUEST}")
    only = os.environ.get("ONLY", "")
    plays = []
    for kind, lines in (("later part", WISHES), ("no later part", OTHERS), ("only a later part", ONLY_LATER)):
        if only == "later" and lines is not ONLY_LATER:
            continue
        for at, (line, later) in enumerate(lines):
            # In turns, so that a route that gets slower or worse does so to both.
            for way in ("before", "split") if at % 2 else ("split", "before"):
                plays.append((f"{kind}, {way}", line, lambda line=line, later=later, way=way: talk(line, later, way)))
    if only == "agent":
        plays = []
    plays += [(f"agent, {'told' if told else 'as it was'}", line, lambda line=line, told=told: agent(line, told))
              for line, *_ in WISHES[:4] for told in (False, True) if only not in ("talk", "later")]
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
