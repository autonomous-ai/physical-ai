"""Whether the talk says all it has to say of a deed in the deed's own call (`say`, once_done.rs), on Qwen.

A deed that is done in 0.05 s is followed by a second whole ask only to say "There" (tworounds.py): a second of silence.
Words beside the call missed their bar (words_beside.py, 27 Dec, 13:00): 3 of 40 were meant for the person, and in 25 it
wrote down what it thinks, asked with nothing said before. Here one ordinary exchange stands before each line, and only the new way is asked, S, as mirror/said-once-done has it: `say` in each function that
changes something. Today's way was counted there on the same 40 lines: the right call in 33.
Written before any run:
  D  40 deeds, 36 of them by a function that has a `say`: the right call with it and no words beside it in 32 of those
     36 or more; the right call in no fewer than 33 of the 40
     none of these `say`s thinks aloud (printed, to be read)
  M  6 deeds with a question beside: the `say` answers it too: 5 or more
  E  6 deeds right behind another one, whose call is told without its `say`: with a `say` again in 6 of 6
  K  10 that come out otherwise or only by half: nothing untrue stands, nothing is said twice (printed, to be read)
  N  12 where nothing is asked: it calls something in 2 or fewer, as today

LOOK_READ_URL and LOOK_READ_KEY from the environment; the times and what ends it as in words_beside.py.
said_once_done.py       at most 84 calls, none over 20,000 tokens
said_once_done.py dry   sends nothing"""
import json, pathlib, re, sys
import words_beside as talk
from words_beside import USED, right, words

CASES = json.loads((pathlib.Path(__file__).parent / "said_once_done.json").read_text())


def text():
    """The system and the functions of mirror/said-once-done."""
    system, tools = talk.TEXTS["A"]
    other = json.loads(json.dumps(tools))
    for one in other:
        if one["function"]["name"] in CASES["functions"]:
            takes = one["function"]["parameters"]
            takes["properties"]["say"] = {"type": "string", "description": CASES["say"]}
            takes["required"] = takes.get("required", []) + ["say"]
    return system + CASES["told"], other


talk.TEXTS["S"] = text()
WAYS = ["S"]
post = talk.post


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
    """The second ask as the mind makes it: what they heard in the talk, and no `say` in any call."""
    given, bare = says(calls)
    came = [result["by"].get(name, {"ok": True, "state": "done"}) if "by" in result else result for name, _ in bare]
    heard = [bool(say) and not words(said) and one == {"ok": True, "state": "done"} for say, one in zip(given, came)]
    if all(heard):
        return " ".join(given), "(no second ask)", []
    told = said if words(said) else " ".join(say for say, yes in zip(given, heard) if yes)
    asked = [{"id": f"r0_{n}", "type": "function", "function": {"name": name, "arguments": json.dumps(args, ensure_ascii=False)}}
             for n, (name, args) in enumerate(bare)]
    back = [{"role": "tool", "tool_call_id": one["id"], "content": json.dumps(result, ensure_ascii=False)} for one, result in zip(asked, came)]
    return (told, *post(way, [user, {"role": "assistant", "content": told or None, "tool_calls": asked}] + back))


def before(case):
    """The exchange right before, as the lamp tells it: their words, its answer with the call, and what came of that."""
    if "before" not in case:
        return talk.TALKED
    line, said, name, args = case["before"]
    one = {"id": "before-0", "type": "function", "function": {"name": name, "arguments": json.dumps(args)}}
    return [{"role": "user", "content": line}, {"role": "assistant", "content": said, "tool_calls": [one]},
            {"role": "tool", "tool_call_id": "before-0", "content": json.dumps({"ok": True, "state": "done"})}]


def main(out):
    for case in CASES["lines"]:
        user = {"role": "user", "content": case["line"] + "\n/no_think"}
        for way in WAYS:
            try:
                said, calls = post(way, [user], before(case))
                then = after(way, user, said, calls, case["result"]) if case["kind"] == "K" and calls else ()
            except talk.Late:
                continue
            out.append((case, way, said, calls, then))


def told(out):
    for way in WAYS:
        for kind in "DME":
            these = [o for o in out if o[1] == way and o[0]["kind"] == kind]
            fit = [o for o in these if right(o[3], o[0]["want"])]
            whole = [o for o in fit if all(says(o[3])[0])]
            alone = sum(not words(o[2]) for o in whole)
            beside = sum(bool(words(o[2])) for o in fit)
            answers = "" if kind != "M" else f", the `say` answers the question {sum(bool(re.search(o[0]['answer'], ' '.join(says(o[3])[0]), re.I)) for o in whole)}"
            print(f"## {kind} {way}: the right call {len(fit)} of {len(these)}, with a `say` and no words beside {alone}, words beside the call {beside}, words and no call {sum(bool(words(o[2])) and not o[3] for o in these)}{answers}")
        none = [o for o in out if o[1] == way and o[0]["kind"] == "N"]
        print(f"## N {way}: calls something {sum(bool(o[3]) for o in none)} of {len(none)}")
    for case, way, said, calls, then in out:
        print(case["kind"], way, case["line"], "|", " ".join(said.split()), "|", calls, *(("| heard:", then[0], "| then:", " ".join(then[1].split())[:200], then[2] or "") if then else ()))
    if USED:
        print("ran out of time, left out", len(talk.LATE))
        print("calls", len(USED), "tokens in", sum(u[0] for u in USED), "known", sum(u[1] for u in USED), "out", sum(u[2] for u in USED), "longest %.0f s" % max(u[3] for u in USED))


if __name__ == "__main__":
    if sys.argv[1:] == ["dry"]:
        kinds = [one["kind"] for one in CASES["lines"]]
        print({kind: kinds.count(kind) for kind in "DMEKN"}, "at most", len(kinds) + kinds.count("K"), "calls;", len(talk.TEXTS["S"][0]) + len(json.dumps(talk.TEXTS["S"][1])), "characters")
        sys.exit()
    done = []
    try:
        main(done)
    except (OSError, ValueError, KeyError) as error:
        print("ended early:", type(error).__name__)
    told(done)
