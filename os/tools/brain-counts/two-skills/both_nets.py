"""A skill has spoken, somebody answers, the lamp says "Okay." and calls nothing. First the look back as today; where that does nothing, the small question
of `a_no.md` whether they told it to leave this. Fresh lines, none of them in another count. What each net does by itself stands in the print.

    LAMP_SENSOR_RELAY_KEY=… python3 -B both_nets.py          40 lines, at most 80 calls, one at a time (URL, KEY and MODEL as in count.py)
    python3 -B both_nets.py --check                          no model is asked"""
import json, pathlib, re, sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import a_no, count, still_on

NOES = {"Not today.": "today", "No, not today, thank you.": "today", "Nah, maybe tomorrow.": "today", "Skip it for today.": "today", "You can stop doing that.": "off"}
OTHERS = ["Just done it.", "One second.", "Ha, nice try.", "Yes, you're right.", "Why do you ask?"]
OFF = {"today": "off_until_tomorrow", "ever": "off", "nothing": None}


def main():
    first = {one["skill"]: one for one in still_on.unpacked() if one["ask"] == "yours" and one["wants"] == "nothing"}
    rows = [(one, words, want) for one in first.values() for words, want in [*((w, OFF["today"] if v == "today" else "off") for w, v in NOES.items()), *((w, None) for w in OTHERS)]]
    text = (pathlib.Path(a_no.HERE) / "a_no.md").read_text(encoding="utf-8").strip()
    if "--check" in sys.argv:
        for one, words, want in rows:
            print(one["skill"], words, want, sep=" · ")
        print(f"\n{len(rows)} lines")
        return
    ask, sums = still_on.asker(), {}
    for one, words, want in rows:
        skill = one["skill"]
        talk = [*one["messages"][:-1], {**one["messages"][-1], "content": words}, {"role": "assistant", "content": "Okay."}]
        looked = ask([*talk, {"role": "user", "content": "".join(count.LOOK)}], one["tools"])
        if looked is None:
            continue
        turned = [args for name, args in looked[1] if name == "turn_skills" and args.get("to")]
        by, did = "look", turned[0]["to"] if turned and turned[0].get("skills") == [skill] else "another skill" if turned else None
        alone = did
        if not turned:
            question = text.replace("{lamp}", f'"{a_no.SAID[skill]}"').replace("{they}", f'"{words}"')
            said = ask([{"role": "user", "content": question}], [])
            if said is None:
                continue
            word = re.match(r"\W*(\w*)", said[0])[1].lower()
            by, did = f"question: {word}", OFF.get(word)
        kind = "a no" if want else "no no"
        row = sums.setdefault(kind, [0, 0, 0])
        row[0], row[1], row[2] = row[0] + (alone == want), row[1] + (did == want), row[2] + 1
        print(f"{'ok ' if did == want else 'NO '} {skill} · {words!r} · {want} · {did} · by {by}", flush=True)
    for kind, (alone, both, of) in sums.items():
        print(f"{kind}: the look back alone {alone} of {of}, both nets {both} of {of}")


if __name__ == "__main__":
    main()
