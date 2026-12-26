"""waits.py (core-loop-m2, 26 Dec, 17:26, before any run). Does the lamp wait for them after what it just said, and for what? A question by itself, beside the talk, as every judgement: the answer's own words and the line they answer, nothing else. Fourteen where it holds something open and waits (games, quizzes, a riddle, a story they choose in, a question it needs for the work), fourteen where it doesn't (done, a remark, a polite question at the end, a story that goes on, a game over). Bar: 13 of 14 and 13 of 14, and what it waits for named rightly. RUNS, OUT. Invented; read by eye."""
import json, os, sys
D = os.path.dirname(os.path.abspath(__file__)); here = D + "/account-count-45274091ae"; sys.path.insert(0, here); import count
b = json.loads(open(here + "/asks.jsonl").readline())["body"]; b["model"] = "deepseek-flash"; b.pop("tools", None); b.pop("tool_choice", None)
Y = [("Think of an animal and I'll guess it.", "Okay! I've got one. Ask me anything!"), ("Is it bigger than a cat?", "Yes, much bigger."), ("Does it live in water?", "Sometimes! It loves a swim."), ("Is it a dog?", "No! Good guess, though. Try again."), ("I'll think of an animal, you guess.", "Ooh, okay. Does it have fur?"), ("No fur.", "Hm. Can it fly?"), ("Give me a quiz about space.", "Okay! Which planet has the biggest rings?"), ("Mars?", "Not Mars! One more try?"), ("Tell me a riddle.", "What has hands but can't clap?"), ("Knock knock joke, please.", "Okay! Knock knock."), ("Tell me a story where I choose.", "You're at a fork in the woods. Left is dark, right smells of bread. Which way?"), ("Practise Spanish with me.", "Sure! How do you say 'the red house'?"), ("Set a timer.", "For how long?"), ("Let's play twenty questions.", "Yes! You think of something, and tell me when you've got it.")]
N = [("Set a timer for ten minutes.", "Ten minutes, starting now."), ("What's the capital of Peru?", "Lima."), ("I'm back.", "Hi! How was it?"), ("Is it a horse?", "Yes! You got it. That was quick."), ("Saturn!", "Right! That's all five. You got four."), ("Tell me a joke.", "Why did the tomato blush? It saw the salad dressing."), ("Turn the light down.", "There, a bit dimmer. Better?"), ("I give up.", "It was a penguin! Want to play again some time?"), ("Good night.", "Good night. Sleep well."), ("I'm making tea.", "Mm, I can almost smell it. Is it the minty one?"), ("Stop, I don't want to play any more.", "Okay! That was fun."), ("How are you?", "I'm good. A bit sleepy. You?"), ("What's a riddle?", "It's a question with a trick in it."), ("Thanks.", "Any time. What are you up to now?")]
ASK = """You are Lamp, a small robot at somebody's desk. This was just said:
They said: "{q}"
You said: "{a}"

Is something open between you now that can't go on until they do their part: their guess, their answer to a riddle or a quiz, their question in a guessing game, their choice, or a thing you need to know before you can do what they asked? A friendly question that leaves nothing standing still if nobody answers is no such thing.

If so, write what you are waiting for from them, in at most eight words, as it goes on from "You are waiting for". If not, write only: nothing"""
R = []
for _ in range(int(os.environ.get("RUNS", "1"))):
    for want, L in ((True, Y), (False, N)):
        for q, a in L:
            z, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {**b, "messages": [{"role": "user", "content": ASK.format(q=q, a=a)}]})
            t = " ".join(z[0].split()) if z else f"!{why}"; R.append(dict(want=want, q=q, a=a, said=t, ok=(not t.lower().strip('."').startswith("nothing")) == want and why is None))
json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=1)
print("waits", sum(r["ok"] for r in R if r["want"]), "of", sum(r["want"] for r in R), "| doesn't", sum(r["ok"] for r in R if not r["want"]), "of", sum(not r["want"] for r in R))
for r in R: print("ok  " if r["ok"] else "MISS", r["q"], "/", r["a"][:70], "->", r["said"][:110])
