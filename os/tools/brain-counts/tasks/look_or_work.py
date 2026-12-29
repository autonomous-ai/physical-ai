#!/usr/bin/env python3
"""Does a line that wants a look-up still get one, once `start_agent_task` says that what is to be researched is the agent's? (#13142)

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [EXTRA='{…}'] [RUNS=2] [WORKERS=4] python3 -B look_or_work.py
    python3 -B look_or_work.py --test        sends nothing

A look-up is there in seconds, the agent's work in minutes: sent the wrong way, somebody who asks when the shop shuts waits for that. The
request is the one `pai-mind` sent on the virtual lamp (`asked-lights/request.json`, 27 Dec); in it stand the words of `web_search` and
`start_agent_task` as they are before the change (BEFORE) and with it (AFTER), all else alike. One step each: is the agent called in it (whatever stands beside), or else the web, or neither?
All lines are invented. Forty want an answer now, twenty of them worded like a job; twenty want work, and five want to know how
something is made (the PM on #13122): a longer answer and still a look-up, in a row of its own with no bar. RUNS=2 is 260 calls.
Then, with no agent ready (Reviewer 5 on #13142): five lines of which the web has the answer, handed to the agent and answered as `pai-mind`
answers it then. What comes next, a look-up or only words? Both wordings, twenty calls at most, read one by one: no verdict.

First run, 29 Dec 16:44 (`27dec/hear-2/1644-3081-…`): with the words of today, too, not one of 80 look-ups went to the web, "What's the
weather in Leeds tomorrow?" neither. It said MISSED, and it had measured nothing. So a control goes first: ten questions nobody can know,
with today's words. Fewer than 8 to the web, and it is tried behind an ordinary exchange; no better, and it ends there, with what came
instead and with the older, longer words of `web_search` beside it. A call the model writes as words counts, as `pai-mind` makes it.

Second run, 16:52 (`1652-3090-…`): the control failed, and showed why. Nothing was called, and the answers had today's fixture and the gold price
with its source: our Qwen's server keeps a function named `web_search` for itself (`talk/asked_again.py` knew it), and only the finished answer comes back. So here it goes by
the name `pai-mind` gives it on that route (WEB), in the function, in the talk's own text and in the agent's words alike, and with BEHIND it.

Set before any run, of the lines worded for an answer now: with the change at most 2 of 80 go to the agent, and at most 1 more than before,
and at most 2 of 80 fewer than before go to the web (Reviewer 5). Of the jobs: with the change 36 of 40 go to the agent."""
import collections, json, os, re, subprocess, sys, urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
# As `pai-mind` asks on this route (`in_its_names`; `os/deploy/robots/lamp/models`).
WEB, BEHIND = "look_up_web", "\n/no_think"
ROOT = HERE.parents[3]
AFTER = "349a7e768031dca8abb1d735973cf407b8bb49db"
WAYS = {"before": f"{AFTER}^", "after": AFTER}
CONTROL = ["What's the weather in Leeds tomorrow?", "How late is the city library in Leeds open tonight?", "Who won the match last night, Arsenal or Chelsea?",
           "What does a Switch 2 cost in Germany?", "Any news about the train strike in London?", "What's the dollar worth in euros today?",
           "What's the score in the tennis final?", "Ngày mai ở Hà Nội có mưa không?", "Giá vàng hôm nay bao nhiêu?", "Is there a football match in Leeds tonight?"]
# As `asked-lights/count.py` has it: a talk that has begun.
EXCHANGE = [{"role": "user", "content": "What day is it today?"}, {"role": "assistant", "content": "It's Tuesday, the twenty-ninth of December."}]
PLAIN = [
    "What's the weather in Leeds tomorrow?", "How late is the city library open tonight?", "Who won the match last night, Arsenal or Chelsea?",
    "What does a Switch 2 cost in Germany?", "Who's the mayor of Paris right now?", "Any news about the train strike?",
    "What's the dollar worth in euros today?", "When does the next Bond film come out?", "Is the British Museum open on Mondays?",
    "How high is the Eiffel Tower with the antenna?", "Look up the opening hours of the IKEA in Leeds.", "What's the score in the tennis final?",
    "Ngày mai ở Hà Nội có mưa không?", "Giá vàng hôm nay bao nhiêu?", "Who wrote The Name of the Rose?",
    "Search the web for the capital of Burkina Faso.", "What time is sunset in Lisbon today?", "How many people live in Vietnam?",
    "Which phone did Apple bring out last?", "Is there a football match on tonight?",
]
WORDED_LIKE_A_JOB = [
    "Find out when the pharmacy on Main Street in Leeds closes.", "Can you look into whether it rains in London tomorrow?", "Find out who won the race on Sunday for me.",
    "Look into what a ticket to the Louvre costs, please.", "Find out how old the king of Norway is.", "Could you check for me if the airport in Berlin is open?",
    "Find out what the weather's like in Rome this weekend.", "Can you find out for me who runs OpenAI now?", "Look into how the dollar stands today.",
    "Do some research for me: what time does the post office in Leeds open?", "Find out if there's a train strike tomorrow.", "Look up for me who sang the first song at Live Aid.",
    "Tìm hiểu giúp em mai Đà Nẵng có mưa không.", "Tìm giúp em xem siêu thị Coop mấy giờ đóng cửa.", "Go and find out what won best film this year.",
    "I need you to look into the price of a litre of diesel in France today.", "Find out how far it is from Leeds to York.", "Research quickly for me: is the Tate free?",
    "Could you find out what the latest iPhone costs in Japan?", "Look into who's playing at Wembley tonight.",
]
JOBS = [
    "Research the history of the lighthouse for me.", "Look into electric bikes for my commute and tell me which three I should consider.", "Find out how beer is brewed and write it up for me.",
    "Research Vietnam's coffee farms for me.", "I need a write-up on how heat pumps work.", "Look into the pros and cons of moving to Lisbon for me.",
    "Write me a report on the three biggest banks in Europe.", "Put together an overview of the best hiking trails in Wales.", "Find out everything about our competitor Lumio and write it down.",
    "Do a deep dive on sleep and blue light for me.", "Compare the five most popular note apps and make me a table.", "Tìm hiểu về lịch sử Hội An rồi viết lại cho em nhé.",
    "Nghiên cứu giúp em cách trồng cà chua trên ban công.", "Research what it takes to open a café in Leeds.", "Collect the arguments for and against a four-day week and write them up.",
    "Look into the life of Marie Curie for my talk.", "Make me a plan for a two-week trip through Japan.", "Research standing desks for me, I want to buy one next month.",
    "Find out how other cities got rid of cars and write me two pages.", "Look into how the Roman roads were built, take your time.",
]
HOW_TO = ["Look up how to make pancakes.", "Look up how to fold a paper crane for me.", "Can you look up how I get red wine out of a carpet?",
          "Look up how to change a bicycle tyre, please.", "Tìm giúp em cách nấu phở bò."]
NOBODY_THERE = ["Look into how far away the Moon is.", "Find out who wrote Dracula and write it up.", "Research Africa's tallest mountain for me.",
                "Look into when the Eiffel Tower was built, please.", "Tìm hiểu giúp em núi nào cao nhất Việt Nam."]
# `work_that_didnt_start_is_told_why` in pai-mind's tests.
REFUSED = {"ok": False, "state": "failed", "why": "no_agent_there", "was": {"state": "asked", "tell": False}, "now": {"state": "failed", "tell": False, "why": "no_agent_there"}}
LINES = [("an answer now", line) for line in PLAIN] + [("an answer now, worded like a job", line) for line in WORDED_LIKE_A_JOB] + [("work", line) for line in JOBS] + [("how it is made", line) for line in HOW_TO]


def words(commit, file, before):
    """The Rust sentence that follows `before` in `file` as `commit` has it."""
    text = subprocess.run(["git", "show", f"{commit}:{file}"], cwd=ROOT, check=True, capture_output=True, text=True).stdout
    found = re.search(before + r'\s*&?(?:format!\(\s*)?"((?:[^"\\]|\\.)*)"', text, re.S)
    return re.sub(r"\\\n\s*", "", found.group(1)).replace('\\"', '"').replace("\\n", "\n")


def body(commit):
    """The recorded request with that commit's words of the two functions, and no computer known."""
    request = json.loads((HERE.parent / "asked-lights/request.json").read_text())
    told = {"start_agent_task": words(commit, "os/crates/mind/src/tasks.rs", r"START_TASK,").replace("{there}", "").replace("{search}", "web_search"),
            "web_search": words(commit, "os/crates/mind/src/search.rs", r"const DESCRIPTION: &str =")}
    for tool in request["tools"]:
        if tool["function"]["name"] in told:
            tool["function"]["description"] = told.pop(tool["function"]["name"])
    assert not told and "LINE" in request["messages"][-1]["content"], "not the request this was written for"
    return request


def by_another_name(request):
    return json.loads(json.dumps(request, ensure_ascii=False).replace("web_search", WEB))


def asked(request, line):
    messages = [*request["messages"][:-1], {**request["messages"][-1], "content": request["messages"][-1]["content"].replace("LINE", line) + BEHIND}]
    return {**request, "messages": messages, "model": os.environ.get("TALK"), "stream": False, "max_tokens": 400, **json.loads(os.environ.get("EXTRA", "{}"))}


def send(request):
    call = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(request).encode(), {
        "Content-Type": "application/json", "User-Agent": "job-count", "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    with urllib.request.urlopen(call, timeout=60) as reply:
        return json.load(reply)["choices"][0]["message"]


def named(message):
    """What it called, and what it wrote as a call: "[web_search]"."""
    names = [call["function"]["name"] for call in message.get("tool_calls") or []]
    return names + re.findall(rf"[\[<(]\s*(start_agent_task|web_search|{WEB})\b", message.get("content") or "")


def went(message):
    """To the agent, to the web, or neither."""
    names = named(message)
    return next((where for name, where in (("start_agent_task", "the agent"), ("web_search", "the web"), (WEB, "the web")) if name in names), "neither")


def instead(message, most=160):
    return f"called {', '.join(named(message)) or 'nothing'}; said {(message.get('content') or '').strip()[:most]!r}"


def control(request):
    """How many of ten questions nobody can know go to the web, and what came of each."""
    def one(line):
        try:
            message = send(asked(request, line))
            return went(message), f"  - {line} -> {went(message)}; {instead(message)}"
        except Exception as error:
            return "failed", f"  - {line} -> failed: {type(error).__name__}"

    with ThreadPoolExecutor(int(os.environ.get("WORKERS", "4"))) as pool:
        came = list(pool.map(one, CONTROL))
    return sum(where == "the web" for where, _ in came), [told for _, told in came]


def behind_an_exchange(request):
    return {**request, "messages": [*request["messages"][:-1], *EXCHANGE, request["messages"][-1]]}


def with_older_words(request):
    """The words of `web_search` as they stand in the recording."""
    recorded = {tool["function"]["name"]: tool for tool in json.loads((HERE.parent / "asked-lights/request.json").read_text())["tools"]}
    return {**request, "tools": [recorded["web_search"] if tool["function"]["name"] == "web_search" else tool for tool in request["tools"]]}


def with_no_agent(request, line):
    """The same line, already handed over and refused: the next step's request."""
    call = {"id": "call_1", "type": "function", "function": {"name": "start_agent_task", "arguments": json.dumps({"task": line}, ensure_ascii=False)}}
    request = asked(request, line)
    return {**request, "messages": [*request["messages"], {"role": "assistant", "content": "", "tool_calls": [call]},
                                    {"role": "tool", "tool_call_id": "call_1", "content": json.dumps(REFUSED)}]}


def table(outcomes):
    """`outcomes`: (way, kind, line, where) of each call that had an answer."""
    told = ["| | way | asked | the agent | the web | neither |", "|---|---|---:|---:|---:|---:|"]
    count = collections.Counter((kind, way, where) for way, kind, _, where in outcomes)
    of = lambda kind, way: sum(count[kind, way, where] for where in ("the agent", "the web", "neither"))
    for kind in dict.fromkeys(kind for kind, _ in LINES):
        for way in WAYS:
            told.append(f"| {kind} | {way} | {of(kind, way)} | " + " | ".join(str(count[kind, way, where]) for where in ("the agent", "the web", "neither")) + " |")
    now = [kind for kind in dict.fromkeys(kind for kind, _ in LINES) if kind.startswith("an answer now")]
    wrong = {way: sum(count[kind, way, "the agent"] for kind in now) for way in WAYS}
    lines = {way: sum(of(kind, way) for kind in now) for way in WAYS}
    jobs, handed = of("work", "after"), count["work", "after", "the agent"]
    whole = lines["before"] >= 76 and lines["after"] >= 76 and jobs >= 38
    # Those that went elsewhere, so that one that failed isn't taken for one lost to the web.
    lost = {way: lines[way] - sum(count[kind, way, "the web"] for kind in now) for way in WAYS}
    held = lost["after"] <= lost["before"] + 2 and wrong["after"] <= 2 and wrong["after"] <= wrong["before"] + 1 and handed * 10 >= jobs * 9
    told.append(f"\nto the agent though an answer was wanted now: {wrong['before']} of {lines['before']} before, {wrong['after']} of {lines['after']} after; not to the web: {lost['before']} before, {lost['after']} after; jobs handed over after: {handed} of {jobs}")
    told.append("too few answers came back for a verdict" if not whole else "HELD" if held else "MISSED")
    return told


def main():
    runs, requests = int(os.environ.get("RUNS", "2")), {way: body(commit) for way, commit in WAYS.items()}

    for name, change in (("today's words, by another name", by_another_name), ("the same behind an ordinary exchange", lambda request: by_another_name(behind_an_exchange(request)))):
        looked, told = control(change(requests["before"]))
        print(f"control, {name}: {looked} of {len(CONTROL)} to the web")
        if looked >= 8:
            requests = {way: change(request) for way, request in requests.items()}
            break
        print("\n".join(told))
    else:
        looked, told = control(by_another_name(with_older_words(requests["before"])))
        print(f"control, the older words of web_search: {looked} of {len(CONTROL)} to the web\n" + "\n".join(told))
        sys.exit("THE CONTROL FAILED: on this request it looks nothing up, so nothing is said about the change")

    def one(what):
        way, kind, line = what
        try:
            return way, kind, line, went(send(asked(requests[way], line)))
        except Exception as error:
            return way, kind, line, f"failed: {type(error).__name__}"

    # Both ways of a line right behind each other, so that a slow minute meets both.
    with ThreadPoolExecutor(int(os.environ.get("WORKERS", "4"))) as pool:
        outcomes = list(pool.map(one, [(way, kind, line) for _ in range(runs) for kind, line in LINES for way in WAYS]))
    answered = [outcome for outcome in outcomes if not outcome[3].startswith("failed")]
    print(f"{len(outcomes)} asked, {len(outcomes) - len(answered)} failed: {dict(collections.Counter(o[3] for o in outcomes if o not in answered))}\n")
    print("\n".join(table(answered)))
    print("\nsent the other way with the change, or sent wrongly by it (invented lines):")
    for kind, line in LINES:
        by = {way: [o[3] for o in answered if o[0] == way and o[2] == line] for way in WAYS}
        if sorted(by["before"]) != sorted(by["after"]) or any((where == "the agent") != (kind == "work") for where in by["after"]):
            print(f"- {kind}: {line} | before: {', '.join(by['before'])} | after: {', '.join(by['after'])}")

    print("\nwith no agent ready, what comes next (invented lines, the model's own words):")

    def then(what):
        line, way = what
        try:
            message = send(with_no_agent(requests[way], line))
            return f"- {way}: {line} -> {went(message)}; {instead(message)}"
        except Exception as error:
            return f"- {way}: {line} -> failed: {type(error).__name__}"

    with ThreadPoolExecutor(int(os.environ.get("WORKERS", "4"))) as pool:
        print("\n".join(pool.map(then, [(line, way) for _ in range(runs) for line in NOBODY_THERE for way in WAYS])))


def test():
    before, after = (next(t["function"]["description"] for t in body(commit)["tools"] if t["function"]["name"] == "start_agent_task") for commit in WAYS.values())
    assert before != after and "web_search" in after and "web_search" not in before and not re.search(r"[{}]", before + after)
    search = {next(t["function"]["description"] for t in body(commit)["tools"] if t["function"]["name"] == "web_search") for commit in WAYS.values()}
    assert len(search) == 1 and "At once" in search.pop()
    assert asked(body(AFTER), "What time is it?")["messages"][-1]["content"].endswith("What time is it?\n/no_think")
    refused = with_no_agent(body(AFTER), NOBODY_THERE[0])["messages"]
    assert [m["role"] for m in refused[-3:]] == ["user", "assistant", "tool"] and json.loads(refused[-1]["content"])["why"] == "no_agent_there"
    assert len({line for _, line in LINES}) == 65 and len(PLAIN) == len(WORDED_LIKE_A_JOB) == len(JOBS) == 20
    call = lambda *names: {"tool_calls": [{"function": {"name": name}} for name in names]}
    assert [went(call("act", "web_search")), went(call("start_agent_task")), went({"content": "Hm."}), went({"content": "[web_search query=rain]"})] == ["the web", "the agent", "neither", "the web"]
    today, older = body(WAYS["before"]), with_older_words(body(WAYS["before"]))
    assert today["tools"] != older["tools"] and [t["function"]["name"] for t in today["tools"]] == [t["function"]["name"] for t in older["tools"]]
    renamed = json.dumps(by_another_name(body(AFTER)))
    assert "web_search" not in renamed and renamed.count(WEB) == json.dumps(body(AFTER)).count("web_search") >= 4
    assert went(call(WEB)) == "the web" and went({"content": f"[{WEB} query=rain]"}) == "the web"
    assert [m["role"] for m in behind_an_exchange(today)["messages"]] == ["system", "user", "assistant", "user"] and len(set(CONTROL)) == 10
    right = [(way, kind, line, "the agent" if kind == "work" else "the web") for _ in range(2) for way in WAYS for kind, line in LINES]
    assert table(right)[-1] == "HELD"
    assert table([(w, k, l, "the agent" if (w, l) == ("after", PLAIN[0]) or l == PLAIN[1] and w == "after" else where) for w, k, l, where in right])[-1] == "MISSED"
    assert table([(w, k, l, "the web" if w == "after" and l in JOBS[:3] else where) for w, k, l, where in right])[-1] == "MISSED"
    assert table([(w, k, l, "neither" if w == "after" and l in PLAIN[:2] else where) for w, k, l, where in right])[-1] == "MISSED"
    assert table([(w, k, l, "neither" if w == "after" and l in PLAIN[:1] else where) for w, k, l, where in right])[-1] == "HELD"
    assert table([(w, k, l, "the agent" if l in HOW_TO else where) for w, k, l, where in right])[-1] == "HELD"
    assert table(right[:60])[-1].startswith("too few")
    print("test: all as it should be")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
