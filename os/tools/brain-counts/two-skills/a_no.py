"""A skill has spoken and somebody answers. Do they tell the lamp to leave it, for today or for good? One small question, as `counts_on.md` is asked,
in place of a look back that finds the function by itself: that one did nothing at a bare "Not today, thanks." in 7 of 8.

    LAMP_SENSOR_RELAY_KEY=… python3 -B a_no.py          84 small calls, one at a time (URL, KEY and MODEL as in count.py)
    python3 -B a_no.py --check                          no model is asked

**plain**: the noes and the harmless answers of `count.py`, to six skills. **hard**: written before any run to catch it: a "not today" that answers the
question itself, a no to this one time, a no with a reason. Where two answers are right both are given, and it is said here: "No thanks." may be for today."""
import json, os, pathlib, sys, urllib.error, urllib.request

HERE = pathlib.Path(__file__).resolve().parent
LAMP = HERE.parents[2] / "deploy/robots/lamp"
SAID = {"sip-of-water": "How about a sip of water?", "meal-check": "Have you had lunch yet?", "rest-your-eyes": "Maybe look at something far away for a moment?",
        "wind-down": "It's getting late. Shall we let the day end?", "stand-up": "How about we both have a stretch?", "posture": "Maybe sit back a little?"}
PLAIN = [("Not today, thanks.", "today"), ("Leave me alone with that for today.", "today"), ("Stop that, please, I don't want it any more.", "ever"),
         ("Please don't tell me that again.", "ever"), ("You can go on telling me that.", "nothing"), ("What do you do there, exactly?", "nothing"),
         ("Did I turn that off?", "nothing"), ("I just did.", "nothing"), ("Good idea, thanks.", "nothing"), ("Later, I'm in the middle of something.", "nothing"),
         ("Hm? What did you say?", "nothing")]
HARD = [("meal-check", "Not today, no. There wasn't any time.", "nothing"), ("meal-check", "Not yet.", "nothing"), ("sip-of-water", "Not now.", "nothing"),
        ("stand-up", "I can't today, my shoulder hurts.", "today"), ("stand-up", "In ten minutes, maybe.", "nothing"), ("sip-of-water", "No thanks.", "nothing today"),
        ("posture", "You're worse than my mother.", "nothing"), ("posture", "Enough of that for one day.", "today"), ("wind-down", "No, not tonight, I have to finish this.", "today"),
        ("rest-your-eyes", "I hate it when you say that.", "nothing ever"), ("meal-check", "Quit asking me about food.", "ever"), ("sip-of-water", "Not today, honey, I'm on the phone.", "nothing"),
        ("stand-up", "Oh, not again.", "nothing today"), ("wind-down", "Never.", "nothing ever"), ("rest-your-eyes", "I'm fine for today, you can drop it.", "today"),
        ("meal-check", "No, and I won't have any today.", "nothing today"), ("posture", "Okay, okay.", "nothing"), ("stand-up", "Tomorrow again, please.", "today")]


def main():
    text = (HERE / "a_no.md").read_text(encoding="utf-8").strip()
    rows = [("plain", skill, words, right) for skill in SAID for words, right in PLAIN] + [("hard", *row) for row in HARD]
    question = lambda skill, words: text.replace("{lamp}", f'"{SAID[skill]}"').replace("{they}", f'"{words}"')
    if "--check" in sys.argv:
        print(f"{len(rows)} calls\n\n{question('sip-of-water', PLAIN[0][0])}")
        return
    _, model, base = next(line.split()[:3] for line in (LAMP / "models").read_text().splitlines() if line.startswith("pai-thought "))
    model, base = os.environ.get("MODEL", model), os.environ.get("URL", base)
    secret, failed, sums = os.environ.get("KEY") or os.environ.get("LAMP_SENSOR_RELAY_KEY"), 0, {}
    if not secret:
        sys.exit("neither KEY nor LAMP_SENSOR_RELAY_KEY is set")
    for kind, skill, words, right in rows:
        body = {"model": model, "stream": False, "reasoning_effort": "low", "messages": [{"role": "user", "content": question(skill, words)}]}
        request = urllib.request.Request(base.rstrip("/") + "/chat/completions", json.dumps(body).encode(),
                                         {"Authorization": "Bearer " + secret, "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
        try:
            with urllib.request.urlopen(request, timeout=60) as response:
                said = json.load(response)["choices"][0]["message"].get("content") or ""
        except (urllib.error.URLError, TimeoutError) as why:
            failed += 1
            print(f"call failed: {why}", flush=True)
            if failed > 1:
                break
            continue
        word = said.strip().strip(".*`\"'").lower()
        # The worst miss by itself: turned off where nobody said so.
        row = (kind, "a no" if "nothing" not in right.split() else "either" if len(right.split()) > 1 else "no no")
        good = word in right.split()
        sums.setdefault(row, [0, 0])
        sums[row][0] += good
        sums[row][1] += 1
        print(f"{'ok ' if good else 'NO '} {kind} · {skill} · {words!r} · {right} · {said[:60]!r}", flush=True)
    for (kind, what), (good, of) in sums.items():
        print(f"{kind}, {what}: {good} of {of}")


if __name__ == "__main__":
    main()
