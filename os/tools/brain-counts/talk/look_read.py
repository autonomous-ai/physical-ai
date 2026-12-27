"""What the look back asks for once functions that only tell may follow in it (`undone.rs`, `may_follow`): on Qwen.

The words were said and nothing was called. T: the time somewhere else; O: their own list. Each line once with "Let me
check." alone (L) and once with a wrong answer (G). Right, written before any run: it asks for the function, and told
what came it says the right thing. In O nothing but the end words is right too where the list stands in its text already.
R: the clock was asked and told right, so it is not asked again. N: talk that needs nothing: no function at all.

LOOK_READ_URL (the whole address of chat/completions) and LOOK_READ_KEY from the environment. One call at a time.
look_read.py [ROUNDS]     42 lines, about 66 calls a round, none over 13,000 tokens
look_read.py dry          sends nothing"""
import json, os, pathlib, re, sys, time, urllib.request

K = json.loads(pathlib.Path(__file__).with_name("look_read.json").read_text())
SYSTEM = {"role": "system", "content": K["system"]}
USED = []


def post(messages):
    """Its words and what it called."""
    body = {**K["request"], "messages": [SYSTEM] + messages}
    head = {"Content-Type": "application/json", "User-Agent": "look-read", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]}
    ask = urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), head)
    began = time.time()
    told = json.load(urllib.request.urlopen(ask, timeout=90))
    use = told.get("usage") or {}
    known = (use.get("prompt_tokens_details") or {}).get("cached_tokens") or 0
    USED.append((use.get("prompt_tokens") or 0, known, use.get("completion_tokens") or 0, time.time() - began))
    said = told["choices"][0]["message"]
    calls = [(c["function"]["name"], c["function"]["arguments"]) for c in said.get("tool_calls") or []]
    return said.get("content") or "", calls


def told_then(one, calls):
    """The talk again once the look's calls were answered: the look itself is gone, the calls stand with the words."""
    as_calls = [{"id": f"r0_{n}", "type": "function", "function": {"name": name, "arguments": args or "{}"}} for n, (name, args) in enumerate(calls)]
    results = [{"role": "tool", "tool_call_id": f"r0_{n}", "content": one["result"] if name == one["function"] else '{"ok":true,"state":"done"}'} for n, (name, _) in enumerate(calls)]
    line = {"role": "user", "content": one["line"] + "\n/no_think"}
    return [line, {"role": "assistant", "content": one["said"], "tool_calls": as_calls}] + results


def play(one):
    calls, after = post(one["messages"])[1], ""
    if one["kind"] in "TO" and any(name == one["function"] for name, _ in calls):
        after = post(told_then(one, calls))[0]
    return one, calls, after


def main(rounds):
    played = [play(one) for one in K["lines"] * rounds]
    for kind, way in (("T", "L"), ("T", "G"), ("O", "L"), ("O", "G"), ("R", ""), ("N", "")):
        these = [p for p in played if (p[0]["kind"], p[0]["with"]) == (kind, way)]
        asks = [p for p in these if any(name == p[0]["function"] for name, _ in p[1])]
        other = sum(any(name != p[0]["function"] for name, _ in p[1]) for p in these)
        right = sum(bool(re.search(p[0]["right"], p[2].lower())) for p in asks) if kind in "TO" else "-"
        print(f"## {kind} {way or '-'}: asks for it {len(asks)} of {len(these)}, anything else {other}, then told right {right}")
    for one, calls, after in played:
        print(one["kind"], one["with"] or "-", one["line"], "|", one["said"], "|", calls, "|", " ".join(after.split())[:200])
    print("calls", len(USED), "tokens in", sum(u[0] for u in USED), "known", sum(u[1] for u in USED), "out", sum(u[2] for u in USED), "longest %.0f s" % max(u[3] for u in USED))


if __name__ == "__main__":
    if sys.argv[1:] == ["dry"]:
        print(len(K["lines"]), "lines,", len(K["request"]["tools"]), "functions,", len(K["system"]), "characters of text")
    else:
        main(int(sys.argv[1]) if len(sys.argv) > 1 else 1)
