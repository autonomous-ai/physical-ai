"""Whether the talk says all it has to say of a deed in the deed's own call (`say`, once_done.rs), on Qwen.

A deed that is done in 0.05 s is followed by a second whole ask only to say "There" (tworounds.py): a second of silence.
  A  as it is      S  as mirror/said-once-done has it: `say` in each function that changes something, and what it is
Both in turn, the whole prompt each time. Written before any run:
  D  40 deeds: the right call with its `say` and no words beside it: 36 or more; the right call no less often than A
  M  6 deeds with a question beside: the `say` answers it too: 5 or more
  K  10 that come out otherwise or only by half: nothing untrue stands, nothing is said twice (printed, to be read)
  N  12 where nothing is asked: S calls no more than A

LOOK_READ_URL (the whole address of chat/completions) and LOOK_READ_KEY from the environment. One call at a time, at most
200 tokens an answer, no second try: it ends at the first call that fails or takes over 20 s, and prints what it has.
said_once_done.py       at most 156 calls, none over 20,000 tokens
said_once_done.py dry   sends nothing"""
import json, os, pathlib, re, sys, time, urllib.request

HERE = pathlib.Path(__file__).parent
READ = json.loads((HERE / "look_read.json").read_text())
CASES = json.loads((HERE / "said_once_done.json").read_text())
USED = []


def texts():
    """Each way's system and functions. The search goes by another name: `web_search` is taken for the service's own."""
    system = READ["system"].replace("web_search", "look_up_web")
    tools = json.dumps(READ["request"]["tools"], ensure_ascii=False).replace("web_search", "look_up_web")
    other = json.loads(tools)
    for one in other:
        if one["function"]["name"] in CASES["functions"]:
            takes = one["function"]["parameters"]
            takes["properties"]["say"] = {"type": "string", "description": CASES["say"]}
            takes["required"] = takes.get("required", []) + ["say"]
    return {"A": (system, json.loads(tools)), "S": (system + CASES["told"], other)}


TEXTS = texts()


def post(way, messages):
    """Its words without their marks, as it wrote them, and what it called."""
    system, tools = TEXTS[way]
    body = {**READ["request"], "tools": tools, "max_tokens": 200, "messages": [{"role": "system", "content": system}] + messages}
    head = {"Content-Type": "application/json", "User-Agent": "said-once-done", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]}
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


def says(calls):
    """The `say` of each call, and the calls without them."""
    given, bare = [], []
    for name, args in calls:
        try:
            args = json.loads(args)
        except ValueError:
            args = {}
        given.append(words(str(args.pop("say", "") or "")))
        bare.append((name, args))
    return given, bare


def after(way, user, said, calls, result):
    """The second ask as the mind makes it: what they heard in the talk, a `say` nobody heard taken out."""
    given, bare = says(calls)
    came = [result["by"].get(name, {"ok": True, "state": "done"}) if "by" in result else result for name, _ in bare]
    heard = [bool(say) and not words(said) and one == {"ok": True, "state": "done"} for say, one in zip(given, came)]
    if all(heard):
        return " ".join(given), "(no second ask)", []
    told = said if words(said) else " ".join(say for say, yes in zip(given, heard) if yes)
    asked = [{"id": f"r0_{n}", "type": "function", "function": {"name": name, "arguments": json.dumps({**args, "say": given[n]} if heard[n] else args, ensure_ascii=False)}}
             for n, (name, args) in enumerate(bare)]
    back = [{"role": "tool", "tool_call_id": one["id"], "content": json.dumps(result, ensure_ascii=False)} for one, result in zip(asked, came)]
    return (told, *post(way, [user, {"role": "assistant", "content": told or None, "tool_calls": asked}] + back))


def main(out):
    for case in CASES["lines"]:
        user = {"role": "user", "content": case["line"] + "\n/no_think"}
        for way in TEXTS:
            said, calls = post(way, [user])
            then = after(way, user, said, calls, case["result"]) if case["kind"] == "K" and calls else ()
            out.append((case, way, said, calls, then))


def told(out):
    for way in TEXTS:
        for kind in "DM":
            these = [o for o in out if o[1] == way and o[0]["kind"] == kind]
            fit = [o for o in these if right(o[3], o[0]["want"])]
            whole = [o for o in fit if all(says(o[3])[0])]
            alone = sum(not words(o[2]) for o in whole)
            beside = sum(bool(words(o[2])) for o in fit)
            answers = "" if kind == "D" else f", the `say` answers the question {sum(bool(re.search(o[0]['answer'], ' '.join(says(o[3])[0]), re.I)) for o in whole)}"
            print(f"## {kind} {way}: the right call {len(fit)} of {len(these)}, with a `say` and no words beside {alone}, words beside the call {beside}, words and no call {sum(bool(words(o[2])) and not o[3] for o in these)}{answers}")
        none = [o for o in out if o[1] == way and o[0]["kind"] == "N"]
        print(f"## N {way}: calls something {sum(bool(o[3]) for o in none)} of {len(none)}")
    for case, way, said, calls, then in out:
        print(case["kind"], way, case["line"], "|", " ".join(said.split()), "|", calls, *(("| heard:", then[0], "| then:", " ".join(then[1].split())[:200], then[2] or "") if then else ()))
    if USED:
        print("calls", len(USED), "tokens in", sum(u[0] for u in USED), "known", sum(u[1] for u in USED), "out", sum(u[2] for u in USED), "longest %.0f s" % max(u[3] for u in USED))


if __name__ == "__main__":
    if sys.argv[1:] == ["dry"]:
        kinds = [one["kind"] for one in CASES["lines"]]
        print({kind: kinds.count(kind) for kind in "DMKN"}, "at most", 2 * (len(kinds) + kinds.count("K")), "calls;", {way: len(system) + len(json.dumps(tools)) for way, (system, tools) in TEXTS.items()}, "characters")
        sys.exit()
    done = []
    try:
        main(done)
    except (OSError, ValueError, KeyError) as error:
        print("ended early:", type(error).__name__)
    told(done)
