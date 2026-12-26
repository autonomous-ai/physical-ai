"""waits_on.py (core-loop-m2, 26 Dec, 17:41, the sixth form; these talks shaped its words, so it needs others). After each answer, by a question of its own: is what the lamp waited for over, or on (OVER, with its own last words in it)? Over: is something new open (ASK)? On: what does it wait for now (OPEN)? Whole talks, also with the time asked in the middle. CASES=a file {name: [[they, lamp, waits true/false/null], ...]} in place of G. No number in the words. Each step: does it wait (True/False)? None: either is fine. Bar: 9 in 10 of the steps, no step after an end. RUNS, OUT."""
import json, os, sys
D = os.path.dirname(os.path.abspath(__file__)); here = D + "/account-count-45274091ae"; sys.path.insert(0, here); import count
b = json.loads(open(here + "/asks.jsonl").readline())["body"]; b["model"] = "deepseek-flash"; b.pop("tools", None); b.pop("tool_choice", None)
G = {
 "animal, they guess": [("Think of an animal and I'll guess it.", "Okay! I've got one. Ask me anything!", True), ("Does it live in water?", "Sometimes! It loves a swim.", True), ("What time is it?", "Ten past four.", True), ("Has it got feathers?", "Yes, it does.", True), ("Is it a penguin?", "Yes! You got it!", False), ("Thanks, that was fun.", "Any time!", False)],
 "animal, it guesses": [("I'll think of an animal and you guess.", "Ooh, okay. Does it have fur?", True), ("No.", "Hm. Can it fly?", True), ("Yes.", "Is it a parrot?", True), ("Hold on, somebody's at the door.", "Okay, I'll be here.", True), ("I'm back. No, not a parrot.", "An owl?", True), ("Yes!", "Ha! Got it.", False)],
 "quiz": [("Give me a quiz about space, three questions.", "Okay! Which planet has the biggest rings?", True), ("Saturn.", "Right! Next: which one is closest to the sun?", True), ("Can you turn the light up?", "There, brighter.", True), ("Mercury.", "Yes! Last one: who walked on the moon first?", True), ("Neil Armstrong.", "Three out of three!", False), ("Set a timer for five minutes.", "Five minutes.", False)],
 "given up": [("Tell me a riddle.", "What has hands but can't clap?", True), ("Hmm, a clock?", "Yes! A clock.", False), ("Another one.", "What gets wetter the more it dries?", True), ("No idea, let's stop.", "It's a towel. Okay, enough riddles.", False), ("I'm making coffee.", "Mm, smells good, I bet.", False)],
 "a thing it needs": [("Set a timer.", "For how long?", True), ("Never mind.", "Okay.", False), ("Remind me to call Ana.", "When shall I remind you?", True), ("At five.", "I'll remind you at five to call Ana.", False)],
 "an ordinary talk": [("I'm back.", "Hi! How was it?", False), ("Long. The train was late.", "Oh no. Are you hungry?", False), ("A bit.", "There's always toast.", False), ("Ha, true.", "What are you up to tonight?", False)],
}
ASK = """You are Lamp, a small robot at somebody's desk.{before} This was just said:
They said: "{q}"
You said: "{a}"

Is something open between you now that can't go on until they do their part: their guess, their answer to a riddle or a quiz, their question in a guessing game, their choice, or a thing you need to know before you can do what they asked? A game stays open over something else said in between, until it is won, given up or over. A friendly question that leaves nothing standing still if nobody answers is no such thing.

If so, write in a few words what you are waiting for from them, as it goes on from "You are waiting for". If not, write only: nothing"""
OPEN = """You are Lamp, a small robot at somebody's desk. You are waiting for {was}. Then this was said:
They said: "{q}"
You said: "{a}"

Are you still waiting, for the same or for the next thing in it? Something else said in between, or a short break, ends nothing. It is over when it was answered and nothing more is asked of them, when the game was won or finished, or when they gave it up.

If you are still waiting, write in a few words what for, as it goes on from "You are waiting for". If it is over, write only: nothing"""
G["the door in between"] = [("Give me a riddle.", "What has a neck but no head?", True), ("Wait, my phone.", "Sure, go ahead.", True), ("Okay, back. A bottle?", "Yes, a bottle!", False)]
G["thirsty in between"] = [("Let's play twenty questions, you think of something.", "Got it! Go on, ask.", True), ("I'm getting a drink first.", "Okay, I'm not going anywhere.", True), ("Is it alive?", "No, it isn't.", True), ("Is it a chair?", "No, but you can find it in a kitchen.", True), ("I'm bored of this.", "Okay, let's leave it. It was a spoon.", False)]
G["told, and gone on"] = [("Set a timer.", "For how long?", True), ("Oh, it's raining!", "It is? Let me see... yes, quite hard.", None), ("Ten minutes.", "Ten minutes, starting now.", False)]
G["quiz, unsure"] = [("Ask me something about birds.", "Which bird can't fly but swims?", True), ("Hmm. Give me a hint.", "It wears black and white.", True), ("A penguin!", "Yes!", False), ("Cool. Is it raining?", "Let me see. No, it's dry.", False)]
G["a story, choosing"] = [("Tell me a story where I choose.", "You're at a fork in the woods. Left is dark, right smells of bread. Which way?", True), ("Right.", "You find a tiny bakery. The door is open. Go in, or knock?", True), ("Go in.", "Inside, a cat in an apron gives you a bun. The end!", False), ("Nice.", "I liked the cat.", False)]
G["lost patience"] = [("Think of a number and I'll guess it.", "Got one! Between one and twenty.", True), ("Seven.", "Higher!", True), ("Oh, my tea's getting cold.", "Go and rescue it!", True), ("Twelve?", "Lower!", True), ("Just tell me.", "It was ten.", False)]
OVER = """Lamp, a small robot at a desk, talks with somebody.
Lamp said: "{a0}"
So it was waiting for {was}.
They said: "{q}"
Lamp said: "{a}"

How does it stand now?
over: they gave what Lamp was waiting for and it asks no more of them, or the round was won or finished, or Lamp gave the answer away, or they had enough of it
on: they haven't given it yet, or something else came in between, or Lamp now wants the next thing in the same game

Answer with one word: over or on."""
if os.environ.get("CASES"): G = json.load(open(os.environ["CASES"]))
M = os.environ["MD"]; MD = {k: open(f"{M}/waits_{k}.md").read() for k in ("over", "new", "still")}  # pai-mind's own files, asked as asked_first.rs asks them
def one(system, told):
    for _t in range(2):
        z, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {**b, "messages": [{"role": "system", "content": system}, {"role": "user", "content": told}]})
        if z: return " ".join(z[0].split())
    return f"!{why}"
q_ = lambda w: w.strip().replace('"', "'"); R = []
for n in range(int(os.environ.get("RUNS", "1"))):
    for name, steps in G.items():
        was = a0 = ""; began = None
        for q, a, want in steps:
            q, a = q_(q), q_(a); said = f'They said: "{q}"\nYou said: "{a}"'; word = one(MD["over"], (f'It began so:\nThey said: "{began[0]}"\nLamp said: "{began[1]}"\n\n' + (f'Now:\nLamp said: "{a0}"\n' if a0 != began[1] else 'Now:\n') if os.environ.get("BEGAN") else f'Lamp said: "{a0}"\n') + f'So it was waiting for {was}.\nThey said: "{q}"\nLamp said: "{a}"') if was else ""
            on = bool(was) and not word.lower().strip(' ."').startswith("over")
            t = one(MD["still"], (f'It began so:\nThey said: "{began[0]}"\nYou said: "{began[1]}"\n\n' if os.environ.get("BEGAN") else "") + f"You are waiting for {was}.\n{said}") if on else one(MD["new"], (f"You were waiting for {was}, and that is over now.\n" if was else "") + said)
            what = t.removeprefix("You are waiting for").strip().strip('".').strip(); is_ = bool(what) and not what.lower().startswith("nothing") and t[:1] != "!"
            if is_ and not on: began = (q, a)
            if not is_: was = a0 = ""
            elif not (on and what == was): was, a0 = what, a
            R.append(dict(talk=name, run=n, want=want, q=q, a=a, said=t, over=word, ok=(want is None or is_ == want) and t[:1] != "!"))
json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=1)
print("waits", sum(r["ok"] for r in R if r["want"]), "of", sum(r["want"] is True for r in R), "| doesn't", sum(r["ok"] for r in R if r["want"] is False), "of", sum(r["want"] is False for r in R))
for r in R: print("ok  " if r["ok"] else "MISS", r["talk"], "|", r["q"], "/", r["a"][:60], "->", r["said"][:110])
