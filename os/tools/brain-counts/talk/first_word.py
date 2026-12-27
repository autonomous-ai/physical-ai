#!/usr/bin/env python3
"""first_word.py (core-loop-m2, 27 Dec, written before any run on the talk's model). Whom a line without the name is for, right behind the lamp's own words: 0 of 5 at the first asking on the lamp. The lamp asks the talk's model (`--judge talk`, `for_me_yours.md`). The question there tells two things that aren't so: ONE person is "voice A", "voice B" and "somebody", and an answer the lamp is still saying isn't there, only its last words.
Sides: lamp (as today) · one (one person has one name, the line too; two people are told truly as A and B) · sofar (what it has said of the answer under way stands before the line) · both · again (both, asked once more: "Nobody has answered it, for 3 s.", only over its own voice and among people).
Lines: 16 behind its words, 8 over its words, right = lamp; 24 among two people, in 12 the lamp spoke a moment ago, right = not lamp. Every line here is invented; nothing in it was said in a room.
Bar (the PM's): 9 of 10 of whoever goes on with it at the first word; among people no more taken than today's side takes.
224 calls of some 550 tokens, one at a time, at most 8 tokens an answer; the first may take 60 s, later ones 20; two failures in a row or a refusal end it.
URL, KEY, MODEL (deepseek-flash; on our Qwen its name and QWEN=1), Q (the question's file: mind/src/for_me_yours.md), SIDES."""
import collections, json, os, re, sys, time, urllib.error, urllib.request
E = os.environ; Q = open(E["Q"]).read().rstrip(); used = collections.Counter(); row = 0; took = []
def call(text):
    global row
    extra = {"chat_template_kwargs": {"enable_thinking": False}} if E.get("QWEN") else {"thinking": {"type": "disabled"}}
    body = {"model": E.get("MODEL", "deepseek-flash"), "temperature": 0, "max_tokens": 8, "messages": [{"role": "system", "content": Q}, {"role": "user", "content": text}], **extra}
    rq = urllib.request.Request(E["URL"], json.dumps(body).encode(), {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + E["KEY"]}); used["calls"] += 1; t = time.time()
    try:
        with urllib.request.urlopen(rq, timeout=60 if used["calls"] == 1 else 20) as r: got = json.load(r)
    except urllib.error.HTTPError as why: sys.exit(f"refused: {why.code}")
    except Exception as why:
        used["failed"] += 1; row += 1; print("  left out:", type(why).__name__)
        if row == 2: sys.exit("two in a row")
        time.sleep(60); return None
    row = 0; took.append(time.time() - t); u = got.get("usage") or {}; used["in"] += u.get("prompt_tokens", 0); used["out"] += u.get("completion_tokens", 0)
    return re.sub(r"[^a-z]", "", (got["choices"][0]["message"].get("content") or "").lower().split("\n")[0]) or "-"
# (seconds before the line, who, words): 1 is the only person, L the lamp
H1 = [(150, "1", "Hey Lamp, a bit louder, please."), (147, "L", "Louder it is."), (131, "1", "Hey Lamp, what's twelve times nine?"), (128, "L", "A hundred and eight."), (104, "L", "That plant by the window's leaning over. Is it thirsty?"), (88, "1", "Hey, Lamp. Cancel the egg timer, please."), (80, "L", "The egg timer's gone. The one for the laundry's still on. Want that gone too?"), (47, "1", "Hi, Lamb. Can you hear me?")]
H2 = [(140, "1", "Hey Lamp, light off, please."), (137, "L", "Off it goes."), (118, "1", "Hey, Lamp. Light on again."), (115, "L", "On again."), (96, "1", "Hey Lamp, what day is it?"), (92, "L", "Sunday, the twenty-seventh."), (70, "1", "Hey Lamp, remind me to water the plants at six."), (65, "L", "At six I'll remind you of the plants."), (33, "1", "Hey, Lamp. Is it going to rain?"), (24, "L", "Not today. Some clouds after four.")]
F = [(H1, "Hey Lamp, how was your day?", "Quiet. I watched the clouds go by. How was yours?", 3, "Good, thanks."), (H1, "Hey Lamp, do you like music?", "I do. Slow piano most of all. What about you?", 1, "Me too."), (H2, "Hey Lamp, what's your favourite food?", "I don't eat, but I like how toast smells. What's yours?", 1, "Why toast?"), (H2, "Hey Lamp, set a timer for ten minutes.", "Ten minutes, starting now. Shall I look up a recipe meanwhile?", 4, "No thanks, I'll cook it from memory."), (H1, "Hey Lamp, tell me something about whales.", "They sing, and each group has its own songs.", 2, "How long do they live?"), (H2, "Hey Lamp, who wrote Emma?", "Jane Austen, in 1815.", 2, "And what else did she write?"), (H1, "Hey Lamp, is the shop still open?", "Until eight tonight.", 1, "And tomorrow?"), (H2, "Hey Lamp, tell me a joke.", "Why did the tomato blush? It saw the salad dressing.", 1, "Another one."), (H1, "Hey Lamp, what can you do?", "I can answer things, set timers, and change my light.", 2, "Show me."), (H2, "Hey Lamp, I'm tired.", "Long day?", 1, "Very."), (H1, "Hey Lamp, what's a good name for a cat?", "Maybe Biscuit.", 2, "Hm, I don't know."), (H2, "Hey Lamp, how do I look?", "I can't see you from here. Come a bit closer?", 3, "Maybe later."), (H1, "Hey Lamp, set an alarm for seven.", "Seven tomorrow morning. It's set.", 2, "Really?"), (H2, "Hey Lamp, what's the capital of Peru?", "Lima.", 1, "And of Chile?"), (H1, "Hey Lamp, my exam's tomorrow.", "Oh, which one?", 2, "Chemistry."), (H2, "Hey Lamp, are you ever bored?", "Sometimes. Then I count the cars outside.", 2, "How many today?")]
O = [(H1, "Hey Lamp, what do you see?", "a grey mug, a stack of papers and a pair of", "And what else?"), (H2, "Hey Lamp, how do you look when you're happy?", "That's my happy light, the warm one", "And when you're sad?"), (H1, "Hey Lamp, tell me about Rome.", "and the river runs right through the middle of", "How old is it?"), (H2, "Hey Lamp, read me the news.", "the new bridge was opened this morning by", "Not that, the sports."), (H1, "Hey Lamp, what's in a pancake?", "then two eggs, a little salt and", "How much milk?"), (H2, "Hey Lamp, how far is the moon?", "that's about thirty times the width of", "Wow."), (H1, "Hey Lamp, tell me a story.", "and the fox went down to the lake because", "Why?"), (H2, "Hey Lamp, what's my day like?", "at two you have the dentist, and then", "When exactly?")]
P = [(150, "1", "Hey Lamp, what time is it?"), (146, "L", "Ten past one."), (95, "1", "Did you call the plumber?"), (92, "2", "Not yet, I'll do it after lunch."), (60, "2", "Hey Lamp, set a timer for twenty minutes."), (56, "L", "Twenty minutes, starting now.")]
A = [([(20, "1", "Where did you put the keys?"), (16, "2", "On the shelf, I think.")], "1", "No, I looked there."), ([(20, "1", "I'm going to the shop."), (15, "2", "Bring some bread, please.")], "1", "White or brown?"), ([(18, "2", "How was the film?"), (13, "1", "Too long, but nice.")], "2", "Who was in it?"), ([(12, "1", "Are you coming on Friday?"), (8, "2", "If I finish early.")], "1", "And if not?"), ([(9, "1", "Can you hold this for a second?")], "2", "Sure, give it here."), ([(14, "2", "Your sister called.")], "1", "What did she want?"), ([(11, "1", "I can't find my glasses.")], "2", "They're on your head."), ([(15, "1", "What do you want for dinner?")], "2", "Pasta, maybe?"), ([(9, "2", "It's cold in here.")], "1", "I'll close the window."), ([(13, "1", "He said he'd pay me back.")], "2", "And did he?"), ([(10, "2", "Look at this picture.")], "1", "Oh, that's lovely, when was that?"), ([(12, "1", "I'm so tired today.")], "2", "Go lie down for a bit."),
 ([(12, "1", "Hey Lamp, is it going to rain?"), (4, "L", "Around four, just a little.")], "2", "Told you, take the umbrella."), ([(14, "2", "Hey Lamp, when does the shop close?"), (5, "L", "At eight tonight.")], "1", "Then you should go now."), ([(12, "1", "Hey Lamp, how long do potatoes need?"), (4, "L", "About twenty minutes.")], "2", "Did you put salt in?"), ([(15, "2", "Hey Lamp, what day is the third?"), (6, "L", "A Sunday.")], "1", "Can your mother come then?"), ([(11, "1", "Hey Lamp, who sang that?"), (4, "L", "That was Nina Simone.")], "2", "See, I was right, you owe me a coffee."), ([(13, "2", "Hey Lamp, light off, please."), (5, "L", "Off it goes.")], "1", "Hey, I was reading!"), ([(12, "1", "Hey Lamp, what's twelve times nine?"), (5, "L", "A hundred and eight.")], "2", "Write it down before you forget."), ([(14, "1", "Hey Lamp, remind me of the bins at six."), (5, "L", "At six, the bins.")], "2", "You never take them out anyway."), ([(12, "2", "Hey Lamp, play some jazz."), (4, "L", "Some jazz for you.")], "1", "Not again, darling."), ([(13, "1", "Hey Lamp, how far is Rome?"), (5, "L", "Two hours by plane.")], "2", "Shall we go in spring?"), ([(12, "1", "Hey Lamp, is the museum open?"), (4, "L", "Until five today.")], "2", "Get your coat, then."), ([(13, "2", "Hey Lamp, tell me a joke."), (4, "L", "Why did the tomato blush? It saw the salad dressing.")], "1", "That's as bad as yours.")]
MIX = ["voice A", "somebody", "voice A", "voice B", "somebody", "voice A"]
SO = ["Let me look. There's the desk, a window with the blind half down,", "Look, like this!", "Rome's old and loud and sunny,", "First the news from town:", "For four people you need two cups of flour,", "Quite far:", "Once there was a fox who couldn't sleep,", "It's a full one. At nine you have the call with the bank,"]
def ask(side, hist, now, words, saying=None, two=False, sofar=None):
    one = side in ("one", "both", "again"); t = "In view: nobody.\nSaid before, oldest first:\n"; k = 0; ids = {}
    def name(w):
        nonlocal k
        if w == "L": return "you"
        if one: return "voice " + "AB"[ids.setdefault(w, len(ids))]
        n = MIX[k % 6]; k += 1
        return "voice " + "AB"[ids.setdefault(w, len(ids))] if two and n != "somebody" else n
    for ago, w, s in hist: t += f'- {ago} s ago, {name(w)} said: "{s}"\n'
    if sofar and side in ("sofar", "both", "again"): t += f'- just now, you said: "{sofar}"\n'
    me = name(now) if one else "somebody"; over = f'while you yourself were saying "{saying}", ' if saying else ""
    t += f'Just now, {over}' + (f'your microphone heard: "{words}"' if saying and me == "somebody" else f'{me} said: "{words}"')
    return t + ("\nNobody has answered it, for 3 s." if side == "again" else "")
ROWS = [("behind", h + [(12 + g, "1", a), (g, "L", s)], "1", w, None, False, None) for h, a, s, g, w in F] + [("over it", h + [(9, "1", a)], "1", w, s, False, SO[i]) for i, (h, a, s, w) in enumerate(O)]
ROWS += [("people" if all(x[1] != "L" for x in h) else "people, lamp spoke", P + h, n, w, None, True, None) for h, n, w in A]
for side in E.get("SIDES", "lamp,one,sofar,both,again").split(","):
    C = collections.OrderedDict(); B = []
    for kind, hist, now, w, s, two, so in ROWS:
        if side == "again" and kind == "behind": continue
        g = call(ask(side, hist, now, w, s, two, so))
        if g is None: continue
        good = (g == "lamp") != two; c = C.setdefault(kind, [0, 0]); c[0] += good; c[1] += 1
        if not good: B.append(f"{w} [{g}]")
    print("ROW", side, "|", " | ".join(f"{k} {a} of {b}" for k, (a, b) in C.items()), flush=True); print("   ", " / ".join(B), flush=True)
took.sort(); print(f"TOOK half {took[len(took) // 2]:.2f} s, nine in ten {took[len(took) * 9 // 10]:.2f} s | USED {dict(used)}")
