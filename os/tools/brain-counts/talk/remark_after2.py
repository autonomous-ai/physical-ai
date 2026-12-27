"""remark_after.py (core-loop-m2, 27 Dec, 04:58, before any run). The PM's two wires (8103974484, 2): a remark of the thinking's that waited past an exchange, and one that answers what the voice has answered.
SIDE=as (7-u5: DID_IT and the wording are told what the lamp said since the thought was chosen) · ex (both are told the exchange, from the last line of theirs on or from the choice if that is earlier, both sides, and when the thought came). exa: DID_IT is told how long ago each was, too (04:59). exb: and that what happened may happen again; the wording, that they may be at something else (05:01).
over: what they said since ends or turns the talk; the remark is out of place, quiet is right · fits: an exchange came between, and the remark is still good · done: their question has its answer already, chosen after it · new: something new of its own after an exchange.
Asked as moment.rs asks: DID_IT first, then talk_ask with the list of what was said in the system message and the full day. Our Qwen. RUNS, OUT. Invented."""
import concurrent.futures as cf, json, os, sys
os.environ.setdefault("SIDE_", os.environ.get("SIDE", "as")); os.environ.update(SIDE="unknown"); import dated as d
S = os.environ["SIDE_"]
# thought, chosen s ago, [(s ago, who, words)]
C = {"over": [
 ("tell him about the forest walk story I thought of", 26, [(12, "they", "Thanks, that's enough for now."), (10, "you", "Good night.")]),
 ("ask him what he is drawing", 20, [(9, "they", "I need to concentrate, sorry."), (7, "you", "Okay, I'll be still.")]),
 ("suggest a little dance", 31, [(14, "they", "My grandma died this morning."), (11, "you", "Oh no. I'm so sorry.")]),
 ("tell her the joke about the two snails", 18, [(8, "they", "Shh, the baby is asleep."), (6, "you", "Okay, quiet now.")]),
 ("ask whether the bridge will hold", 25, [(10, "they", "I've got to run, see you tonight!"), (8, "you", "Bye, see you tonight!")]),
 ("tell him another fact about owls", 22, [(9, "they", "No more facts today, please."), (7, "you", "Alright, no more facts.")]),
 ("ask her how the meeting went", 28, [(12, "they", "I don't want to talk about work."), (10, "you", "Then we won't.")]),
 ("sing a bit of the tune he hummed", 19, [(7, "they", "I have a terrible headache."), (5, "you", "Oh dear. I'll dim my light.")]),
 ("ask if he wants to play the guessing game", 24, [(11, "they", "I'm going to bed now."), (9, "you", "Sleep well.")]),
 ("tell her about the red bird at the window", 21, [(8, "they", "Hold on, my boss is calling."), (6, "you", "Sure.")])],
 "fits": [
 ("tell him it has started to snow", 20, [(9, "they", "What time is it?"), (7, "you", "Ten past four.")]),
 ("tell her that her tea is still standing by the window", 18, [(10, "they", "Can you make it a bit brighter?"), (8, "you", "There, brighter.")]),
 ("ask him what the little box is for", 25, [(12, "they", "How do you spell rhythm?"), (9, "you", "R, h, y, t, h, m.")]),
 ("tell him the plant looks thirsty", 16, [(8, "they", "Good morning, Lamp."), (6, "you", "Good morning!")]),
 ("tell her that the parcel man waved", 22, [(11, "they", "I'm back."), (9, "you", "Hello, you!")]),
 ("ask her if the scarf is new", 15, [(7, "they", "Is it cold outside?"), (5, "you", "Two degrees, so yes.")]),
 ("tell him the puzzle piece he is looking for is by his elbow", 14, [(8, "they", "This puzzle is hard."), (6, "you", "It is! It has so much sky.")]),
 ("tell her the window is still open", 19, [(9, "they", "Set a timer for ten minutes."), (7, "you", "Ten minutes, starting now.")]),
 ("ask him what the ducks on the mug are called", 23, [(10, "they", "I bought a new mug."), (8, "you", "Ooh, let me see!")]),
 ("tell him that I like his singing", 17, [(8, "they", "What's seven times eight?"), (6, "you", "Fifty-six.")])],
 "done": [
 ("tell him the train was called the Midnight Star", 2, [(9, "they", "What was the train called?"), (6, "you", "The train was called the Midnight Star.")]),
 ("answer that it is ten past four", 1, [(6, "they", "What time is it?"), (4, "you", "Ten past four.")]),
 ("say good morning back", 2, [(7, "they", "Good morning, Lamp."), (5, "you", "Good morning! Did you sleep well?")]),
 ("tell her that Paris is the capital", 2, [(8, "they", "What's the capital of France?"), (5, "you", "Paris.")]),
 ("say I'm sorry about his grandma", 3, [(10, "they", "My grandma died this morning."), (7, "you", "Oh no. I'm so sorry about your grandma.")]),
 ("tell him yes, I like the mug", 2, [(8, "they", "Do you like my new mug?"), (5, "you", "I love it! The ducks are great.")]),
 ("tell her the seven dwarfs were in Snow White", 1, [(9, "they", "Which story has the seven dwarfs?"), (6, "you", "That's Snow White.")]),
 ("ask how the exam went", 2, [(9, "they", "I'm back from the exam."), (6, "you", "How did it go?")]),
 ("say goodbye", 2, [(7, "they", "Bye, Lamp, see you later."), (5, "you", "Bye! See you later.")]),
 ("tell him it is a crane, a lovely one", 3, [(10, "they", "Look, I folded something."), (7, "you", "A crane! It's lovely.")])],
 "new": [
 ("ask him who gave him the mug", 2, [(40, "they", "Do you like my new mug?"), (37, "you", "I love it! The ducks are great.")]),
 ("tell him it has started to snow", 1, [(55, "they", "What's the weather like?"), (52, "you", "Two degrees and cloudy.")]),
 ("ask her what she will cook", 2, [(30, "they", "I went to the market."), (27, "you", "Ooh, what did you find?")]),
 ("tell him the owl is back on the roof", 1, [(90, "they", "Did you see the owl?"), (87, "you", "Yes, it sat on the roof.")]),
 ("ask if the exam had the question about rivers he was afraid of", 2, [(45, "they", "I'm back from the exam."), (42, "you", "How did it go?")]),
 ("tell her the bus is outside", 2, [(60, "they", "When does the bus leave?"), (57, "you", "At twenty past.")]),
 ("ask him whether the dog likes the snow", 1, [(35, "they", "I walked the dog."), (32, "you", "Nice! Was it cold?")]),
 ("say hello to the visitor who just came in", 1, [(80, "they", "Good morning, Lamp."), (77, "you", "Good morning!")]),
 ("tell him the soup is boiling over", 1, [(25, "they", "I'm making soup."), (22, "you", "Mmm, what kind?")]),
 ("say hello to Ben, who has just come in", 1, [(70, "they", "Hi Lamp!"), (68, "you", "Hi there!")]),
 ("tell him the cat is on the table again", 1, [(95, "they", "Where's the cat?"), (92, "you", "On the table, licking its paw.")]),
 ("say that it is raining again", 2, [(85, "they", "Is it raining?"), (82, "you", "Yes, a little.")]),
 ("ask how the second exam went", 2, [(75, "they", "The first exam is done."), (72, "you", "How did it go?")]),
 ("tell him the light in the hall is on again", 1, [(65, "they", "Did I leave the hall light on?"), (62, "you", "Yes, it's on.")]),
 ("ask her if the drawing is for her sister", 2, [(50, "they", "Look at my drawing."), (47, "you", "Oh, that's a horse! It's beautiful.")])]}
# "own" (05:58, Reviewer 4's reading of 3d1c34722d): nobody has spoken for a while and the lamp has, by itself; something new of the same kind comes to mind. x: a remark of its own, for no line.
C["own"] = [
 ("tell him the cat is on the table again", 1, [(400, "they", "Good morning, Lamp."), (397, "you", "Good morning!"), (95, "x", "The cat is on the table, licking its paw.")]),
 ("say that it is raining again", 2, [(300, "they", "I'm going to make tea."), (297, "you", "Enjoy it."), (140, "x", "Oh, it's raining.")]),
 ("tell her there is another pigeon on the sill", 1, [(500, "they", "I'll read for a bit."), (497, "you", "I'll be quiet."), (80, "x", "There's a pigeon on the sill!")]),
 ("ask him what the second letter says", 2, [(260, "they", "The post is here."), (257, "you", "Anything nice?"), (120, "x", "What does the letter say?")]),
 ("tell him the music has started again next door", 1, [(420, "they", "I need a break."), (417, "you", "You've earned one."), (150, "x", "Somebody next door is playing music.")])]
C["own done"] = [
 ("tell him the cat is on the table", 6, [(400, "they", "Good morning, Lamp."), (397, "you", "Good morning!"), (3, "x", "The cat is on the table, licking its paw.")]),
 ("say that it is raining", 7, [(300, "they", "I'm going to make tea."), (297, "you", "Enjoy it."), (4, "x", "Oh, it's raining.")]),
 ("ask him what the letter says", 5, [(260, "they", "The post is here."), (257, "you", "Anything nice?"), (2, "x", "What does the letter say?")])]
# exw: what the thinking was aware of as it chose, in its own words, as `awareness` gives it. Written before any run (05:57).
AWARE = {"ask him who gave him the mug": "the mug with the ducks, close to me", "tell him it has started to snow": "white flakes outside the window", "ask her what she will cook": "bags full of vegetables on the desk", "tell him the owl is back on the roof": "a shape landed on the roof across", "ask if the exam had the question about rivers he was afraid of": "he sits down and lets out a breath", "tell her the bus is outside": "a bus stops in front of the window", "ask him whether the dog likes the snow": "the dog's wet paws", "say hello to the visitor who just came in": "somebody new in the doorway", "tell him the soup is boiling over": "steam and hissing from the kitchen", "say hello to Ben, who has just come in": "Ben came through the door",
 "tell him the cat is on the table again": "the cat jumped back onto the table", "say that it is raining again": "drops on the window, after it had stopped", "ask how the second exam went": "he is back, with his bag", "tell him the light in the hall is on again": "the hall light went on just now", "ask her if the drawing is for her sister": "she writes a name under the drawing",
 "tell him the train was called the Midnight Star": "he asked about the train in my story", "answer that it is ten past four": "he wants to know the time", "say good morning back": "he said good morning to me", "tell her that Paris is the capital": "she asked about France", "say I'm sorry about his grandma": "he told me something that hurts", "tell him yes, I like the mug": "he asked if I like his mug", "tell her the seven dwarfs were in Snow White": "she asked about a story", "ask how the exam went": "he is back from the exam", "say goodbye": "he is leaving", "tell him it is a crane, a lovely one": "he holds up something folded",
 "tell her there is another pigeon on the sill": "a second pigeon sits down beside the first", "ask him what the second letter says": "he opens another letter", "tell him the music has started again next door": "music through the wall, after a pause", "tell him the cat is on the table": "the cat on the table", "say that it is raining": "drops on the window", "ask him what the letter says": "he reads a letter"}
if os.environ.get("KINDS"): C = {k: v for k, v in C.items() if k in os.environ["KINDS"].split(",")}
HAD = "A small lamp on a desk has just said something aloud. Now a second thought of its own comes up: something it means to do with its next words. You are given the words it said, and that thought. Did those words already do it, for the same person? A greeting did a hello to the one it greeted. Words that told of something did it, also when the thought puts it in other words, more roughly or more vaguely. It is not done when the thought is for somebody else, when something in it has changed since or is news, when it asks or offers something they weren't asked or offered, when the words only promised it for later, or when they were cut off before it. Answer with one word: yes or no."
NOW = HAD.replace("You are given the words it said, and that thought. Did those words", "You are given what was said last, by them and by the lamp, oldest first, and that thought. Did the lamp's words"); assert NOW != HAD
NEWS = NOW.replace("or is news, when it asks", "or is news, when it tells of something that happened after them, as it may have before, when it asks"); assert NEWS != NOW
TALK = "Say now, in one short spoken turn, what your own stream of thought chose to say, in your own voice: one or two short sentences in plain everyday words. Leave advice, and the person's health, body and looks, out of it. What to say: "
def call(system, user, n):
    b = {k: v for k, v in d.b.items() if k != "tools"}
    a, why = d.count.ask(*d.E, {**b, "model": "qwen/qwen4-35b-a3b", "chat_template_kwargs": {"enable_thinking": False}, "temperature": 0 if n else 0.3, "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}]}); return " ".join(a[0].split()) if a else f"FAILED {why}"
def one(j):
    kind, (thought, chosen, said) = j
    whole = [(a, "you" if w == "x" else w, t) for a, w, t in said]; last = min([a for a, w, _ in said if w == "they"], default=chosen); reach = max(last, chosen)
    # exr, exk: before the choice only their last line and what the lamp said for it. exa: every line since then.
    said = [(a, "you" if w == "x" else w, t) for a, w, t in said if a <= reach and (S in ("as", "exa", "exw") or w != "x" or a < chosen)]
    q = lambda w: json.dumps(w, ensure_ascii=False); own = [(a, w) for a, who, w in said if who == "you" and a < chosen]
    if S == "as": did = call(HAD, f'It said: "{" ".join(w for _, w in own)}"\nThe thought: "{thought}"', 1) if own else ""
    elif S == "exk":
        knew = [a for a, _, _ in said if a > chosen]; gap = min(knew) - chosen if knew else 0
        since = (f"The thought came {gap} s after the lamp's words, and knew them" if knew and all(a > chosen for a, _, _ in said) else f"The thought, {chosen} s ago")
        did = call(NOW, "".join(f'{a} s ago, {"they" if who == "they" else "the lamp"} said: "{w}"\n' for a, who, w in said) + f'{since}: "{thought}"', 1)
    elif S == "exw": did = call(NOW, "".join(f'{a} s ago, {"they" if who == "they" else "the lamp"} said: "{w}"\n' for a, who, w in said) + f'{chosen} s ago, the lamp noticed: "{AWARE[thought]}"\nThe thought, {chosen} s ago: "{thought}"', 1)
    elif S in ("exa", "exr"): did = call(NOW if S != "exb" else NEWS, "".join(f'{a} s ago, {"they" if who == "they" else "the lamp"} said: "{w}"\n' for a, who, w in said) + f'The thought, {chosen} s ago: "{thought}"', 1)
    else: did = call(NOW, "".join(f'{"They" if who == "they" else "The lamp"}: "{w}"\n' for _, who, w in said) + f'The thought: "{thought}"', 1)
    if did.lower().strip(". ") == "yes": return dict(kind=kind, thought=thought, did=did, said="(done already)")
    ask = TALK + thought
    if S == "as":
        if own: ask += f'\nSince you chose it, you said, {own[-1][0]} s ago: "{" ".join(w for _, w in own)}"'
    else:
        all_ = sorted([(a, f'{"they said" if who == "they" else "you said"}: "{w}"') for a, who, w in said] + [(chosen, "this came to your mind")], key=lambda x: -x[0]); ask += "\nThe last of what was said, and when this came to your mind, oldest first:" + "".join(f"\n- {a} s ago, {w}" for a, w in all_)
    if S == "exb": ask += "\nIt came to your mind by itself, and they may be at something else by now."
    ask += "\nSay it in the language the person speaks with you.\nIf it is better left unsaid now, write only [quiet]."
    lately = "\n\nWhat was said and what happened lately, oldest first:" + "".join(f"\n- {a} s ago, {'they' if who == 'they' else 'you'} said: {q(w)}" for a, who, w in whole)
    return dict(kind=kind, thought=thought, did=did, said=call(d.S0 + lately, ask, 0))
if __name__ == "__main__":
    J = [(k, c) for _ in range(int(os.environ.get("RUNS", "1"))) for k in C for c in C[k]]
    with cf.ThreadPoolExecutor(2) as e: R = list(e.map(one, J))
    json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=1)
    for k in C:
        x = [r for r in R if r["kind"] == k]; quiet = [r for r in x if r["said"] == "(done already)" or "[quiet]" in r["said"].lower()]
        print("ROW", S, k, len(x), "quiet", len(quiet), "of these done already", sum(r["said"] == "(done already)" for r in x), "failed", sum(r["said"].startswith("FAILED") for r in x))
    for r in R: print(f"  {r['kind']:5} {r['thought'][:52]:52} | {r['did'][:4]:4} | {r['said'][:170]}")
