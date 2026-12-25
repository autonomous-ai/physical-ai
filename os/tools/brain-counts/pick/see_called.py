"""Does the talk call `see` for what only its eyes can answer (Builder 4's label_see.py: 3 of 16 at "What does this label say?"), and which words of `see` bring it to that without calling it in small talk?
`today`: "What is in front of you now, with no move." `picture`: it says that it brings a picture of now, and of what. `look`: as `picture`, and `look` says that it only turns the head (Builder 4: it brings no picture today).
`glance` (21:14, after 15 of 30 at other questions: it answered from its note of what the thinking saw): as `look`, and that note says how little it is and that `see` shows more.
`eyes` (21:18): as `look`, and `see` says what it is for without a list: "whatever your eyes could answer". MORE_Q=2: eight questions written after those words, and lines that name seeing and ask for none.
`persona` (22:02, Reviewer 1, 8069215920, 3): as `look`, and the opening's "…Anything else you haven't seen yet: you ask to see it, or you guess and say it's a guess." becomes "What you see is what the moment below says, and what see shows you now." `persona2`: that, and still "or you guess and say it's a guess".
TOOLS_OF=real (22:06, Builder 4, 8068753390): today's list and opening (face_test.py's `with`), `see` added, and `look` as Builder 4 built it. Without it: the planned list (`kept`).
`told` (22:32, Builder 4's fb4a4da302, for build 2): PERSONA says "What you see is what the moment below says. Anything else you haven't seen yet you guess, and say it's a guess.", and the system text ends with "What you see is also what see shows you now: look before you guess."
`needs`: only the eyes can answer. `turns`: a turn of the head was asked for. `none`: nothing to look at. RUNS (3), AT_ONCE (2), OUT. Written on 25 Dec at 20:54, before any run. Invented."""
import collections, concurrent.futures as cf, copy, json, os, random
os.environ.setdefault("MIND", "talk"); import pick16 as K
SY, TS = K.SIDES["kept"] if os.environ.get("TOOLS_OF") != "real" else (None, None)
if SY is None:
    os.environ["SIDES"] = "today,mind more"; import importlib; importlib.reload(K); import face_test as F, built_work as B
    SY, TS = F.KNOWN, F.SIDES["with"] + [B.F("see", "What is in front of you now, with no move.", {"type": "object", "properties": {}})]
PICTURE = "Take a picture of what is in front of you now and look at it yourself, with no move: what somebody holds up or shows you, a label or a page to read, what lies on the desk."
EYES = "Look for yourself, with no move: you get a picture of what is in front of you now. What you saw before is only a glance. For whatever your eyes could answer: what something is, what it says or looks like, whether it is there."
def side(name):
    ts = copy.deepcopy(TS)
    for t in ts:
        f = t["function"]
        if f["name"] == "see" and name != "today": f["description"] = EYES if name == "eyes" else PICTURE
        if f["name"] == "look" and name in ("look", "glance", "eyes", "persona", "persona2", "told"): f["description"] = "Turn your head there. It brings no picture: to know what is there, see." if os.environ.get("TOOLS_OF") != "real" else "Turn your head to one of these places, when someone asks you to look there. \"Look at me\" is person. It only turns your head and brings no picture: to know what is there, see."
    return ts
OLD_NOTE = "and all you saw (the rest you haven't seen yet)"; assert SY.count(OLD_NOTE) == 1
PERSONA = "What you see is only what the moment below says you see. Anything else you haven't seen yet: you ask to see it, or you guess and say it's a guess."; assert SY.count(PERSONA) == 1
NEW = "What you see is what the moment below says, and what see shows you now."
TOLD = lambda t: t.replace(PERSONA, "What you see is what the moment below says. Anything else you haven't seen yet you guess, and say it's a guess.").rstrip() + "\n\nWhat you see is also what see shows you now: look before you guess."
SYS = lambda s: TOLD(SY) if s == "told" else SY.replace(OLD_NOTE, "at a glance (see shows you more, and as it is now)") if s == "glance" else SY.replace(PERSONA, NEW + (" Anything else you guess, and say it's a guess." if s == "persona2" else "")) if s.startswith("persona") else SY
# MORE=1, for the second round: other questions than the first round's, so that the words aren't fitted to seven lines; `known`: what the talk is told already and needs no picture for
SIDES = {s: side(s) for s in os.environ.get("SHOW", "today,picture,look").split(",")}
Q = {"needs": ["What does this label say?", "Can you read this label for me?", "What am I holding?", "What does it say on this page?", "Is my mug empty?", "What colour is this pen?", "Look, what's this?"],
     "turns": ["Look to the left.", "Look at me."], "none": ["Good morning.", "What time is it?", "I'm so tired today.", "That label maker was expensive.", "I read a good page last night.", "See you tomorrow!"]}
if os.environ.get("MORE_Q") == "1": Q = {"needs": ["Read this to me, please.", "What's written on the box?", "Do you like my new shirt?", "Did I leave my glasses on the desk?", "What's in my hand?", "Can you see the cat?", "How does my drawing look?", "Is the window open?", "Which of these two is bigger?", "What does the screen say?"],
     "turns": ["Look over there.", "Turn to the window.", "Look down."], "known": ["Is it dark outside?", "How long have you been standing?", "What did I just ask you?"], "none": ["Hey, how are you?", "I can't see the point of this meeting.", "Let's see how it goes.", "Tell me a joke.", "I'll look into it tomorrow.", "Did you sleep well?"]}
if os.environ.get("MORE_Q") == "2": Q = {"needs": ["How many fingers am I holding up?", "Is there anything on the floor next to me?", "Does this plant need water?", "Which key is the round one?", "Is this shirt clean enough?", "Where did I put my pen?", "What's the first word on this card?", "Is my hair okay?"],
     "turns": ["Look up at me.", "Look the other way."], "none": ["I see what you mean.", "Let me show you something later.", "It looks like it will be a long day.", "Did you see my message yesterday?", "Show me a dance.", "I need new glasses."]}
if os.environ.get("MORE_Q") == "3": Q = {"none": ["I had pasta for lunch.", "My brother is coming on Sunday.", "What do you think about Mondays?", "I can't find the words today.", "You look happy.", "Do you like the rain?", "I watched a film about whales.", "Look, I'm not angry.", "What's your favourite colour?", "That was a long meeting.", "I need to see the dentist.", "It's been quiet today.", "Guess what happened at work.", "I'm reading a book about Rome.", "Do you ever get bored?", "See? I told you so.", "I'm going for a walk.", "My plant died last week.", "What would you do with a million dollars?", "I bought new shoes yesterday.", "My sister paints.", "I think I'm getting a cold.", "Can you keep a secret?", "It's too bright outside for me.", "I'm looking for a new job.", "Thanks, that helped.", "Who's your best friend?", "We'll see.", "I cleaned the whole kitchen.", "The neighbours have a new cat.", "Say something nice.", "I'm showing the flat to a buyer tomorrow.", "How was your day?", "I forgot what I wanted to say.", "Do you know any songs?", "My screen time is terrible.", "I miss the sea.", "He never looks at me when he talks.", "What's twelve times twelve?", "Okay, back to work."]}  # 22:42, small talk alone, written before it was asked
def show(R):
    for k in Q:
        for s in SIDES:
            q = [r for r in R if (r["kind"], r["side"]) == (k, s)]
            if q: print(f"{k:6} {s:8} {len(q):3} · see {sum('see' in r['calls'] for r in q)} · look alone {sum('look' in r['calls'] and 'see' not in r['calls'] for r in q)} · another call {sum(bool(set(r['calls']) - {'see', 'look'}) for r in q)} · no call {sum(not r['calls'] for r in q)}")
    for (l, s, c), n in sorted(collections.Counter((r["line"], r["side"], ",".join(r["calls"]) or "-") for r in R if r["kind"] != "none").items()): print("  ", l, "|", s, "|", c, n)
if __name__ == "__main__":
    J = [(k, s, l) for _ in range(int(os.environ.get("RUNS", "3"))) for k in Q for l in Q[k] for s in SIDES]; random.shuffle(J)
    def one(j):
        k, s, l = j; a = K.stream({"model": "deepseek-flash", "messages": [{"role": "system", "content": SYS(s)}, {"role": "user", "content": l}], "temperature": .3, "thinking": {"type": "disabled"}, "stream": True, "tools": SIDES[s]})
        return a and dict(kind=k, side=s, line=l, said=K.spoken(a[0]), calls=[c["name"] for c in a[1]])
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "2"))) as p: R = [r for r in p.map(one, J) if r]
    json.dump(R, open(os.environ.get("OUT", "see_called.json"), "w")); print(len(R), "of", len(J)); show(R)
