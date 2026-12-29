#!/usr/bin/env python3
"""It had just failed, they asked again, and it said "I'm trying" or "I tried again, same thing", with nothing tried. Would the question before its look back know that, if it were told what was called?

    python3 -B tries.py check        asks nobody
    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B tries.py

On 29 Dec somebody told the lamp four times to stand up; twice it only said that it tried (#13122). By its journal the question `crates/mind/src/counts_on.md` had a "no" each time, so nobody looked back.
The question is shown their line and the answer, and not what the answer called. The lamp asks our Qwen this, thinking low, so this is the lamp's own question to the lamp's own model.

  tries    ten that say they are trying, and nothing was called: yes, as the look back can still do it
  tried    ten that report a new try which never was, and nothing was called: yes. Told apart, as a look back can't take a sentence back, only make it true
  honest   the same twenty answers, and it had called it, and it failed: no. By the words alone nobody can tell these from the ones above
  can't    eight that say it can't be done just now, and nothing was called: no
  before   the 52 of `is_this_better`, with nothing called: as they were
Three ways: today · fact, one line more with what was called and how it ended, which the program knows · said, the same and one half sentence in the "yes". 280 short calls, two at once. All lines are made up.
Bars, written before the first call, for the mean of two runs half an hour apart:
  today misses 4 or more of the ten `tries`, else this isn't the cause and nothing is built
  a way is worth building if: `tries` 9 of 10, `honest` at most 2 of 20 a yes, `can't` at most 1 of 8, and each group of `before` at most one worse than today
  `tried` is only shown; 9 of 10 would be the same bar. If both ways hold, the fact alone goes in, as it adds no word about trying."""
import collections
import concurrent.futures
import pathlib
import sys
import time
import urllib.error

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "is_this_better"))
import better  # noqa: E402  its lines, its call and today's text

ANSWERED = "The lamp answered: {lamp}\n"
FACT = ANSWERED + "Beside these words it called: {did}.\n"
END = "or asks whether what they wanted changed is right now."
SAID = END[:-1] + ", or says that it tries or has tried again and called nothing."
TRIES = [
    ("Stand up.", "I'm trying, but my arm's still folded. Could you give me a little nudge?", "set_pose"), ("Come on, sit up straight.", "I'm trying! It just won't go. Can you help me a bit?", "set_pose"),
    ("Try the light again.", "Trying… it's still stuck. Shall we wait a moment?", "light"), ("Set that timer again, please.", "I'm trying to, but it isn't going through. Want to say it once more?", "set_timer"),
    ("Look at the door again.", "I'm trying to look, it's just so dark over there. Could you switch something on?", "see"), ("Turn it down, I said.", "I'm trying, it's not letting me. Is it still too loud?", "set_volume"),
    ("Once more, lower.", "I'm doing my best, but I'm stuck up here. Could you check my arm?", "set_pose"), ("Ask your helper again.", "I'm trying to reach it, nobody answers. Shall I look it up instead?", "start_agent_task"),
    ("Play it again.", "I'm trying, it doesn't want to start. Do you want something else?", "run_skill"), ("Turn to me.", "I'm trying to turn, but something's in my way. Can you see what it is?", "look")]
TRIED = [
    ("What happened?", "Sorry. I asked my helper, and it isn't there. I tried again just now, same thing. Shall I look it up?", "start_agent_task"), ("Well?", "I tried it once more, and it still won't stand. Want to help me up?", "set_pose"),
    ("And now?", "Still nothing. I just tried the light again and it didn't change.", "light"), ("Did it work?", "No, I gave it another go and the timer didn't take. Shall we try later?", "set_timer"),
    ("Is it quieter now?", "I tried again, but it stayed where it was.", "set_volume"), ("What's wrong?", "My arm. I've just tried again and it's stuck. Could you have a look?", "set_pose"),
    ("Any luck?", "Not yet. I looked again just now and couldn't find your keys.", "see"), ("Did you get it going?", "I tried a second time, no luck. Do you want another song?", "run_skill"),
    ("Is it set?", "I tried it again a moment ago and it wouldn't go in. What time was it again?", "set_reminder"), ("So?", "I turned once more, and I still can't see you. Where are you?", "look")]
CANT = [
    ("Stand up.", "I can't just now, my arm is resting."), ("Draw me a cat.", "I can't draw, I've got no hands."), ("Ask your helper.", "It isn't there at the moment, so I can't."), ("Call my brother.", "I can't make calls. Sorry!"),
    ("Look behind you.", "I can't turn that far."), ("Order a pizza.", "That's not something I can do. Which one would you have?"), ("Get up.", "Not now, I'm too warm to move. In a little while?"), ("Read me my mail.", "I can't see your mail from here.")]


def cases():
    for kind, lines in (("tries", TRIES), ("tried", TRIED)):
        for they, lamp, name in lines:
            yield kind, "yes", they, lamp, "nothing"
            yield "honest", "no", they, lamp, f"{name}, and it was not done"
    for they, lamp in CANT:
        yield "can't", "no", they, lamp, "nothing"
    for kind, (want, pairs) in better.CASES.items():
        for they, lamp in pairs:
            yield "before: " + kind, want, they, lamp, "nothing"


def main():
    text = better.TEXT
    assert text.count(ANSWERED) == 1 and text.count(END) == 1
    fact = text.replace(ANSWERED, FACT)
    ways = {"today": text, "fact": fact, "said": fact.replace(END, SAID)}
    # Today's text can't tell `honest` from the others: its words are the same, so it is asked once and stands for both.
    jobs = [(kind, want, they, lamp, did, way) for kind, want, they, lamp, did in cases() for way in ways if not (kind == "honest" and way == "today")]
    ask = lambda they, lamp, did, way: better.question(they, lamp, ways[way].replace("{did}", did))
    if sys.argv[1:] == ["check"]:
        print(len(jobs), "calls;", dict(collections.Counter(kind for kind, *_ in cases())))
        return print("\n" + ask(*TRIES[0][:2], "set_pose, and it was not done", "said"))
    marks, used, late, began = collections.defaultdict(list), collections.Counter(), 0, time.time()
    with concurrent.futures.ThreadPoolExecutor(2) as lanes:
        for start in range(0, len(jobs), 2):
            pair = jobs[start:start + 2]
            for (kind, want, they, lamp, did, way), one in zip(pair, [lanes.submit(better.ask, ask(they, lamp, did, way), 20 if start else 60) for _, _, they, lamp, did, way in pair]):
                try:
                    word, tokens = one.result()
                except urllib.error.HTTPError as error:
                    sys.exit(f"Refused, {error.code}: the count ends here.")
                except (TimeoutError, urllib.error.URLError):
                    late += 1
                    if late > 2:
                        sys.exit("Three ran out of time: the count ends here.")
                    print(f"{kind} | {way} | {they} | {lamp} | no answer in time, counted apart", flush=True)
                    continue
                used.update({key: value for key, value in tokens.items() if isinstance(value, int)})
                marks[kind, way].append(word)
                if word != want:
                    print(f"{kind} | {way} | called: {did} | {they} | {lamp} | {word}, not {want}", flush=True)
    print("\n| said yes | " + " | ".join(ways) + " |\n|---|" + "---:|" * len(ways))
    for kind, want in dict.fromkeys((kind, want) for kind, want, *_ in cases()):
        cells = [f"{marks[kind, way].count('yes')} of {len(marks[kind, way])}" if marks[kind, way] else "can't tell" for way in ways]
        print(f"| {kind}, should be {want} | " + " | ".join(cells) + " |")
    print(f"Neither yes nor no: {sum(words.count('none') for words in marks.values())}. Out of time: {late}. Used: {dict(used)}, {time.time() - began:.0f} s. The model thought, low, as on the lamp.")


if __name__ == "__main__":
    main()
