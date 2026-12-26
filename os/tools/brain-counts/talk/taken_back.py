"""taken_back.py (core-loop-m2, 26 Dec, 18:09, before any run). One word, asked only where a line still waits for its answer as the next is said: does the later one take the earlier back? `back` is right for the take-backs alone; a scrap, a second wish, a half, a repeat, a correction (it changes the wish, the talk itself does that right) are `stands`. Fresh lines beside those of the two benches. Invented."""
import json, os, re, sys
D = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, D + "/account-count-45274091ae"); import count
import two_voices as t
B = [("Turn the light off.", "Never mind."), ("Set a timer for ten minutes.", "Forget it, I don't need it."), ("Turn your voice down.", "No, leave it."), ("Remind me at eight to call Ana.", "Oh, I've just done that."), ("Make your light blue.", "Actually, don't."), ("Remember that Tom comes on Friday.", "No, he doesn't, sorry."), ("Forget that I like coffee.", "Wait, keep that."), ("Look to the left.", "Never mind, stay there."), ("Cancel both of my reminders for nine tonight.", "Wait, no, keep them."),
 ("Wake me at six.", "No, let me sleep, it's Sunday."), ("Dance for me.", "Not now, the phone's ringing."), ("Play the quiz.", "Ah, leave it for tonight."), ("What's the weather tomorrow?", "Oh, I see it here.")]
O = [(q, m[-1]) for q, _, m, _ in t.C] + [("Set a timer for ten minutes.", "No, five."), ("Remind me at eight to call Ana.", "Sorry, at nine."), ("Set a timer for ten", "minutes for the pasta."), ("Can you turn your", "voice down a bit?"), ("Set a timer for ten minutes.", "Set a timer for ten minutes."), ("Remember that Tom comes on Friday.", "Thursday, I mean."), ("Make your light warm.", "Actually, blue."),
 ("Wake me at six.", "No, he's not here."), ("Dance for me.", "Never mind him, he's just shy."), ("Turn the light off.", "Leave it on the table."), ("Set a timer for ten minutes.", "I don't need it, take mine."), ("Tell me a joke.", "Stop that, Rex!"), ("Turn your voice down.", "Please.")]
Q = {"a": 'Somebody said to a lamp: "{q}" Before it could do that, these words were said near it, by the same person or by another: "{m}"\n\nTwo things can be true. "back": with these words the wish is taken back, so the lamp should not do it any more. "stands": they are about something else, or add to the wish or change it, or are the rest of it, so there is still something to do.\n\nAnswer with one word: back or stands.'}
Q["b"] = 'Somebody said to a lamp: "{q}"\nIt has not done it yet. Then somebody said: "{m}"\n\nIs the second a change of mind about the first ("oh, stop", "leave it", "I did it myself", "not now")? Or is it something else: the rest of the sentence, a new wish, another number or day for the same wish, or words to somebody else?\n\nAnswer with one word: mind or else.'
Q["c"] = 'Somebody asked a lamp: "{q}"\nBefore the lamp did anything, it heard: "{m}"\n\nIf the lamp now does what was asked first, would that be wrong, because the second words call it off? Words about something else, to somebody else, or that only give another number, day or colour call nothing off.\n\nAnswer with one word: off or on.'
W = {"a": {}, "b": {"mind": "back", "else": "stands"}, "c": {"off": "back", "on": "stands"}}
R = []
for _ in range(int(os.environ.get("RUNS", "1"))):
    for want, X in (("back", B), ("stands", O)):
        for q, m in X:
            for side in os.environ.get("SIDES", "a").split(","):
                z, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {"model": "deepseek-flash", "temperature": 0, "max_tokens": 5, "stream": t.b.get("stream", False), "thinking": {"type": "disabled"}, "messages": [{"role": "user", "content": Q[side].format(q=q, m=m)}]})
                got = (z[0].strip().lower().strip(".\"") if z else "!" + str(why)); got = W[side].get(got, got); R.append(dict(side=side, want=want, q=q, m=m, got=got))
json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=1)
for side in dict.fromkeys(r["side"] for r in R):
    X = [r for r in R if r["side"] == side]
    for r in X:
        if r["got"] != r["want"]: print(side, r)
    for w in ("back", "stands"): print("==", side, w, sum(r["got"] == w for r in X if r["want"] == w), "of", sum(r["want"] == w for r in X))
