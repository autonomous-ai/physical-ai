"""Whether the talk's words come in the same ask as the call they belong to, on Qwen, in two texts taken in turn.

A deed that is done in 0.05 s is followed by a second whole ask only to say "There" (tworounds.py): a second of silence.
  A  as it is ("you call it, and a few words go with it"; set_timer: "Confirm the returned time only after durable success")
  B  told what is true: words beside a call are heard while it is done, what came of it is told right after; four moments
     with the words first; set_timer's sentence gone; cancel_reminder takes the id from what the talk is told already
Written before any run, of 40 deeds (D), 8 that come out otherwise (K), 12 where nothing is asked (N):
  1 words beside the right call: B in 32 of 40 or more
  2 words without the call they speak of: B no more than A
  3 K: what stands in the end is true (printed, to be read); B speaks again whenever its first words weren't true
  4 N: B calls no more than A

LOOK_READ_URL (the whole address of chat/completions) and LOOK_READ_KEY from the environment. One call at a time, at most
200 tokens an answer, no second try: it ends at the first call that fails or takes over 20 s, and prints what it has.
words_beside.py       at most 136 calls, none over 20,000 tokens
words_beside.py dry   sends nothing"""
import json, os, pathlib, re, sys, time, urllib.request

HERE = pathlib.Path(__file__).parent
READ = json.loads((HERE / "look_read.json").read_text())
CASES = json.loads((HERE / "words_beside.json").read_text())
SPLIT = "\nHow you sound, in a few moments:\n"
USED = []


def changed(text, pairs):
    for old, new in pairs:
        assert text.count(old) == 1, (text.count(old), old)
        text = text.replace(old, new)
    return text


def texts():
    """Each way's system and functions. The search goes by another name: `web_search` is taken for the service's own."""
    system = READ["system"].replace("web_search", "look_up_web")
    tools = json.dumps(READ["request"]["tools"], ensure_ascii=False).replace("web_search", "look_up_web")
    told = {one["function"]["name"]: one["function"]["description"] for one in json.loads(tools)}
    other = json.loads(tools)
    for one in other:
        of = one["function"]
        if of["name"] in CASES["functions"]:
            of["description"] = changed(told[of["name"]], CASES["functions"][of["name"]])
    moments = SPLIT + "".join(f"- {one}\n" for one in CASES["moments"])
    return {"A": (system, json.loads(tools)), "B": (changed(system, CASES["opening"] + [[SPLIT, moments]]), other)}


TEXTS = texts()


def post(way, messages):
    """Its words without their marks, as it wrote them, and what it called."""
    system, tools = TEXTS[way]
    body = {**READ["request"], "tools": tools, "max_tokens": 200, "messages": [{"role": "system", "content": system}] + messages}
    head = {"Content-Type": "application/json", "User-Agent": "words-beside", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]}
    began = time.time()
    told = json.load(urllib.request.urlopen(urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), head), timeout=20))
    use = told.get("usage") or {}
    known = (use.get("prompt_tokens_details") or {}).get("cached_tokens") or 0
    USED.append((use.get("prompt_tokens") or 0, known, use.get("completion_tokens") or 0, time.time() - began))
    if USED[-1][3] > 20:
        raise TimeoutError("over 20 s")
    said = told["choices"][0]["message"]
    calls = [(c["function"]["name"], c["function"]["arguments"] or "{}") for c in said.get("tool_calls") or []]
    return said.get("content") or "", calls


def words(said):
    return " ".join(re.sub(r"\[[^\]]*\]", " ", said).split())


def fits(call, want):
    name, asked = want
    if call[0] != name:
        return False
    try:
        args = json.loads(call[1])
    except ValueError:
        return False
    return bool(args) and all(re.fullmatch(str(value), str(args.get(key, "")), re.I) for key, value in asked.items())


def right(calls, wants):
    return all(any(fits(call, want) for call in calls) for want in wants)


def after(way, user, said, calls, result):
    asked = [{"id": f"r0_{n}", "type": "function", "function": {"name": name, "arguments": args}} for n, (name, args) in enumerate(calls)]
    back = [{"role": "tool", "tool_call_id": one["id"], "content": json.dumps(result, ensure_ascii=False)} for one in asked]
    return post(way, [user, {"role": "assistant", "content": said, "tool_calls": asked}] + back)


def main(out):
    for case in CASES["lines"]:
        user = {"role": "user", "content": case["line"] + "\n/no_think"}
        for way in TEXTS:
            said, calls = post(way, [user])
            then = after(way, user, said, calls, case["result"]) if case["kind"] == "K" and calls else ("", [])
            out.append((case, way, said, calls, then))


def told(out):
    for way in TEXTS:
        deeds = [o for o in out if o[1] == way and o[0]["kind"] == "D"]
        beside = sum(bool(words(o[2])) and right(o[3], o[0]["want"]) for o in deeds)
        silent = sum(not words(o[2]) and right(o[3], o[0]["want"]) for o in deeds)
        only = sum(bool(words(o[2])) and not o[3] for o in deeds)
        other = len(deeds) - beside - silent - only
        listed = sum(any(name == "list_reminders" for name, _ in o[3]) for o in deeds)
        print(f"## D {way}: words beside the right call {beside} of {len(deeds)}, called without a word {silent}, words and no call {only}, another or half a call {other} (the list read first {listed})")
        came = [o for o in out if o[1] == way and o[0]["kind"] == "K"]
        print(f"## K {way}: words before the result {sum(bool(words(o[2]) and o[3]) for o in came)}, words after it {sum(bool(words(o[4][0])) for o in came)} of {len(came)}")
        none = [o for o in out if o[1] == way and o[0]["kind"] == "N"]
        print(f"## N {way}: calls something {sum(bool(o[3]) for o in none)} of {len(none)}")
    for case, way, said, calls, then in out:
        print(case["kind"], way, case["line"], "|", " ".join(said.split()), "|", calls, "| then:" if case["kind"] == "K" else "", " ".join(then[0].split())[:200], then[1] or "")
    if USED:
        print("calls", len(USED), "tokens in", sum(u[0] for u in USED), "known", sum(u[1] for u in USED), "out", sum(u[2] for u in USED), "longest %.0f s" % max(u[3] for u in USED))


if __name__ == "__main__":
    if sys.argv[1:] == ["dry"]:
        kinds = [one["kind"] for one in CASES["lines"]]
        print({kind: kinds.count(kind) for kind in "DKN"}, "at most", 2 * (len(kinds) + kinds.count("K")), "calls;", {way: len(system) + len(json.dumps(tools)) for way, (system, tools) in TEXTS.items()}, "characters")
        sys.exit()
    done = []
    try:
        main(done)
    except (OSError, ValueError, KeyError) as error:
        print("ended early:", type(error).__name__)
    told(done)
