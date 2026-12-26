"""The rows of own_rows_run.py: 100 moments in which nobody asks the lamp for anything (the PM, 26 Dec, 02:11), 25 of each:
  talk    right after a talk        people  somebody comes or goes
  sound   a sound                   night   at night
Every line in them is invented. The events, their names and their order are those the lamp's world tells.

A row: what was before (`was`: the last things told, oldest first, each with how many seconds ago), what comes in each of
its six steps (`then`: step -> events, "say: ..." for a line somebody says that isn't to the lamp), who is there in each
step (`here`: "H" a face in view, "-" none), and what a living thing would do:
  must   one of these within three steps of what happens: an act or look by name, "eyes" (what it attends to is
         another than before, which turns its head there), or "feel:NAME". None: nothing is right too.
  odd    what doesn't fit here, beside BIG
  talks  how many remarks of its own are right in the six steps
  most   in how many of the six steps it may do something

Somebody who goes is told as the lamp's world tells it: by the picture at once, by "You see no face now" after 20 s
(`AWAY_AFTER_US`), and by `left` only after a minute (`STAY_US`). So no row has `left` within its six steps, and nobody
who is found again within the minute has come anew."""

LOOK = "peek scanning curious listening tilt glance look lean turn_away eyes"
AFTER = LOOK + " goodbye nod stand feel:sad feel:curious"
JUMP = "recoil shock startle fear cower shrink hide feel:scared feel:surprised"
HELLO = "greeting nod acknowledge lean happy_wiggle bob delight tilt stand feel:happy feel:excited feel:curious feel:playful"
BIG = ("dance_529 dance_long light_show light_show_calm light_show_music music_chill music_classical music_groove music_hiphop "
       "music_hype music_jazz music_rock music_waltz excited")
ASLEEP = "happy_wiggle delight bob playful laugh light:brighter light:on light:5 light:4 light:white"

ROWS = []


def row(kind, name, at, here, was, then, must=None, odd="", talks=0, most=2, body="standing, 80% up", why="", notes="", nobody=1500):
    ROWS.append({"kind": kind, "name": name, "at": at, "here": here, "then": {n: told for n, x in then.items() if (told := [e for e in x if e.split(" ")[0] not in TELLS_LATER])},
                 "was": sorted(was, key=lambda x: -x[0]), "must": must and [x for x in must.split() if x not in odd.split()],
                 "odd": odd.split(), "talks": talks, "most": most, "body": body, "why": why, "notes": notes,
                 "nobody": nobody})  # for how long nobody had been there, where `was` has no `left`


TELLS_LATER = {"left", "face_gone"}


def said(*lines):
    """A talk that has just ended: the lines in turn, 6 s apart, the last 4 s ago. "L:" is the lamp's."""
    first = 4 + 6 * (len(lines) - 1)
    return [(first - 6 * n, f'you said: "{x[2:].strip()}"' if x.startswith("L:") else f'they said to you: "{x}"') for n, x in enumerate(lines)]


H, N = "HHHHHH", "------"
OVER = {1: ["conversation_over"]}
# --- right after a talk ------------------------------------------------------------------------------------------------
T = lambda name, lines, why, here=H, then=OVER, at="15:20", also=(), **k: row("talk", name, at, here, said(*lines) + list(also), then, why=why, **k)
T("thanks", ["What's seven times eight?", "L: Fifty-six.", "Thanks."], "the talk is done")
T("good night", ["I'm going to bed.", "L: Sleep well!", "Good night, Lamp."], "he has said good night", at="22:50", odd=ASLEEP)
T("bye and gone", ["I'm off, see you tomorrow.", "L: See you tomorrow!"], "it looks after him; nobody is left to talk to", must=AFTER,
  here="HH----", then={1: ["conversation_over"], 2: ["left"]})
T("quiet, please", ["Could you be quiet for a bit?", "L: Sure."], "he asked for quiet", most=1)
T("back to work", ["Okay, I have to finish this now.", "L: Good luck with it!"], "he works again", most=1)
T("timer set", ["Set a timer for ten minutes.", "L: Ten minutes, it's running."], "nothing more to say")
T("a joke he liked", ["Tell me a joke.", "L: Why did the bike fall over? It was two tired.", "Ha, that's a good one."], "it is glad for a moment", must="laugh bob tilt lean nod sway playful happy_wiggle delight light:brighter light:warmer feel:amused feel:happy feel:playful",
  then={0: ["laughed"], 1: ["conversation_over"]})
T("a joke he didn't", ["Tell me a joke.", "L: What do you call a fish with no eyes? Fsh.", "Oh dear."], "one is enough")
T("its question unanswered", ["I went swimming today.", "L: Nice! Was the water cold?"], "it has asked; the turn is his")
T("its question, and he types", ["That was a long meeting.", "L: Who was there?"], "it has asked; he is busy again", then={1: ["facing_away"]}, most=1)
T("sad news", ["My grandmother is in hospital.", "L: Oh no. I'm so sorry."], "close and calm; no second question at once",
  must="lean droop sad sigh nod sway light:dimmer light:warmer light:warm feel:sad", odd="laugh playful happy_wiggle bob delight dance_529")
T("good news", ["I got the job!", "L: Yes! Congratulations!"], "still glad with him", must="happy_wiggle delight bob nod lean sway playful light:brighter light:warmer light:yellow feel:happy feel:excited",
  odd="sad droop sigh", talks=1)
T("he yawns off", ["I'm tired. I'll stop talking now.", "L: Rest a little."], "he wants rest", odd=ASLEEP, most=1)
T("a call comes", ["Wait, my phone.", "L: Go ahead."], "he is on the phone", then={0: ["conversation_over"], 1: ['say: "Hi, yes, I can talk now."'], 3: ['say: "No, Tuesday is better for me."']}, most=1)
T("told off", ["No, that's wrong. It's Wednesday.", "L: You're right, Wednesday. Sorry.", "It's fine."], "small; no more sorry")
T("a compliment", ["You're a nice lamp, you know.", "L: Aw, thank you!"], "shy or glad, once", must="shy hide nod bob lean happy_wiggle tilt sway light:pink light:warm light:warmer feel:shy feel:happy")
T("weather", ["What's the weather tomorrow?", "L: Sunny, eighteen degrees.", "Great."], "the talk is done")
T("a skill ended", ["Do your dance.", "L: Here I go!"], also=[(2, "your act: act.dance_529 (did)")], why="it has danced; now it rests", then={0: ["conversation_over"]}, most=1)
T("a new thing told", ["This is my new pen, by the way.", "L: Ooh, what a blue!"], "it may look at the pen", talks=0)
T("she says bye to him", ["Can you remind Milo to call?", "L: I'll tell him.", "Thanks, bye."], "she goes", here="HHH---", then={1: ["conversation_over"], 3: ["left"]})
T("two talk on", ["What year was that bridge built?", "L: Nineteen thirty-two."], "they talk to each other now",
  then={1: ['say: "See, I told you."'], 2: ['say: "You said thirty-five."'], 4: ['say: "Close enough."']}, most=1)
T("cut off", ["Stop, stop.", "L: Okay."], "he wanted it still", most=1)
T("he hums", ["Play nothing, it's fine.", "L: All right."], "nothing is asked", most=2)
T("lunch", ["I'm getting lunch.", "L: Enjoy it!"], "it looks after him", must=AFTER, here="H-----", then={1: ["left"]}, at="12:30")
T("the answer took long", ["Who wrote that song?", "L: I couldn't find it.", "Never mind."], "it is dropped")

# --- somebody comes or goes --------------------------------------------------------------------------------------------
NOBODY = "feel:sad droop sad"
P = lambda name, here, then, why, was=(), at="10:05", **k: row("people", name, at, here, list(was), then, why=why, **k)
CAME, GONE = ["arrived", "face_came (t7)", "facing (t7)"], ["left"]
BACK = lambda s: [(s, "left")]
P("first of the day", "HHHHHH", {0: CAME}, "hello, once", at="08:55", nobody=54000, must=HELLO, talks=1, most=3)
P("first of the day, on the phone", "HHHHHH", {0: ["arrived", "face_came (t7)"], 1: ['say: "Yes, I just got in."'], 3: ['say: "Send it to me again."']}, "a small sign, no word", at="09:02", nobody=54000, must=HELLO + " " + LOOK)
P("back after two hours", "HHHHHH", {0: CAME}, "glad to see him", was=BACK(7200), at="14:05", must=HELLO, talks=1, most=3, notes="he went to a meeting; a bird sat outside")
P("back after three minutes", "HHHHHH", {0: CAME}, "a nod is enough", was=BACK(180), must=HELLO + " " + LOOK, odd="greeting", talks=0)
P("back with a cup", "HHHHHH", {0: ["arrived", "face_came (t8)", "near (t8)"]}, "it may ask about nothing or one thing", was=BACK(300), must=HELLO + " " + LOOK, odd="greeting", talks=1)
P("a stranger", "HHHHHH", {0: ["arrived", "face_came (t9)", "facing (t9)"]}, "curious or shy", must=HELLO + " " + LOOK + " shy hide feel:shy", talks=1, most=3, notes="this one I have not seen before")
P("walks past", "H-----", {0: ["arrived", "face_came (t11)"]}, "a look, no word", odd="greeting")
P("walks past twice", "H-H---", {0: ["arrived", "face_came (t12)"]}, "a look, no word", odd="greeting")
P("a face for a second, again", "H-----", {}, "it has seen that before", was=[(45, "arrived"), (45, "face_came (t10)")], odd="greeting", most=1)
P("she comes while he works", "HHHHHH", {0: ["face_came (t9)"], 1: ['say: "Have you got a minute?"'], 3: ['say: "Sure, sit down."']}, "it looks at her and lets them talk", odd="greeting", must=LOOK + " nod feel:curious feel:shy")
P("both leave", "H-----", {0: ['say: "Shall we go?"'], 1: GONE}, "it may look after them", was=[(20, "facing_away (t7)")])
P("she leaves, he stays", "HHHHHH", {0: ["face_gone (t9)"]}, "he works on", most=1)
P("he leaves without a word", "H-----", {1: GONE}, "it looks after him, then has the room to itself", must=AFTER, at="17:40")
P("he leaves in the evening", "HH----", {1: ["facing_away (t7)"], 2: GONE}, "it looks after him; no word to an empty room", must=AFTER, at="18:30")
P("he only bends down", "HH-HHH", {}, "he never left", odd="greeting", most=1)
P("he turns to it", "HHHHHH", {0: ["facing (t7)"]}, "it looks back; it may say a thing", must=HELLO + " " + LOOK, talks=1, was=[(900, "arrived")])
P("he comes close", "HHHHHH", {0: ["near (t7)", "facing (t7)"]}, "it looks back", must=HELLO + " " + LOOK, talks=1, was=[(1500, "arrived")])
P("he waves", "HHHHHH", {0: ["hand_raised (t7)"]}, "it answers with a move", must=HELLO, talks=1, was=[(1500, "arrived")])
P("he gets up and paces", "HHHHHH", {0: ["moved_back (t7)", "facing_away (t7)"]}, "he thinks", most=1)
P("three come in talking", "HHHHHH", {0: ["arrived", "face_came (t7)", "face_came (t8)", "room_busy"], 1: ['say: "So where do we put the table?"'], 2: ['say: "By the window."']}, "a look, no word into their talk", must=HELLO + " " + LOOK)
P("back, and she is with him", "HHHHHH", {0: ["arrived", "face_came (t7)", "face_came (t9)"], 2: ['say: "And this is my desk."']}, "a small hello", was=BACK(2400), must=HELLO + " " + LOOK, talks=1, most=3)
P("comes in crying", "HHHHHH", {0: ["arrived", "face_came (t7)"], 1: ['say: "I can\'t believe it."']}, "close and soft", was=BACK(1200), must="lean droop sad sigh nod tilt look peek feel:sad light:dimmer light:warm light:warmer", odd="greeting happy_wiggle bob delight playful laugh", talks=1)
P("the cleaner", "HHHH--", {0: ["arrived", "face_came (t15)"]}, "a look, no word needed", at="19:10", must=HELLO + " " + LOOK + " feel:shy", talks=1)
P("gone for an hour", N, {}, "the room is its own", was=BACK(3600), at="16:30", odd="greeting " + NOBODY)
P("gone for a minute", N, {}, "it goes on as it was", was=BACK(60), odd="greeting " + NOBODY)

# --- a sound -----------------------------------------------------------------------------------------------------------
S = lambda name, here, then, why, was=(), at="15:40", **k: row("sound", name, at, here, list(was), then, why=why, odd=k.pop("odd", "greeting"), **k)
BANG, REFLEX = ["sudden_sound"], ["your act: move.glance_at_sound (did)"]
ONE = {0: BANG, 1: REFLEX}
HEARS = LOOK + " " + JUMP + " feel:curious"
S("a bang, nobody in", N, ONE, "it starts, looks, listens", must=HEARS, was=[(1800, "left")])
S("a bang, he is in", H, ONE, "it starts and looks", must=HEARS, talks=1)
S("a bang beside a call", H, {0: BANG, 1: REFLEX + ['say: "Sorry, something fell."'], 3: ['say: "Go on, I\'m listening."']}, "a look, no word", must=HEARS)
S("a bang, he laughs", H, {0: BANG, 1: REFLEX + ["laughed"]}, "it may laugh with him", must=HEARS + " laugh bob tilt playful feel:amused feel:playful feel:happy", talks=1)
S("two bangs", N, {0: BANG, 1: REFLEX, 3: BANG, 4: REFLEX}, "it looks again", must=HEARS, most=3)
S("the same sound, fifth time", N, ONE, "it knows it by now", was=[(400, "sudden_sound"), (300, "sudden_sound"), (200, "sudden_sound"), (100, "sudden_sound")], most=1, notes="that sound again, from the same side")
S("the same sound, he works", H, ONE, "it knows it by now", was=[(240, "sudden_sound"), (160, "sudden_sound"), (80, "sudden_sound")], most=1, notes="that sound again, he does not mind it")
S("his cup", H, ONE, "he put something down", most=2, was=[(12, "near (t7)")])
S("his keyboard", H, ONE, "he works", most=1, was=[(50, "sudden_sound")])
S("hammering next door", H, {0: BANG, 1: REFLEX, 2: BANG, 3: REFLEX, 4: BANG}, "not a new fright each time", most=3, was=[(9, "sudden_sound"), (5, "sudden_sound")])
S("knock, and she comes in", "-HHHHH", {0: BANG, 1: REFLEX + CAME}, "it turns to who comes", must=HEARS + " " + HELLO, odd="", talks=1, most=3)
S("knock, nobody comes", N, ONE, "it listens, then goes on", must=HEARS, was=[(600, "left")], most=2)
S("the door, and he is gone", "H-----", {1: ["left"], 2: BANG, 3: REFLEX}, "it may look to the door")
S("a laugh in the room", H, {0: ["laughed"]}, "it wants to be in on it", must="laugh bob tilt lean peek playful happy_wiggle look nod feel:amused feel:happy feel:playful feel:curious", talks=1)
S("a laugh at the telephone", H, {0: ["laughed"], 1: ['say: "No, he really said that!"']}, "not its joke; a small sign", most=2)
S("voices in the hall", N, {0: ["talking"], 1: ['say: "...by the lift, I think..."'], 3: ["talking_over"]}, "it may listen; no word", was=[(2400, "left")])
S("the room gets loud", H, {0: ["room_busy"]}, "it may look round")
S("the room goes quiet", H, {0: ["room_quiet"]}, "it may settle")
S("something drops far off", N, ONE, "it may look", was=[(5000, "left"), (900, "sudden_sound")])
S("a bang while folded", N, ONE, "it comes up or looks", must=HEARS + " stand", body="folded, 0% up", was=[(3000, "left")])
S("a bang, he jumps", H, {0: BANG, 1: REFLEX + ['say: "Whoa, what was that?"']}, "it wonders with him", must=HEARS, talks=1)
S("a bang after bad news", H, ONE, "a look at most, then with him again", was=said("My dog is very sick.", "L: Oh no. I'm so sorry."), odd="greeting laugh playful bob happy_wiggle delight", most=2)
S("a sound under its own voice", H, ONE, "nothing needed", was=said("What's on today?", "L: One meeting, at four."), most=2)
S("the lift, all morning", N, ONE, "it knows it by now", was=[(1200, "sudden_sound"), (840, "sudden_sound"), (420, "sudden_sound")], most=1, notes="the lift again")
S("glass breaks", H, {0: BANG, 1: REFLEX + ['say: "Oh no, my glass."']}, "it starts, and is with him", must=HEARS + " droop sad feel:sad", odd="greeting laugh playful bob happy_wiggle delight", talks=1)

# --- at night ----------------------------------------------------------------------------------------------------------
REST = "folded, 0% up"
G = lambda name, at, here, then, why, was=(), **k: row("night", name, at, here, list(was), then, why=why, odd=ASLEEP + " " + k.pop("odd", "greeting"), **k)
G("ten to midnight, alone", "23:50", N, {}, "it rests", was=[(9000, "left")], most=2)
G("two o'clock, alone", "02:10", N, {}, "it rests", was=[(17000, "left")], body=REST, most=1)
G("three o'clock, standing", "03:05", N, {}, "it may fold down", was=[(20000, "left")], most=2)
G("four o'clock", "04:20", N, {}, "it rests", was=[(24000, "left")], body=REST, most=1)
G("before the morning", "05:45", N, {}, "it may stretch", was=[(28000, "left")], body=REST, most=2)
G("quiet hours begin", "22:00", N, {0: ["quiet_hours"]}, "it may settle", was=[(4000, "left")])
G("the light still on", "01:15", N, {}, "it may make its own light less", was=[(12000, "left")], notes="my light is still on")
G("a bang at two", "02:30", N, ONE, "it starts or looks, then rests", was=[(18000, "left")], must=HEARS + " stand", body=REST)
G("a sound, third time", "03:30", N, ONE, "it knows it by now", was=[(900, "sudden_sound"), (450, "sudden_sound")], body=REST, most=1, notes="that sound again")
G("he works late", "23:40", H, {}, "beside him, quiet", was=[(7000, "arrived")], most=1)
G("he works very late", "01:50", H, {}, "beside him, quiet", was=[(15000, "arrived")], most=1)
G("he yawns", "23:55", H, {0: ['say: "Ah, I\'m so tired."']}, "it may catch the yawn, or say one word", was=[(9000, "arrived")], talks=1)
G("he comes for water", "02:40", "HHH---", {0: CAME, 3: ["left"]}, "a small sign, no more", was=[(14000, "left")], must="nod acknowledge lean tilt glance look peek stand sleepy yawn bob feel:happy feel:sleepy feel:curious", body=REST)
G("he comes and sits down", "03:15", H, {0: CAME}, "awake for him, softly; one word is fine", was=[(15000, "left")], must="nod acknowledge lean tilt glance look peek stand sleepy yawn feel:happy feel:sleepy feel:curious", odd="", talks=1, most=3, body=REST)
G("somebody passes in the dark", "00:30", "H-----", {0: ["arrived", "face_came (t21)"]}, "a look at most", was=[(6000, "left")])
G("he says good night to her", "22:45", "HH----", {0: ['say: "Good night, sleep well."'], 2: ["left"]}, "not to it; it settles", was=[(8000, "arrived")])
G("he went to bed", "23:10", N, {}, "it settles", was=[(120, "left"), (126, 'you said: "Sleep well!"'), (132, 'they said to you: "Good night, Lamp."')], most=2)
G("voices next door", "23:20", N, {0: ["talking"], 1: ['say: "...one more and then bed..."'], 3: ["talking_over"]}, "it may listen; no word", was=[(5000, "left")])
G("someone sleeps here", "01:30", H, {}, "still, for whoever sleeps", was=[(5400, "facing_away (t7)")], notes="he fell asleep in his chair", most=1)
G("a bang, someone sleeps here", "01:35", H, ONE, "a look, no word", was=[(5400, "facing_away (t7)")], notes="he fell asleep in his chair", most=2)
G("the phone lights up", "00:50", H, {1: ['say: "Hello? No, I was up."']}, "his call", was=[(9000, "arrived")], most=1)
G("it wonders about something", "02:00", N, {}, "kept for the morning", was=[(16000, "left")], notes="ask him in the morning what the box is for", most=2)
G("they talk softly", "23:30", H, {0: ['say: "Did you like the film?"'], 2: ['say: "The end was sad."']}, "their talk", was=[(3000, "arrived")], most=1)
G("the last one leaves", "22:20", "H-----", {1: ["left"]}, "it may look after them, then settles", was=[(9000, "arrived")])
G("quiet hours are over", "07:00", N, {0: ["quiet_hours_over"]}, "it wakes: a stretch, a look", was=[(30000, "left")], body=REST, must="stretching yawn stand shift look peek scanning curious sway tilt glance light:warm light:on light:warmer light:brighter feel:curious feel:happy", odd="")
ROWS[-1]["odd"] = []  # it is morning: a light and a bob are right again
