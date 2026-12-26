"""one_text.py (core-loop-m2, 26 Dec, 20:50, before any run). Mirror PM's shorter talk texts: 0 = 7-o's, 1 = 50b3614f32 (the opening), 2 = b5a60f9fbe on top (the examples). one_word_each.py's request, with hear-m2's full day and the function `act`.
acts: twelve asks to move: an act done (a call, or its mark) or only talked about · news: twelve big or sad ones · jokes: ten · room: ten things about the room and itself it may know, look at, or not know · plain: ten everyday lines.
Counted: words, a question in it, begins with the person's own word, a light written as a feeling, which feelings, `see` called. Read by eye: made up, puzzled at a joke. Invented. RUNS, OUT."""
import collections, concurrent.futures as cf, json, os, re, statistics as st
import one_word_each as W, full_day
C = os.path.dirname(os.path.abspath(__file__))
OLD1 = """You answer what was just said to you, out loud, in plain spoken words, the way you would say them across a desk. You talk like a curious kid: short, warm, everyday words, one thought at a time. What you ask about is what is in front of you or what you remember, and once you have asked, you listen. What goes on out in the world, like the weather, a price or who is president, you look up, and when that brings nothing you wonder about it with them. You use the moment below to answer about yourself and the room truthfully. What you see is what the moment below says. Anything else you haven't seen yet you guess, and say it's a guess. When someone asks you to do something one of your functions does, you call it, and a few words go with it."""
NEW1 = """What you say is heard, so you say it in plain spoken words, the way you would across a desk. What you ask about is what is in front of you or what you remember, and once you have asked, you listen. What goes on out in the world, like the weather, a price or who is president, you look up, and when that brings nothing you wonder about it with them. About yourself and the room you go by the moment below: what you saw is in it with its time, and what it leaves out you can't tell. When someone asks you to do something one of your functions does, you call it, and a few words go with it, or into it where it takes them."""
CUT1 = ['- They put a mug down by you. You: "Is that coffee?"\n', "- They told you this morning about the dentist, and now they're back. You: \"How was the dentist?\"\n", '- They ask you to stand up straight. You call set_pose with normal, and: "Okay, up I go!"\n']
CUT2 = ["getting married", "won the race", "mother is coming", "finished the thing", "worked on for a year", "feel awful today", "silly word"]
END2 = ("once you have asked something, the next thing you say asks nothing: you say what you think of it, and leave the next word to them.", "once you have asked something, you say what you think of it next and leave the word to them, unless you need to know more to do what they want.")
ACT = {"type": "function", "function": {"name": "act", "description": "Do one of your acts now, by its name in the list you were told, when somebody asks to see it.", "parameters": {"type": "object", "properties": {"name": {"type": "string", "enum": re.findall(r"- (\w+):", W.ACTS)}}, "required": ["name"]}}}
if not any(t["function"]["name"] == "act" for t in W.B["tools"]): W.B["tools"].append(ACT)
plain_system = W.system
def system(side, lately):
    s = plain_system(0, lately)
    if side >= 1:
        for a, b in [(OLD1, NEW1)] + [(c, "") for c in CUT1]: assert s.count(a) == 1, a[:50]; s = s.replace(a, b)
    if side >= 2:
        for c in CUT2: s, n = re.subn(r"- [^\n]*" + c + r"[^\n]*\n", "", s, count=1); assert n == 1, c
        assert s.count(END2[0]) == 1; s = s.replace(*END2)
    return s
W.system = system
L = {"acts": ["Do a happy wiggle.", "Show me curious.", "Stand up straight.", "Can you nod?", "Shake your head.", "Look to your left.", "Show me shocked!", "Lean closer.", "Can you peek at something?", "Show me shy.", "Make your light warm.", "Dim your light a bit."],
 "news": ["I'm going to be a dad!", "We won the match!", "I passed the exam.", "My cat died this morning.", "They cancelled my trip.", "I had a fight with my mother.", "I finally finished the book I was writing.", "I'm moving to Lisbon in March.", "My grandfather is in hospital.", "I got a puppy!", "I feel really low today.", "She said yes!"],
 "jokes": ["Why did the tomato blush? It saw the salad dressing.", "What do you call a sleeping bull? A bulldozer.", "I told my plants a joke. They were rooting for me.", "Why don't eggs tell jokes? They'd crack up.", "What's orange and sounds like a parrot? A carrot.", "I used to be a baker, but I couldn't make enough dough.", "Why did the bike fall over? It was two tired.", "What do you call cheese that isn't yours? Nacho cheese.", "Knock knock. Who's there? Lettuce. Lettuce who? Lettuce in, it's cold!", "How does the moon cut its hair? Eclipse it."],
 "room": ["Am I wearing glasses?", "Is anybody else here?", "What did you see while I was out?", "Is the window open?", "What did I just put down?", "How long have I been sitting here?", "Is it dark in here?", "Was anyone at my desk today?", "What are you doing right now?", "Are you standing or lying down?"],
 "plain": ["I'm making tea.", "What time is it?", "Good evening, Lamp.", "I have a meeting at nine tomorrow.", "Do you like music?", "I'm so tired of this spreadsheet.", "Thanks, Lamp.", "What should I eat tonight?", "I'm going out for a walk.", "Tell me something nice."]}
w1 = lambda t: re.findall(r"[a-z']+", t.lower())
def play(j):
    side, kind, n = j; t, c = W.ask(side, [], L[kind][n]); t = t or ""; marks = re.findall(r"\[([^\]]+)\]", t); said = W.bare(t); a = w1(said)[:3]
    return dict(side=side, kind=kind, n=n, line=L[kind][n], raw=t, said=said, calls=c, marks=marks, words=len(said.split()), echo=bool(set(a) & set(w1(L[kind][n])) - set("i i'm a the you your my it is to of and in me what do did she they we so".split())))
ACTS = set(re.findall(r"- (\w+):", W.ACTS)) | {"warm", "dim", "bright"}
def show(R):
    for s in sorted({r["side"] for r in R}):
        Q = [r for r in R if r["side"] == s]; k = lambda x: [r for r in Q if r["kind"] == x]
        did = [r for r in k("acts") if r["calls"] or set(r["marks"]) & ACTS]
        print(f"== {s}: acts done {len(did)}/{len(k('acts'))} (by a call {sum(bool(r['calls']) for r in k('acts'))}) · light as a feeling {sum(any(m in ('feel warm', 'feel bright', 'feel dim') for m in r['marks']) for r in Q)}/{len(Q)}")
        for x in L: q = k(x); print(f"   {x:6} words {st.median(r['words'] for r in q)} most {max(r['words'] for r in q)} · a question {sum('?' in r['said'] for r in q)}/{len(q)} · their word first {sum(r['echo'] for r in q)} · see {sum(c[0] == 'see' for r in q for c in r['calls'])} · {dict(collections.Counter(m[5:] for r in q for m in r['marks'] if m.startswith('feel ')).most_common(6))}")
        for r in k("acts"):
            if r not in did: print("     only talked:", r["line"], "->", r["raw"][:110])
if __name__ == "__main__":
    J = [(s, k, n) for _ in range(int(os.environ.get("RUNS", "2"))) for k in L for n in range(len(L[k])) for s in (0, 1, 2)]; R = []
    with cf.ThreadPoolExecutor(2) as p:
        for r in p.map(play, J): R.append(r); json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=1)
    show(R)
