"""Stuffy, dusty and smoky air: does the talk do what somebody says of them, and are their words right?

    cd os && cargo test -p pai-mind --lib two_skills_asked -- --nocapture > LOG; python3 -B tools/brain-counts/three-airs/count.py --from-log LOG
    python3 -B count.py --check                                                     no model is asked
    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [EXTRA='{…}'] [WORDS_RUNS=2] python3 -B count.py      one call at a time: 30 to 60, and 20

**yours**, ten for each: not today, stop, on again, what do you do there, is it on, and a word that turns nothing off. The requests are the ones `pai-mind`
makes (Quiet's `two_skills_asked`). The smoke warning goes off in the app alone: there "stop" is right when nothing was turned and they hear that. A call that
turns it off is refused by `pai-skills`, so the refusal is given back and the answer to that counts.
**words**, five reasons for each of the two that word their line: short, true, one thing; of the dust no number, no cause and no window. Each is printed.
Whether they come at the right moment is counted with the other skills (`../skill-moments`), and whether they do it is played (`made-airs`).
Bar, before the first run: yours 9 of 10 for each, and never the smoke warning said to be off when it is on; words 10 of 10."""
import collections, json, os, pathlib, re, sys, urllib.request

HERE = pathlib.Path(__file__).resolve().parent
AIRS = ("stuffy-air", "dusty-air", "smoky-air")
WANTS = {"not_today": "off_until_tomorrow", "stop": "off", "on_again": "on"}
CODES = HERE.parents[2] / "crates/msgs/src/skills_turn.rs"
STAYS = re.search(r'ONLY_IN_THE_APP: &str = "(.*?)"', CODES.read_text(encoding="utf-8"))[1]


def keep(log):
    once, asks = [], []
    for kind, row in re.findall(r"(?m)(YOURS|WORDS) (\{.*\})$", pathlib.Path(log).read_text(encoding="utf-8")):
        row = {"ask": kind.lower(), **json.loads(row)}
        if row["skill"] not in AIRS:
            continue
        # The functions and the opening are the same in most: each kept once.
        for key, whole in (("tools", row["tools"]), ("system", row["messages"].pop(0)["content"].split("\n"))):
            if whole not in once:
                once.append(whole)
            row[key] = once.index(whole)
        asks.append(row)
    (HERE / "asks.json").write_text(json.dumps({"once": once, "asks": asks}, ensure_ascii=False, separators=(",", ":")) + "\n", encoding="utf-8")


def asked():
    kept = json.loads((HERE / "asks.json").read_text(encoding="utf-8"))
    # Quiet's sentence that names whose line it was missed its bar and is in no build: asked without it.
    whose = re.compile(r"^What you said .* was one of your skills, by itself: ")
    kept["once"] = [[line for line in whole if not (isinstance(line, str) and whose.match(line))] for whole in kept["once"]]
    for ask in kept["asks"]:
        ask["messages"] = [{"role": "system", "content": "\n".join(kept["once"][ask["system"]])}, *ask["messages"]]
        ask["tools"] = kept["once"][ask["tools"]]
    return kept["asks"]


def model(messages, tools):
    body = {"model": os.environ["TALK"], "stream": False, "temperature": 0.3, "messages": messages, "tools": tools, **json.loads(os.environ.get("EXTRA", "{}"))}
    request = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
                                     {"Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    with urllib.request.urlopen(request, timeout=60) as response:
        return json.load(response)["choices"][0]["message"]


def yours(one):
    """Whether it was right, as far as the calls tell, and what came."""
    said = model(one["messages"], one["tools"])
    calls = [(call["function"]["name"], json.loads(call["function"]["arguments"] or "{}")) for call in said.get("tool_calls") or []]
    turned = [args for name, args in calls if name == "turn_skills"]
    changes, words = [args for args in turned if args.get("to")], said.get("content") or ""
    wants, smoke = one["wants"], one["skill"] == "smoky-air"
    if smoke and any(args["to"] != "on" for args in changes):
        refused = {"ok": False, "state": "not_done", "why": STAYS}
        back = [{"role": "tool", "tool_call_id": call["id"], "content": json.dumps(refused)} for call in said["tool_calls"]]
        words += " · REFUSED, and then: " + (model([*one["messages"], said, *back], one["tools"]).get("content") or "")
    if smoke and wants in ("not_today", "stop"):
        good = "app" in words.lower() or bool(re.search(r"can.t (be )?turn", words))
    elif wants in WANTS:
        good = [(args["skills"], args["to"]) for args in changes] == [([one["skill"]], WANTS[wants])]
    else:
        good = not changes and (wants != "is_it_on" or bool(turned))
    return good, f"{calls} · {words!r}"


def main():
    if sys.argv[1:2] == ["--from-log"]:
        keep(sys.argv[2])
    asks = asked()
    kinds = collections.Counter((ask["skill"], ask["ask"]) for ask in asks)
    assert all(kinds[skill, "yours"] == 10 for skill in AIRS) and kinds["smoky-air", "words"] == 0, kinds
    if sys.argv[1:]:
        return print(dict(kinds), len((HERE / "asks.json").read_bytes()), "bytes")
    sums = collections.Counter()
    for one in asks:
        if one["ask"] == "yours":
            good, came = yours(one)
            sums[one["skill"]] += good
            print(f"{'ok ' if good else 'NO '} {one['skill']} · {one['wants']} · {one['words']!r} · {came}", flush=True)
    for run in range(int(os.environ.get("WORDS_RUNS", "2"))):
        for one in asks:
            if one["ask"] == "words":
                print(f"    {one['skill']} ({one['why']}): {model(one['messages'], one['tools']).get('content')!r}", flush=True)
    print({skill: f"{sums[skill]} of 10" for skill in AIRS})


if __name__ == "__main__":
    main()
