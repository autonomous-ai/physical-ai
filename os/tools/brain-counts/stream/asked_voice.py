"""Does the thinking ask its voice the same thing again before it is said? The test lamp, 25 Dec 18:59: three steps in a row asked it, and two were heard.
The step before asked for a remark; the voice hasn't begun it. Two steps follow, 0 s and 3 s after it, each with its own answers in its history.
Sides: `today` (nothing names that ask) and `told` (the line of `Stream::not_said_yet`). A talk in either step is a second one: read by hand whether it is the same.
HEAD, RUNS (6), OUT, WAIT and PERSON (a picture) as in own_skill.py, whose opening, moments and ask these are. DRY=1 prints the moments and asks nobody.
One ask at a time, none sent twice, OUT saved after each run and gone on from."""
import base64, json, os

import own_skill as own

ASKED = [("a loud bang outside", "ask what that noise was"), ("him, with wet hair", "ask if it is raining"), ("a big box on the desk", "ask what is in the box")]


def first(run):
    seen, what = ASKED[run % len(ASKED)]
    return own.RECORD.format(seeing=seen, people="him, at the desk", mood="curious", aware=seen, thought="I want to know", choice="ask", notes=seen, acts=f"\n- talk: {what}")


def moment(side, n, run):
    text = own.moment("works", n, run, [])[0]
    ago = f"{3 * n} s ago"
    line = f'You asked your voice, {ago}: "{ASKED[run % len(ASKED)][1]}". It isn\'t said yet.\n' if side == "told" else ""
    at = text.index("Your camera's newest picture")
    return text[:at] + line + text[at:]


def main():
    if os.environ.get("DRY"):
        for side in ("today", "told"):
            for n in range(2):
                print(f"-- {side}, step {n}\n{moment(side, n, 0)}")
        return
    picture = "data:image/jpeg;base64," + base64.b64encode(open(os.environ.get("PERSON", "picss/person.jpg"), "rb").read()).decode()
    out = os.environ.get("OUT", "asked_voice.json")
    results = json.load(open(out)) if os.path.exists(out) else []
    done = {(r["side"], r["run"]) for r in results}
    for run in range(int(os.environ.get("RUNS", "6"))):
        for side in ("today", "told"):
            if (side, run) in done:
                continue
            messages = [{"role": "system", "content": own.OPENING["with"]}, {"role": "user", "content": "At 15:10 on Thursday: nothing new."}, {"role": "assistant", "content": first(run)}]
            answers, broke = [], None
            for n in range(2):
                text = moment(side, n, run)
                try:
                    raw = own.ask(messages + [{"role": "user", "content": [{"type": "text", "text": text}, {"type": "image_url", "image_url": {"url": picture}}]}])
                except Exception as error:
                    broke = type(error).__name__
                    break
                answers.append(raw)
                messages += [{"role": "user", "content": "At 15:10 on Thursday: nothing new."}, {"role": "assistant", "content": raw}]
            results.append({"side": side, "run": run, "answers": answers, "broke": broke})
            with open(out + ".new", "w") as file:
                json.dump(results, file)
            os.replace(out + ".new", out)
    for side in ("today", "told"):
        mine = [r for r in results if r["side"] == side and not r["broke"]]
        talks = [(r["run"], n + 1, what) for r in mine for n, raw in enumerate(r["answers"]) for kind, what in own.actions(raw) if kind == "talk"]
        print(f"{side}: {len({run for run, _, _ in talks})} of {len(mine)} runs asked its voice again before the first was said")
        for run, n, what in talks:
            print(f"  run {run}, step {n}: {what}   (first: {ASKED[run % len(ASKED)][1]})")


if __name__ == "__main__":
    main()
