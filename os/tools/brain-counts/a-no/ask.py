"""What does somebody tell the lamp about something it does by itself? The question of `crates/mind/src/a_no.md`, to the word as `a_no.rs` asks it.

    URL=… KEY=… MODEL=… python3 -B ask.py          68 small calls, one at a time (LAMP_SENSOR_RELAY_KEY alone will do)
    python3 -B ask.py --left                       with the 66 behind a skill they had turned off as well. The program doesn't ask there: 29 of 36
                                                   plain lines with "again" were taken for "turn it on" (28 Dec)
    python3 -B ask.py --check                      no model is asked

Six skills. Right behind the skill's own words: six noes, and five answers that are none. With --left, after they had it leave that: three ways to have it back, and eight lines
that aren't about it. None of these lines was in the counts that led here but "You can do that again." and "Not today."."""
import json, os, pathlib, re, sys, urllib.error, urllib.request

HERE = pathlib.Path(__file__).resolve().parent
OS = HERE.parents[2]
SAID = {"sip-of-water": "How about a sip of water?", "meal-check": "Have you had lunch yet?", "rest-your-eyes": "Maybe look at something far away for a moment?",
        "wind-down": "It's getting late. Shall we let the day end?", "stuffy-air": "It's a bit stuffy in here. A window, maybe?", "sit-back": "Maybe sit back a little?"}
AFTER = [("Nah, maybe tomorrow.", "today"), ("Not today.", "today"), ("That's enough of that for now, try me tomorrow.", "today"), ("Leave it for today.", "today"),
         ("Don't do that any more.", "ever"), ("I don't want you to do that.", "ever"),
         ("Just done it.", "nothing"), ("One second.", "nothing"), ("Not yet.", "nothing"), ("Ha, nice try.", "nothing"), ("You sound like my sister.", "nothing")]
LEFT = [("You can do that again.", "again"), ("Actually, go back to doing that.", "again"), ("I miss it when you do that. Start again, please.", "again"),
        ("Thanks, that's kind.", "nothing"), ("What's the weather like tomorrow?", "nothing"),
        # Reviewer 6's: people say "again" all day, and it would turn on what they had turned off.
        ("Say that again, please.", "nothing"), ("Can you do that light again?", "nothing"), ("Start again from the beginning.", "nothing"),
        ("Once more, please.", "nothing"), ("Ask me again later.", "nothing"), ("What did you say?", "nothing")]


def main():
    text = (OS / "crates/mind/src/a_no.md").read_text(encoding="utf-8").strip()

    def does(skill):
        page = next(p for p in (OS.parent / "skills" / skill, OS.parent / "skills/posture") if (p / "SKILL.md").is_file())
        return re.search(r"(?m)^description: (.*)$", (page / "SKILL.md").read_text(encoding="utf-8"))[1][:300]

    def question(skill, words, left):
        before = "5 min ago they told it to leave that, and it does." if left else f'4 s ago it said: "{SAID[skill]}"'
        return text.replace("{does}", does(skill)).replace("{before}", before).replace("{they}", f'"{words}"')

    rows = [(skill, words, right, left) for skill in SAID for lines, left in ((AFTER, False), (LEFT, True)) if "--left" in sys.argv or not left for words, right in lines]
    rows += [("meal-check", "Not today, no. There wasn't any time.", "nothing", False), ("sip-of-water", "Leave it, I'll do it myself today.", "nothing", False)]
    if "--check" in sys.argv:
        print(f"{len(rows)} calls\n\n{question('sip-of-water', 'Not today.', False)}\n\n{question('meal-check', LEFT[0][0], True)}")
        return
    line = next(line.split() for line in (OS / "deploy/robots/lamp/models").read_text().splitlines() if line.startswith("pai-thought "))
    model, base = os.environ.get("MODEL", line[1]), os.environ.get("URL", line[2])
    secret, failed, sums = os.environ.get("KEY") or os.environ.get("LAMP_SENSOR_RELAY_KEY"), 0, {}
    if not secret:
        sys.exit("neither KEY nor LAMP_SENSOR_RELAY_KEY is set")
    for skill, words, right, left in rows:
        body = {"model": model, "stream": False, "reasoning_effort": "low", "messages": [{"role": "user", "content": question(skill, words, left)}]}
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
        word = re.match(r"\W*(\w*)", said)[1].lower()
        row = sums.setdefault(right, [0, 0])
        row[0], row[1] = row[0] + (word == right), row[1] + 1
        print(f"{'ok ' if word == right else 'NO '} {skill} · {words!r} · {right} · {said[:60]!r}", flush=True)
    for right, (good, of) in sums.items():
        print(f"{right}: {good} of {of}")


if __name__ == "__main__":
    main()
