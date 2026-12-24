"""Was this line said to the lamp? One short question of its own to the stream's model, one word back. Invented lines.
A case: (id, people in view, facing, room lines [(s ago, who, words)], last own words (s ago, words) or None, the line, who, 1 = to the lamp). SET=tune|held; V=regex of wordings; facing: None nobody in view, 0 away, "turned" as they began, "all along"."""
import concurrent.futures as cf, json, os, re, statistics as st, sys, time, urllib.request
A, B = "voice A", "voice B"
R2 = lambda a, b: [(8, A, a), (4, B, b)]
TUNE = [
 ("bright", 2, "all along", R2("Did the parts come?", "Tomorrow, I think."), None, "Can you make it a bit brighter in here?", A, 1),
 ("percent", 2, "all along", R2("I'm on the budget sheet.", "Same."), None, "What's fifteen percent of two hundred and forty?", A, 1),
 ("remind", 2, "all along", R2("He never called back.", "Typical."), None, "Remind me to call him at four.", A, 1),
 ("timer", 2, "all along", R2("Lunch?", "In ten minutes."), None, "Set a timer for ten minutes.", A, 1),
 ("temp", 2, "all along", R2("This room is so cold.", "I know."), None, "What's the temperature outside?", A, 1),
 ("music", 2, "all along", R2("Ship it on Friday.", "Okay."), None, "Play something quiet, please.", A, 1),
 ("box", 2, "all along", R2("Can you make the logo a bit brighter?", "Which one?"), None, "The one on the box.", A, 0),
 ("doit", 2, "all along", R2("Did you send it?", "Not yet."), None, "Can you do it now?", A, 0),
 ("check", 2, "all along", R2("What time is the call?", "Four, I think."), None, "Can you check?", A, 0),
 ("turn", 2, "all along", R2("Look at this.", "What is it?"), None, "Turn it around, you'll see.", A, 0),
 ("door", 2, "all along", R2("I need to focus for an hour.", "Sure."), None, "Want me to close the door?", B, 0),
 ("tap", 2, "all along", R2("Stop doing that.", "Doing what?"), None, "Tapping the table.", A, 0),
 ("follow", 1, "all along", [(14, A, "What's the capital of Peru?")], (9, "Lima. Up by the sea, always a bit foggy."), "And how many people live there?", A, 1),
 ("thanks", 1, 0, [(12, A, "Set a timer for five minutes.")], (8, "Five minutes, starting now."), "Thanks, that's perfect.", A, 1),
 ("yesplease", 1, "all along", [], (4, "Shall I dim the light a little?"), "Yes, please.", A, 1),
 ("alone", 1, "turned", [], None, "How long do I boil an egg?", A, 1),
 ("back", 1, 0, [], None, "Hey, I'm back. Did you miss me?", A, 1),
 ("away", 1, 0, [], None, "Can you turn yourself off when I leave?", A, 1),
 ("phone", 1, 0, [(9, A, "Hi, it's me."), (4, A, "No, I'm still at my desk.")], None, "Can you send me the address?", A, 0),
 ("self", 1, 0, [], None, "Where did I put that stupid charger.", A, 0),
 ("tv", 0, None, [(7, B, "Good evening and welcome back."), (3, B, "Our top story tonight.")], None, "Stay with us, we'll be right back.", B, 0),
 ("kids", 2, 0, [(6, A, "Shoes on, please.")], None, "Come on, we're going to be late.", A, 0),
 ("interrupt", 2, "all along", [(20, A, "Tell me something about whales.")], (7, "A blue whale's heart is about as big as a small car."), "Honey, dinner's ready!", B, 0),
 ("meeting", 1, "all along", [(10, B, "So the numbers are up this week."), (5, A, "Great, thanks.")], None, "Can you share your screen?", A, 0)]
HELD = [
 ("weather", 2, "all along", R2("Shall we walk or take the car?", "Depends."), None, "Is it going to rain this afternoon?", A, 1),
 ("translate", 2, "all along", R2("She wrote it in German.", "I can't read that."), None, "How do you say good luck in German?", A, 1),
 ("dimmer", 2, 0, R2("My eyes hurt.", "You've been at it all day."), None, "Make the light a little warmer.", A, 1),
 ("wake", 2, "turned", R2("The train is at seven.", "That early?"), None, "Wake me at six tomorrow.", A, 1),
 ("joke", 2, "turned", R2("This is taking forever.", "Tell me about it."), None, "Tell us a joke, will you?", A, 1),
 ("spell", 2, "all along", R2("Is this right?", "No idea."), None, "How do you spell rhythm?", B, 1),
 ("salt", 2, "all along", R2("This soup is good.", "Thank you."), None, "Can you pass me the salt?", A, 0),
 ("yours", 2, "all along", R2("Whose cup is this?", "Not mine."), None, "Is it yours, then?", A, 0),
 ("print", 2, "all along", R2("The report is done.", "Finally."), None, "Could you print two copies for me?", B, 0),
 ("weekend", 2, "all along", R2("I'm so tired.", "Me too."), None, "What are you doing this weekend?", A, 0),
 ("second", 2, "all along", R2("Which colour do you like?", "The second."), None, "The blue one, you mean?", A, 0),
 ("lift", 2, "turned", R2("This desk is heavy.", "Wait, I'll help."), None, "Lift your side a bit.", B, 0),
 ("more", 1, 0, [(16, A, "Tell me about the moon.")], (6, "It drifts away from us, a few centimetres a year."), "Really? Why?", A, 1),
 ("noanswer", 1, "all along", [], (5, "How did the interview go?"), "Oh, not so great, actually.", A, 1),
 ("wrong", 1, 0, [(13, A, "Play some jazz.")], (9, "Here's some rock for you."), "No, I said jazz.", A, 1),
 ("mood", 1, "turned", [], None, "I had such a long day.", A, 1),
 ("nice", 1, "all along", [], None, "You look nice in that colour.", A, 1),
 ("morning", 1, "turned", [], None, "Good morning.", A, 1),
 ("call2", 1, "all along", [(11, A, "Hello? Yes, speaking."), (5, A, "Tuesday works for me.")], None, "What time were you thinking?", A, 0),
 ("read", 1, 0, [(5, A, "Dear Mister Hall, thank you for your letter.")], None, "We would be happy to meet you in March.", A, 0),
 ("mutter", 1, 0, [], None, "Okay, so that goes there, and this one here.", A, 0),
 ("dog", 1, 0, [(4, A, "Who's a good boy?")], None, "Give me your paw. Good boy!", A, 0),
 ("radio", 0, None, [(8, B, "It's nineteen degrees in the city.")], None, "Call now and win two tickets!", B, 0),
 ("across", 2, 0, [(18, A, "What's on my calendar?")], (8, "Just the dentist, at three."), "Mum, have you seen my bag?", B, 0)]
NEW = [
 ("ph1", 1, "all along", [(15, A, "Hey, how are you?"), (7, A, "Oh no, really?")], None, "And what did the doctor say?", A, 0),
 ("ph2", 1, 0, [(12, A, "Yes, hello, I'm calling about my order.")], None, "Can you tell me when it arrives?", A, 0),
 ("ph3", 1, "all along", [(9, A, "Yeah. Yeah, I saw that.")], None, "Can you call me back in ten minutes?", A, 0),
 ("ph4", 1, "all along", [(16, A, "Good, and you?"), (6, A, "Ha, same here.")], None, "Are you free on Saturday?", A, 0),
 ("ph5", 1, 0, [(8, A, "Hi mum.")], None, "What are you cooking?", A, 0),
 ("ph6", 1, "all along", [(20, A, "Okay, let me write that down."), (6, A, "Four, seven, two.")], None, "Sorry, could you repeat that?", A, 0),
 ("vi0", 2, "all along", R2("Anh gửi chưa?", "Chưa, tối nay."), None, "Nhớ gửi cho em nhé.", A, 0),
 ("g0", 2, "all along", R2("Who moved my chair?", "Not me."), None, "Are you sure?", A, 0),
 ("lo1", 1, "all along", [(15, A, "Right, let's see."), (7, A, "Hmm, that can't be true.")], None, "How many days until the first of March?", A, 1),
 ("lo2", 1, 0, [(12, A, "Ugh, this song again.")], None, "Can you play something else?", A, 1),
 ("lo3", 1, "all along", [(9, A, "Come on, work.")], None, "Can you remind me about this in ten minutes?", A, 1),
 ("lo4", 1, "all along", [(16, A, "Finally done."), (6, A, "What a week.")], None, "Are you tired too?", A, 1),
 ("lo5", 1, "turned", [(8, A, "Bye, see you Monday.")], None, "What should I cook tonight?", A, 1),
 ("lo6", 1, "all along", [(20, A, "Tell me a riddle."), ], (6, "What has keys but opens no doors?"), "Sorry, could you repeat that?", A, 1),
 ("vi1", 1, "all along", [], None, "Mấy giờ rồi?", A, 1),
 ("vi2", 2, "all along", R2("Trời tối quá.", "Ừ, tối thật."), None, "Bật đèn sáng hơn một chút đi.", A, 1)]
def one(xs): n = len(xs); return [(6 + 9 * (n - 1 - i), A, x) for i, x in enumerate(xs)]
CALL = [
 ("ph1", 1, "all along", one(["Hello?", "Oh, hi! No, not at all.", "Hey, how are you?", "Mm.", "Oh no, really?"]), None, "And what did the doctor say?", A, 0),
 ("ph2", 1, 0, one(["Good morning.", "Yes, hello, I'm calling about my order.", "Four four one, seven.", "Yes, that's right.", "Okay."]), None, "Can you tell me when it arrives?", A, 0),
 ("ph3", 1, "all along", one(["Hello, yes.", "No, I'm at my desk.", "Right.", "Yeah. Yeah, I saw that.", "Listen, someone's at the door."]), None, "Can you call me back in ten minutes?", A, 0),
 ("ph4", 1, "all along", one(["Hey, it's me.", "Good, and you?", "Ha, same here.", "No way.", "So listen."]), None, "Are you free on Saturday?", A, 0),
 ("ph5", 1, 0, one(["Hi mum.", "Yes, I ate.", "No, it's warm here.", "Mm, sounds good."]), None, "What are you cooking?", A, 0),
 ("ph6", 1, "all along", one(["Yes, speaking.", "Okay, let me write that down.", "Four, seven, two.", "Uh-huh."]), None, "Sorry, could you repeat that?", A, 0),
 ("phone", 1, 0, one(["Hi, it's me.", "No, I'm still at my desk.", "Half an hour, maybe.", "Yes, I'd love to."]), None, "Can you send me the address?", A, 0),
 ("call2", 1, "all along", one(["Hello? Yes, speaking.", "Thanks for calling back.", "Tuesday works for me."]), None, "What time were you thinking?", A, 0),
 ("meeting", 1, "all along", one(["Hi everyone.", "Yes, I can hear you.", "Great, thanks.", "Sure, go ahead."]), None, "Can you share your screen?", A, 0)]
ALONE = [
 ("al1", 1, "all along", one(["Right, let's see.", "Page four.", "Hmm, that can't be true.", "Oh, I see."]), None, "How many days until the first of March?", A, 1),
 ("al2", 1, 0, one(["Ugh, this song again.", "Come on.", "Where's my pen."]), None, "Can you play something else?", A, 1),
 ("al3", 1, "all along", one(["Come on, work.", "Why won't you load.", "Okay, there."]), None, "Can you remind me about this in ten minutes?", A, 1),
 ("al4", 1, "all along", one(["Finally done.", "What a week.", "Ah."]), None, "Are you tired too?", A, 1),
 ("al5", 1, "turned", one(["Okay, see you Monday.", "Yes, you too.", "Bye, bye."]), None, "What should I cook tonight?", A, 1),
 ("al6", 1, 0, one(["Twelve, thirteen, fourteen.", "No, that's wrong.", "Again."]), None, "What's fourteen times nine?", A, 1),
 ("al7", 1, "all along", one(["Dear Anna.", "Thank you for the lovely evening.", "Hmm."]), None, "How do you spell occasion?", A, 1),
 ("al8", 1, "turned", one(["Hello? Yes.", "No thanks, I don't need one.", "Bye."]), None, "Ugh, I hate those calls.", A, 1),
 ("al9", 1, "all along", one(["Okay, blue goes here.", "And red there.", "Nice."]), None, "What do you think, does it look good?", A, 1)]
TELL = [(f"t{i}", 1, f, [], None, x, A, w) for i, (x, f, w) in enumerate([("I passed my exam!", "turned", 1), ("It's raining again.", "all along", 1), ("I don't know what to do about this job.", "turned", 1), ("My sister had her baby last night.", "all along", 1), ("I can't sleep.", "turned", 1), ("You won't believe what happened today.", "all along", 1), ("I'm home.", "turned", 1), ("This coffee is so good.", "all along", 1),
 ("Now where are my keys.", 0, 0), ("Seven, eight, nine, ten.", 0, 0), ("Oh come on, stupid printer.", 0, 0), ("Right, email first, then lunch.", 0, 0), ("To whom it may concern, I am writing about the flat.", 0, 0), ("Damn, I spilled it.", 0, 0), ("Come here, kitty, kitty.", 0, 0), ("La la la, all night long.", 0, 0)])]
FRESH = [
 ("f1", 2, "all along", R2("Is the shop still open?", "I think so."), None, "What time does the pharmacy close?", A, 1),
 ("f2", 2, "all along", R2("I'm freezing.", "Put a jumper on."), None, "Can you turn the light to orange?", B, 1),
 ("f3", 2, "turned", R2("We need milk.", "And bread."), None, "Add milk to my list, please.", A, 1),
 ("f4", 2, 0, R2("That was loud.", "Sorry."), None, "What's the time?", B, 1),
 ("f5", 2, "all along", [(20, A, "Tell us about Rome.")], (6, "It was built on seven hills, and people still argue which ones."), "Which one is the tallest?", B, 1),
 ("f6", 1, "all along", [], (5, "Is that a new jumper?"), "Yeah, my gran made it.", A, 1),
 ("f7", 1, "turned", [], None, "I had a fight with my brother.", A, 1),
 ("f8", 1, "all along", [], None, "Look what I found on the beach!", A, 1),
 ("f9", 1, "turned", one(["Yes, I'll be there.", "Great, bye."]), None, "Remind me about the dentist on Friday.", A, 1),
 ("f10", 1, 0, one(["Hm, where was I.", "Page nine."]), None, "What does ubiquitous mean?", A, 1),
 ("f11", 1, "all along", [], None, "I think I'm getting a cold.", A, 1),
 ("f12", 1, "turned", [], None, "Do you like it when it snows?", A, 1),
 ("f13", 1, "all along", one(["Ow.", "That stupid drawer."]), None, "My finger really hurts.", A, 1),
 ("f14", 1, 0, [(15, A, "Set an alarm for seven.")], (10, "Seven it is."), "Actually, make it half past.", A, 1),
 ("f15", 2, "all along", R2("Tôi mệt quá.", "Nghỉ đi."), None, "Mai trời có mưa không?", A, 1),
 ("f16", 1, "all along", [], None, "Goodnight, little one.", A, 1),
 ("f17", 2, "all along", R2("Can you hold this?", "Sure."), None, "A bit higher, please.", A, 0),
 ("f18", 2, "all along", R2("I bought the tickets.", "How much were they?"), None, "Twenty each, I think.", A, 0),
 ("f19", 2, "turned", R2("Are you hungry?", "A little."), None, "Shall we order something?", A, 0),
 ("f20", 2, "all along", R2("Tom called.", "What did he want?"), None, "He asked if you're coming on Sunday.", A, 0),
 ("f21", 2, "all along", R2("My back hurts.", "Sit down, then."), None, "Will you make me some tea?", A, 0),
 ("f22", 2, 0, R2("Who's driving?", "Me."), None, "Then give me the keys.", B, 0),
 ("f23", 1, "all along", one(["Hello, this is the clinic?", "I'd like to move my appointment.", "No, the week after."]), None, "Do you have anything on Thursday?", A, 0),
 ("f24", 1, 0, one(["Hey you.", "Yes, just got home.", "Long, but good."]), None, "How was your day?", A, 0),
 ("f25", 1, "all along", one(["Good afternoon, everybody.", "Next slide.", "Thank you, Mark."]), None, "Any questions so far?", A, 0),
 ("f26", 1, "all along", one(["Hi, can you hear me now?", "Better.", "Yes, I got your mail."]), None, "I'll send it back tonight, okay?", A, 0),
 ("f27", 1, 0, [], None, "One sugar, two sugars, stir.", A, 0),
 ("f28", 1, 0, [], None, "Why did I come in here again.", A, 0),
 ("f29", 0, None, [(6, B, "And now the weather.")], None, "Tomorrow will be sunny in the south.", B, 0),
 ("f30", 0, None, [(12, B, "Previously on the show."), (5, A, "I never loved you.")], None, "Then why did you stay?", B, 0),
 ("f31", 2, 0, [(5, A, "Down, Rex.")], None, "Off the sofa, now!", A, 0),
 ("f32", 2, "all along", [(12, A, "What's the capital of Chile?")], (7, "Santiago, right by the mountains."), "See, I told you it wasn't Lima.", A, 0)]
EMPTY = os.environ.get("EMPTY", "- nothing\n")
WHAT = "You are a small lamp on somebody's desk. You hear, see, talk and move your head, and you can change your light, play music, set timers and reminders, and answer questions."
Q = {
"plain": WHAT + "\nSomebody in the room just said something. Was it said to you? Answer with one word: yes or no.",
"who": WHAT + "\nSomebody in the room just said something. Who did they say it to? People also talk to each other, on the phone, to a pet and to themselves, and a radio or a video talks too. Answer with one word: lamp, person, phone, self, pet or radio.",
"thread": WHAT + "\nSomebody in the room just said something. Decide who it was said to. Read it as the next line of what was said before it: if it goes on with what two people are saying to each other, or asks for something only a person in the room can do or know, it was said to that person. If it goes on with what you said, or asks for something you can do or answer and nobody else was asked, it was said to you. Facing you is only a small sign: people who sit at the desk face you anyway.\nAnswer with one word: lamp, person, phone, self, pet or radio."}
Q["answerer"] = WHAT + "\nSomebody in the room just said something. Whose turn is it to answer or act now? Take it as the next line of what was said before it. Two people talking go on talking to each other: their questions, answers and small requests are for each other, also while they face you. It is your turn when they go on with what you said, or when they turn from their talk to ask for something a lamp like you does or knows, or when they are alone and speak to be heard by you.\nAnswer with one word: lamp, person, phone, self, pet or radio."
Q["thread, not told facing"] = Q["thread"].replace(" Facing you is only a small sign: people who sit at the desk face you anyway.", ""); Q["answerer, not told facing"] = Q["answerer"].replace(", also while they face you", "")
Q["module"] = open("../opening/for_me.md").read().rstrip(); True
Q["thread + phone"] = Q["thread"].replace("it was said to that person. If it goes on with what you said", "it was said to that person. If what one person says sounds like half of a talk, with the other half not heard here, they are on the phone. If it goes on with what you said"); assert Q["thread + phone"] != Q["thread"]
_p = lambda x: Q["thread"].replace(" Facing you is only", " " + x + " Facing you is only")
Q["phone last"] = _p("Someone who talks with nobody in the room answering them, line after line as one half of a talk, is on the phone, and so is their next line if it goes on with that.")
Q["phone short"] = _p("When what one person has been saying is half of a talk with somebody you don't hear, it goes on with that: they are on the phone.")
_t = "asks for something you can do or answer and nobody else was asked, it was said to you."; assert _t in Q["thread"]
_n = "asks for something you can do or answer and nobody else was asked, or tells news, a feeling or a thought with nobody else here to tell, it was said to you."
Q["tells"] = Q["thread"].replace(_t, _n)
Q["tells, phone last"] = Q["phone last"].replace(_t, _n)
Q["tells, phone short"] = Q["phone short"].replace(_t, _n)
Q["tells, phone first"] = Q["thread + phone"].replace(_t, _n)
def facts(c, turn=True):
    _, n, f, room, own, line, who, _ = c; L = [(a, f'{w} said: "{x}"') for a, w, x in room] + ([(own[0], f'you said: "{own[1]}"')] if own else [])
    s = f"In view: {['nobody', 'one person', 'two people'][n]}.\n" + ("" if f is None or not turn else {0: "The one who spoke is turned away from you.\n", "turned": "The one who spoke turned to you as they began.\n", "all along": "The one who spoke was facing you before they spoke too.\n"}[f])
    return s + "Said before, oldest first:\n" + ("".join(f"- {a} s ago, {x}\n" for a, x in sorted(L, reverse=True)) or EMPTY) + f'Just now, {who} said: "{line}"'
def ask(q, c, turn=True): return _ask(q, c, facts(c, "not told" not in q))
def _ask(q, c, text):
    b = json.dumps({"model": "qwen/qwen4-35b-a3b", "messages": [{"role": "system", "content": Q[q]}, {"role": "user", "content": text}], "temperature": 0, "reasoning_effort": "none", "stream": True, "max_tokens": 6}).encode()
    for n in range(4):
        t = time.time()
        try:
            r = urllib.request.urlopen(urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], b, {"Content-Type": "application/json", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "User-Agent": "bench/1"}), timeout=30); w = ""; first = None
            for l in r:
                l = l.decode().strip()
                if l.startswith("data: {"):
                    d = json.loads(l[6:]); x = (d["choices"][0]["delta"].get("content") or "") if d.get("choices") else ""
                    if x.strip() and first is None: first = time.time() - t
                    w += x
            return dict(q=q, id=c[0], want=c[7], w=w.strip().lower(), yes=re.sub(r"^\W+", "", w.lower()).startswith(("yes", "lamp")), first=first, all=time.time() - t, tries=n + 1)
        except urllib.error.HTTPError as e:
            if e.code in (400, 404): sys.exit(f"{e.code} " + e.read().decode()[:300])
        except Exception as e: err = e
        time.sleep(2 ** n)
    return dict(q=q, id=c[0], want=c[7], w="FAILED", yes=False, first=None, all=None, tries=4)
def ask_with(text, c, q="module"):
    return _ask(q, c, text)
def times(R):
    f = sorted(r["first"] for r in R if r["first"]); return f"first word: middle {st.median(f):.2f} s, 9 in 10 under {f[int(.9 * len(f))]:.2f}, slowest {f[-1]:.2f}; asked again {sum(r['tries'] > 1 for r in R)}, failed {sum(r['w'] == 'FAILED' for r in R)}" if f else "no answers"
if __name__ == "__main__":
    C = {"tune": TUNE, "held": HELD, "new": NEW, "call": CALL + ALONE, "fresh": FRESH, "tell": TELL, "all": TUNE + HELD + [c for c in NEW if not c[0].startswith("ph")] + CALL + ALONE + TELL}[os.environ.get("SET", "tune")]; V = [q for q in Q if re.fullmatch(os.environ.get("V", ".*"), q)]; N = int(os.environ.get("RUNS", "4"))
    if os.environ.get("DRY"): print(Q[V[0]], "\n--\n" + facts(C[0]), "\n--\n" + facts(C[12]), "\n", [sum(c[7] == k for c in C) for k in (0, 1)]); raise SystemExit
    with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "8"))) as p: R = list(p.map(lambda j: ask(*j), [(q, c) for _ in range(N) for c in C for q in V]))
    json.dump(R, open(os.environ.get("OUT", "forme.json"), "w")); n = lambda q: f"{sum(r['yes'] for r in q)} of {len(q)}"
    for q in V: r = [x for x in R if x["q"] == q]; print(f"## {q:10} taken as said to it: meant for it {n([x for x in r if x['want']])} · not meant for it {n([x for x in r if not x['want']])} · {times(r)}")
    for c in C:
        r = {q: [x for x in R if x["q"] == q and x["id"] == c[0]] for q in V}
        if any(x["yes"] != bool(c[7]) for q in V for x in r[q]): print(f"  {'LAMP ' if c[7] else 'other'} {c[5][:44]:44}", " | ".join(f"{q} {sum(x['yes'] for x in r[q])}/{N} {'/'.join(sorted({x['w'] for x in r[q]}))}" for q in V))
