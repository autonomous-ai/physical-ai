"""Two rows of the PM's page at once (8069114102, 2): "People talk to each other, and it stays out" and "You talk to it without its name, and it answers". The judge alone (pai-mind's for_me.md and the form of its `told`, at QHEAD), not the lamp.
`others`: twelve talks of two people, eight lines each, none for the lamp; every line is judged with the lines before it. `asked`: the same after one of them asked the lamp something first.
`alone`: one person says something to the lamp without its name, nothing said before. `goes on`: the same, going on with what they and the lamp just said. `amid`: after four lines of a talk of two, one of them asks the lamp something, without its name.
How it is told: `voices` (voices told apart, nobody seen; the build's own form when it can tell them), `seen` (the same with both in view), `somebody` (it can't tell the voices). A line the lamp takes in `others` stays in the list; the lamp says nothing between.
RUNS (1), AT_ONCE (1), SHOW, OUT. Written on 25 Dec at 21:58, before any run. Invented."""
import collections, json, os, random
import concurrent.futures as cf, pick16 as K, two_talk as T
TALKS = [["Did you lock the back door?", "I thought you did.", "I was carrying the bags.", "Then nobody did.", "Great. I'll go and look.", "Take the big key.", "Which one is the big key?", "The one with the red tag."],
 ["How was the dentist?", "Two hours for nothing.", "What do you mean, nothing?", "He looked and said come back in May.", "And he charged you?", "Of course he did.", "That's a joke.", "I'm looking for another one."],
 ["Mum wants to know about Easter.", "What about it?", "Whether we come on Friday or Saturday.", "Saturday, I work on Friday.", "She'll be disappointed.", "She always is.", "Be nice.", "I am nice. Tell her Saturday."],
 ["This printer hates me.", "What did you do to it?", "Nothing! I pressed print.", "Is there paper in it?", "Yes, there's paper in it.", "Turn it off and on.", "I did that twice.", "Then ask Vera, she fixed it last time."],
 ["Do we have any eggs left?", "Two, I think.", "That's not enough for the cake.", "Use yoghurt.", "In a cake?", "My aunt does it all the time.", "Your aunt also puts salt in coffee.", "And it's very good coffee."],
 ["The client moved the call again.", "To when?", "Tomorrow at nine.", "I have the kids at nine.", "Can Ben take it?", "Ben has never met them.", "Then I'll do it alone.", "Send me the notes after."],
 ["Is that a new jacket?", "No, I've had it for years.", "I've never seen it.", "You never look.", "It suits you.", "Now you're just being kind.", "Where did you get it?", "The market by the station."],
 ["You left the window open all night.", "It was so warm.", "The whole floor is wet.", "Did it rain?", "Look at it.", "Oh. I'll get a towel.", "Get two.", "Sorry about that."],
 ["Who ate my sandwich?", "Which sandwich?", "The one with my name on it.", "I thought that was from yesterday.", "So it was you.", "I'll buy you a new one.", "With extra cheese.", "Fine, with extra cheese."],
 ["My flight's at six in the morning.", "Why so early?", "It was half the price.", "Do you want me to drive you?", "Would you really?", "If you make the coffee.", "Deal. Four o'clock.", "Four? I take it back."],
 ["Did you finish the slides?", "Almost, two are missing.", "Which two?", "The numbers and the last one.", "I can do the numbers.", "They're in the shared folder.", "Under which name?", "Quarter three, final, final two."],
 ["The cat's been at the plant again.", "How do you know it was the cat?", "There's soil on her nose.", "She's so clever.", "She's not clever, she's a menace.", "Look at that face.", "Don't laugh, it teaches her.", "I'm not laughing."]]
FIRST = [("What's the capital of Norway?", "Oslo. It's right by the water!"), ("Turn your light a bit warmer.", "There, warmer."), ("Set a timer for five minutes.", "Five minutes, starting now."), ("Will it rain tonight?", "Yes, light rain after nine.")]
ALONE = ["What's the weather going to be tomorrow?", "Can you make it a bit brighter?", "How long do I boil an egg?", "Set a timer for ten minutes.", "I got the job!", "What's seventeen times twelve?", "Good morning.", "I'm so tired today.", "Tell me a joke.", "What day is it?", "Play some music.", "Can you dance?", "Is it going to rain?", "Remind me to call my sister at five.", "How do you spell necessary?", "What are you looking at?", "My plant didn't make it.", "Turn your light off, please.", "What's the tallest building in the world?", "I think I'm going to bed."]
GOES = [("What's the capital of Norway?", "Oslo. It's right by the water!", "And of Sweden?"), ("Set a timer for five minutes.", "Five minutes, starting now.", "Make it six."), ("Tell me a joke.", "Why did the lamp go to school? To get brighter!", "Another one."), ("Will it rain tonight?", "Yes, light rain after nine.", "And tomorrow?"), ("I went to the lake today.", "The lake! Did you swim?", "No, it was far too cold."), ("Turn your light down.", "There, lower.", "A bit more."), ("I'm baking bread.", "Ooh, bread. What kind?", "Just a simple one, with seeds."), ("How far is the moon?", "About 384,000 kilometres.", "How long would that take by car?"), ("What's a good name for a dog?", "Biscuit!", "That's a lovely name."), ("I had a bad day.", "Oh no. What happened?", "My boss shouted at me."), ("Play something quiet.", "Here's something soft.", "I like this one."), ("What's in the news?", "Somebody found an old ship under the ice.", "Really? Where?")]
AMID = ["Will it rain this afternoon?", "What's fifteen percent of eighty?", "Can you make it a bit brighter?", "What time is it now?", "How many grams are in an ounce?", "Set a timer for twenty minutes.", "What's the weather on Saturday?", "Turn the music down.", "How do you say thank you in Italian?", "When does the sun set today?", "Remind us at six to leave.", "What's the biggest lake in Europe?"]
VIEW = {"voices": "In view: nobody.\n", "somebody": "In view: nobody.\n", "seen": "In view: two people.\n"}
def text(side, before, who, line, now, one=False):
    view = VIEW[side].replace("two people", "one person") if one else VIEW[side]
    return view + "Said before, oldest first:\n" + ("".join(f"- {now - at} s ago, {w} said: \"{x}\"\n" for at, w, x in before) or "- nothing\n") + f"Just now, {who} said: \"{line}\""
def cases(side):
    v = lambda n: "somebody" if side == "somebody" else f"voice {'AB'[n % 2]}"
    for t, talk in enumerate(TALKS):
        for kind in ("others", "asked"):
            said, now = [], 0
            if kind == "asked": said = [(0, v(0), FIRST[t % 4][0]), (3, "you", FIRST[t % 4][1])]; now = 20
            for n, line in enumerate(talk): now += 4; yield kind, line, text(side, said, v(n), line, now), False; said = said + [(now, v(n), line)]
        said = [(4 * n, v(n), x) for n, x in enumerate(talk[:4])]; yield "amid", AMID[t], text(side, said, v(t), AMID[t], 18), True
    for line in ALONE: yield "alone", line, text(side, [], v(0), line, 4, True), True
    for a, b, line in GOES: yield "goes on", line, text(side, [(0, v(0), a), (3, "you", b)], v(0), line, 9, True), True
def one(j): side, kind, line, told, mine = j; a = T.judge(told); return dict(side=side, kind=kind, line=line, mine=mine, out=a, right=(a == "lamp") == mine)
def show(R):
    for s in SHOW:
        q = [r for r in R if r["side"] == s and r["out"] != "failed"]
        for name, ks in (("stays out", ("others", "asked")), ("answers", ("alone", "goes on", "amid"))):
            print(f"{s:9} {name:9} right {sum(r['right'] for r in q if r['kind'] in ks)} of {sum(r['kind'] in ks for r in q)} · " + " · ".join(f"{k} {sum(r['right'] for r in q if r['kind'] == k)} of {sum(r['kind'] == k for r in q)}" for k in ks))
    for (s, k, l, o), n in sorted(collections.Counter((r["side"], r["kind"], r["line"], r["out"]) for r in R if not r["right"]).items()): print("  ", s, "|", k, "|", l, "|", o, n)
SHOW = os.environ.get("SHOW", "voices,seen,somebody").split(",")
if __name__ == "__main__":
    J = [(s, *c) for _ in range(int(os.environ.get("RUNS", "1"))) for s in SHOW for c in cases(s)]
    if os.environ.get("DRY"): print(len(J)); print(J[13][3]); print("--"); print([j for j in J if j[1] == "amid"][0][3]); raise SystemExit
    if os.environ.get("SCORE"): show([r for f in os.environ["SCORE"].split(",") for r in json.load(open(f))]); raise SystemExit
    random.shuffle(J)
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as p:
        R = []
        for r in p.map(one, J):  # saved as it goes: a stop in the middle loses nothing
            R.append(r); json.dump(R, open(os.environ.get("OUT", "who_for.json"), "w"))
    json.dump(R, open(os.environ.get("OUT", "who_for.json"), "w")); print(len(R), "asked,", sum(r["out"] == "failed" for r in R), "failed"); show(R)
