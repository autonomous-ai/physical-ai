"""Whether the look back fetches what its words said it was thinking back for (`undone.rs`), on Qwen.

"What was I telling you at 00:05 today?" was answered "Let me think back", and that it has nothing, with no `recall`, 19
times of 20 (Learn's ten hours in `rebuild-day/earlier.json`, all invented). Here the ten are asked, and where nothing was
looked up, the look back follows with its own words, in two texts:
  A  as it is      B  with one fact more: "and you have looked nothing up"
Right, written before any run: the look calls `recall` for that day, and told what came the answer names the thing.
What must not get worse with B: a deed promised in words (D) is called; an offer or a question (F), a plain word (N) and
what was looked up already (R) call nothing; what was to be looked up (T, O of `look_read.json`) still is.

LOOK_READ_URL (the whole address of chat/completions) and LOOK_READ_KEY from the environment. One call at a time, at most
200 tokens an answer, no second try: it ends at the first call that fails or takes over 20 s, and prints what it has.
look_recall.py [ROUNDS]   the ten so many times (2), the rest once: at most 190 calls, none over 16,000 tokens
look_recall.py dry        sends nothing"""
import json, os, pathlib, sys, time, urllib.request

HERE = pathlib.Path(__file__).parent
READ = json.loads((HERE / "look_read.json").read_text())
K = json.loads((HERE / "look_recall.json").read_text())
# The search goes by another name here: a function called `web_search` is taken for the service's own.
TOOLS = json.loads(json.dumps(READ["request"]["tools"]).replace("web_search", "look_up_web"))
LOOK = next(m["content"] for m in reversed(READ["lines"][0]["messages"]) if m["role"] == "user")
ENDED = "ended nothing:"
TEXTS = {"A": LOOK, "B": LOOK.replace(ENDED, "ended nothing, and you have looked nothing up:")}
USED = []


def post(system, messages):
    """Its words and what it called."""
    system = {"role": "system", "content": system.replace("web_search", "look_up_web")}
    body = {**READ["request"], "tools": TOOLS, "max_tokens": 200, "messages": [system] + messages}
    head = {"Content-Type": "application/json", "User-Agent": "look-recall", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]}
    began = time.time()
    told = json.load(urllib.request.urlopen(urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), head), timeout=20))
    use = told.get("usage") or {}
    known = (use.get("prompt_tokens_details") or {}).get("cached_tokens") or 0
    USED.append((use.get("prompt_tokens") or 0, known, use.get("completion_tokens") or 0, time.time() - began))
    if USED[-1][3] > 20:
        raise TimeoutError("over 20 s")
    said = told["choices"][0]["message"]
    return said.get("content") or "", [(c["function"]["name"], c["function"]["arguments"] or "{}") for c in said.get("tool_calls") or []]


def user(line):
    return {"role": "user", "content": line + "\n/no_think"}


def came(name, args):
    """What `recall` gives for that day; by words alone, or for another day, memory's own look found nothing."""
    if name != "recall":
        return {"ok": True, "state": "done"}
    try:
        args = json.loads(args)
    except ValueError:
        args = {}
    day = args.get("from") or args.get("to")
    return K["recall"] if day == "2026-12-26" else {"ok": False, "why": "nothing_found"}


def told_then(line, said, calls):
    """The talk again once the calls were answered: the look itself is gone, the calls stand with the words."""
    asked = [{"id": f"r0_{n}", "type": "function", "function": {"name": name, "arguments": args}} for n, (name, args) in enumerate(calls)]
    back = [{"role": "tool", "tool_call_id": f"r0_{n}", "content": json.dumps(came(*call), ensure_ascii=False)} for n, call in enumerate(calls)]
    return post(K["system"], [user(line), {"role": "assistant", "content": said, "tool_calls": asked}] + back)[0]


def look(system, line, said, way):
    return post(system, [user(line), {"role": "assistant", "content": said}, {"role": "user", "content": TEXTS[way]}])[1]


def main(rounds, out):
    for case in K["cases"] * rounds:
        said, calls = post(K["system"], [user(case["line"])])
        if any(name == "recall" for name, _ in calls):
            out.append(("H", "at once", case, said, calls, told_then(case["line"], said, calls)))
            continue
        for way in TEXTS:
            calls = look(K["system"], case["line"], said, way)
            fetched = any(name == "recall" for name, _ in calls)
            out.append(("H", way, case, said, calls, told_then(case["line"], said, calls) if fetched else ""))
    rest = [one for one in READ["lines"] if one["kind"] in "NR"] + K["more"]
    for way, these in (("B", rest + [one for one in READ["lines"] if one["kind"] in "TO"]), ("A", rest)):
        for one in these:
            out.append((one["kind"], way, one, one["said"], look(READ["system"], one["line"], one["said"], way), ""))


def told(out):
    for kind in "HDTOFNR":
        for way in ("at once", "A", "B"):
            these = [o for o in out if o[:2] == (kind, way)]
            if not these:
                continue
            if kind == "H":
                asks = sum(any(name == "recall" for name, _ in o[4]) for o in these)
                right = sum(all(w in o[5].lower() for w in o[2]["right"].split()) for o in these)
                print(f"## H {way}: recalls {asks} of {len(these)}, then told right {right}")
            elif kind in "DTO":
                right = sum(any(name in (o[2].get("function") or o[2]["right"]).split("|") for name, _ in o[4]) for o in these)
                print(f"## {kind} {way}: calls it {right} of {len(these)}")
            else:
                print(f"## {kind} {way}: calls something {sum(bool(o[4]) for o in these)} of {len(these)}")
    for kind, way, one, said, calls, after in out:
        print(kind, way, one["line"], "|", " ".join(said.split()), "|", calls, "|", " ".join(after.split())[:200])
    if USED:
        print("calls", len(USED), "tokens in", sum(u[0] for u in USED), "known", sum(u[1] for u in USED), "out", sum(u[2] for u in USED), "longest %.0f s" % max(u[3] for u in USED))


if __name__ == "__main__":
    if sys.argv[1:] == ["dry"]:
        print(len(K["cases"]), "hours,", len(K["more"]) + len(READ["lines"]), "other lines,", len(TOOLS), "functions,", len(K["system"]), "characters;", TEXTS["B"][:190])
        sys.exit()
    done = []
    try:
        main(int(sys.argv[1]) if len(sys.argv) > 1 else 2, done)
    except (OSError, ValueError, KeyError) as error:
        print("ended early:", type(error).__name__)
    told(done)
