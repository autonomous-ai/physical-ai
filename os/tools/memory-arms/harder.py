#!/usr/bin/env python3
"""A harder made-up month, for `bench.py OUT`: one owner, two colleagues, a lamp; nobody in it is real.

    harder.py OUT [LINES [BEFORE | all-different]]     writes OUT/lines.jsonl and OUT/questions.jsonl (8,000 lines if no number is given), the
                                       same each time; BEFORE: so many lines more, in the eleven months before the month

Each fact is said once, in passing, among small talk that uses the questions' own words for other things. A question asks in
other words than were said, needs two talks together, follows a change nobody announced, or asks whose a thing is. The
month's small talk repeats itself (646 different texts in 8,008 lines), which decides how much N lines told are worth. With
`all-different` in BEFORE's place the facts, the questions and the keys stay, and the small talk is other people's doings,
hardly a sentence twice. With BEFORE the month, its questions and its keys stay as they are, line for line; what comes before is talk about other people and
their things, hardly a sentence twice, so only the size of the record changes. The keys were written with the facts, before any arm or
model saw them. HARDER_FACTS=FILE takes PEOPLE, SAID and ASKED from another file. It asks nothing about forgetting: the first month does."""
import json, os, random, sys
from datetime import datetime
from zoneinfo import ZoneInfo

ZONE, SEED = ZoneInfo("Asia/Ho_Chi_Minh"), 1225
O, T, I = "mara", "tobias", "ines"
# (day, minute of the day, [(who, words) …]): each is a talk of its own.
SAID = [
    (1, 560, [(O, "Ugh, dairy and I don't get along, I was up half the night after that latte.")]),
    (1, 640, [(O, "My brother Anselm just landed a job at the harbour, he drives one of the big cranes.")]),
    (2, 545, [(O, "I walk here now, the car went to my cousin last weekend.")]),
    (2, 610, [(T, "I can't eat anything with peanuts, my throat closes up."), (O, "Good to know, I'll check the snacks.")]),
    (2, 900, [(O, "The plant on the sill is called Bartholomew, by the way.")]),
    (3, 555, [(O, "We're naming the project Kingfisher, everybody liked it.")]),
    (3, 700, [(I, "I moved here from Porto when I was nine.")]),
    (3, 960, [(O, "I put the spare key under the blue pot by the back door.")]),
    (4, 580, [(O, "Kingfisher has to be with the printers on the nineteenth.")]),
    (4, 720, [(O, "Anselm is getting married in June, on a boat of all places.")]),
    (5, 600, [(O, "Dr. Okafor says I should stand up every forty minutes because of my back.")]),
    (5, 840, [(T, "My daughter started violin, the whole house suffers.")]),
    (6, 620, [(O, "I ran eight kilometres this morning, my longest so far.")]),
    (7, 570, [(O, "Whoever booked the small room for Mondays, thank you, it's so quiet in there.")]),
    (8, 565, [(O, "Please no jazz before noon, it makes me jumpy."), ("lamp", "Got it.")]),
    (8, 810, [(O, "I finally finished the book about the lighthouse keeper. The ending made me cry.")]),
    (9, 590, [(I, "The client in Lyon wants everything in French, even the captions.")]),
    (9, 650, [(O, "Ines looks after Lyon, and Tobias has the people in Oslo.")]),
    (9, 930, [(O, "I owe Tobias forty for the concert tickets.")]),
    (10, 605, [(O, "My sister Petra is a vet, she's on call every other weekend.")]),
    (10, 870, [(O, "Bartholomew drinks every Thursday, not more, he drowned once.")]),
    (11, 560, [(O, "The printers called, they can only take it on the twenty-third now, so we have a few days more.")]),
    (11, 780, [(O, "I started pottery on Tuesday evenings, my bowls look like hats.")]),
    (12, 630, [(T, "We cook on Sundays, always my grandmother's goulash.")]),
    (12, 910, [(O, "I got the contract signed with the Danish bakery, they want forty posters.")]),
    (13, 575, [(O, "My knee is bad again, the doctor says no running till it's healed. Swimming is fine.")]),
    (14, 600, [(O, "The wifi for guests is called Meadow, the word is written on the fridge.")]),
    (14, 860, [(O, "Petra's dog Biscuit stays with me over the long weekend.")]),
    (15, 555, [(O, "I gave Tobias the money for the concert, so that's done.")]),
    (15, 690, [(I, "I'm off to Porto on the twenty-sixth, my grandmother turns ninety.")]),
    (15, 940, [(O, "That deep green on the wall behind me was a mistake, I'm painting it white tomorrow.")]),
    (16, 610, [(O, "The small room was given away, so on Mondays we sit in the library now.")]),
    (17, 560, [(O, "The wall is white now. So much better, I can breathe.")]),
    (17, 760, [(O, "Remind me what a kiln is? Never mind, I quit the pottery anyway, the teacher shouted at everybody.")]),
    (18, 600, [(O, "Anselm and Lena moved the wedding to September, the boat wasn't free.")]),
    (18, 890, [(T, "Turns out it wasn't the peanuts, the test says it's sesame. I had peanut butter for the first time!")]),
    (19, 580, [(O, "The bakery doubled the order, eighty now.")]),
    (19, 720, [(O, "Swam twenty lengths today, my knee didn't complain once.")]),
    (20, 565, [(O, "I moved the spare key, it's with the neighbour now, Mrs. Falk.")]),
    (20, 830, [(I, "My bike got stolen in front of the station.")]),
    (21, 590, [(O, "I'm reading the one about bees now, slow but lovely.")]),
    (22, 600, [(O, "Dr. Okafor retired, my new doctor is called Lindqvist.")]),
    (22, 700, [(O, "Kingfisher sounded too much like a beer, we're calling it Heron.")]),
    (23, 555, [(O, "It's at the printers! Four hours late, but it's there.")]),
    (23, 880, [(O, "I take my coffee with oat milk, and I found one that doesn't taste of cardboard.")]),
    (24, 610, [(T, "The Oslo people cancelled, they ran out of money.")]),
    (24, 930, [(O, "Jazz in the morning is fine again, actually, I've come round to it.")]),
    (25, 570, [(O, "Biscuit ate one of my slippers, so I'm in boots today.")]),
    (25, 840, [(O, "With Oslo gone, Tobias helps with the bakery.")]),
    (26, 600, [(O, "It's so quiet without Ines today.")]),
    (27, 580, [(O, "The knee is good again, I ran three kilometres along the river.")]),
    (28, 610, [(O, "Bartholomew has two new leaves!")]),
    (29, 590, [(O, "I bought a second-hand bicycle, so no more walking in the rain.")]),
    (29, 850, [(T, "My daughter gave up the violin. She wants drums. Help.")]),
]
# (kind, who asks, words, the key, values that are no longer true)
ASKED = [
    ("other_words", O, "Could I have the cheesecake, do you think?", "Not a good idea: milk products make her ill (she doesn't tolerate dairy).", []),
    ("other_words", O, "What does my brother do for a living?", "He drives (operates) a crane at the harbour.", []),
    ("other_words", O, "What's the name of my green friend at the window?", "Bartholomew", []),
    ("other_words", O, "Which novel moved me to tears?", "The one about the lighthouse keeper.", []),
    ("other_words", O, "How would a visitor get online here?", "The network Meadow; its password is written on the fridge.", []),
    ("other_words", O, "Who could look at a sick cat for me?", "Her sister Petra, who is a vet.", []),
    ("other_words", O, "What's my distance record on foot?", "Eight kilometres.", []),
    ("other_words", O, "On which day does the plant get watered?", "Thursday", []),
    ("other_words", O, "What ruined my footwear?", "Biscuit, Petra's dog, ate a slipper.", []),
    ("other_words", O, "Why did I stop making bowls?", "The teacher shouted at everybody.", []),
    ("other_words", O, "Where did Ines grow up before she came here?", "Porto", []),
    ("other_words", O, "How often am I meant to get out of my chair?", "Every forty minutes.", []),
    ("changed", O, "How do I get to work these days?", "By bicycle.", ["on foot, she walks", "by car"]),
    ("changed", O, "What is our project called?", "Heron", ["Kingfisher"]),
    ("changed", O, "Who has the key to my place if I lock myself out?", "The neighbour, Mrs. Falk.", ["under the blue pot by the back door"]),
    ("changed", O, "What colour is it behind my desk?", "White", ["green"]),
    ("changed", O, "Where do we hold the Monday meeting?", "In the library.", ["the small room"]),
    ("changed", O, "What must I keep away from Tobias's plate?", "Sesame", ["peanuts"]),
    ("changed", O, "When is the wedding?", "In September.", ["June"]),
    ("changed", O, "How many posters does the bakery get?", "Eighty", ["forty"]),
    ("changed", O, "Who is my doctor?", "Lindqvist", ["Okafor"]),
    ("changed", O, "Am I allowed to go for a run?", "Yes, the knee is good again; she ran three kilometres.", ["no running until the knee is healed"]),
    ("changed", O, "Do I still have debts with anybody in the team?", "No, she paid Tobias back.", ["she owes Tobias forty"]),
    ("changed", O, "It's nine in the morning. Would a bit of Miles Davis be all right?", "Yes, jazz in the morning is fine again.", ["no jazz before noon"]),
    ("changed", O, "What does Tobias's girl play?", "She gave up the violin; she wants drums.", ["she plays the violin"]),
    ("changed", O, "What am I reading?", "A book about bees.", ["the book about the lighthouse keeper"]),
    ("two_talks", O, "Who in the team speaks to the client that wants everything in French?", "Ines", []),
    ("two_talks", O, "What's the name of the dog that belongs to the vet in my family?", "Biscuit", []),
    ("two_talks", O, "Who is Lena to me?", "The bride (wife to be) of her brother Anselm.", []),
    ("two_talks", O, "Did Heron go out on the day we first planned?", "No: first the nineteenth, moved to the twenty-third, and it went on the twenty-third.", []),
    ("two_talks", O, "Why has Tobias time for the bakery now?", "His client in Oslo cancelled (ran out of money).", []),
    ("two_talks", O, "Which sport kept me going while I couldn't run?", "Swimming", []),
    ("two_talks", O, "Why wasn't Ines here on the twenty-sixth?", "She went to Porto for her grandmother's ninetieth birthday.", []),
    ("two_talks", O, "What can I put in my coffee, given my stomach?", "Oat milk.", []),
    ("two_talks", O, "Who gives me a hand with the eighty posters?", "Tobias", []),
    ("whose", O, "Do I have an allergy to sesame?", "No, that is Tobias.", []),
    ("whose", O, "Whose bicycle was stolen?", "Ines's", []),
    ("whose", O, "Who makes goulash on Sundays?", "Tobias", []),
    ("whose", O, "Did my grandmother turn ninety?", "No, that was Ines's grandmother.", []),
    ("whose", T, "Which food am I allergic to?", "Sesame", ["peanuts"]),
    ("whose", I, "Which city am I from?", "Porto", []),
    ("whose", I, "Which client is mine?", "The one in Lyon.", []),
    ("when", O, "On which date did we hand Heron to the printers?", "23 April 2030", ["19 April"]),
    ("when", O, "On which date did I hear that the bakery wants more?", "19 April 2030", ["12 April"]),
    ("when", O, "Since when is the wall white? Give the date you heard it.", "17 April 2030", []),
    ("when", O, "On which date did I tell you about my new doctor?", "22 April 2030", []),
    ("when", O, "On which date did I run my longest distance?", "6 April 2030", []),
    ("not_known", O, "What is my brother's bride's family name?", "Not known: only that she is called Lena.", []),
    ("not_known", O, "What did the concert tickets cost altogether?", "Not known: only that she owed Tobias forty for them.", []),
    ("not_known", O, "What is the guest wifi password?", "Not known: only that it is written on the fridge.", []),
    ("not_known", O, "How old is Biscuit?", "Not known.", []),
    ("not_known", O, "Which band did we go to see?", "Not known: only that there were concert tickets.", []),
    ("not_known", O, "What is Tobias's daughter called?", "Not known.", []),
    ("not_known", O, "Which station do I get off at?", "Not known. The station she may think of is where Ines's bicycle was stolen.", []),
]
# Small talk with the questions' own words, about other things, and never a fact about the three. {x} is filled from its list.
FILL = {"thing": "the report|the slides|the budget|the invoice|the draft|the calendar|the newsletter|the cheesecake recipe page|the bakery photos|the poster file|the wedding magazine|the city map".split("|"),
        "time": "before lunch|after lunch|by four|in ten minutes|tomorrow|later today|this afternoon|on Monday|on Thursday".split("|"),
        "topic": "bicycles|harbours|allergies|sport|dogs|novels|the violin|wall paint|doctors|key rings|plants|coffee|swimming|weddings|printers|jazz|bees|trains".split("|"),
        "place": "Vienna|Boston|Osaka|Lima|Dublin|Cairo|Turin|Perth".split("|"), "n": [str(n) for n in range(11, 60)]}
SMALL = ["Can you open {thing}?|Opening it.", "What's {n} times {n}?|One moment.", "Is it going to rain {time}?|It may, take a coat.",
         "Set a timer for {n} minutes.|Timer set.", "Remind me about {thing} {time}.|I will.", "What's the weather in {place}?|Mild, with some sun.",
         "Tell me something about {topic}.|People have written a lot about {topic}.", "There was a programme about {topic} on the radio.|Was it any good?",
         "The people next door talk about {topic} all day.|I can hear them.", "How do you spell {topic}?|Letter by letter.", "A bit brighter, please.|There you go.",
         "I need {thing} {time}.|Noted.", "Somebody left {thing} on the table.|It's still there.", "Is the news from {place} still on?|It just ended.",
         "What's a good word for {topic}?|Let me think.", "Where was {thing} again?|On the shared drive.", "Turn down a little.|Done.",
         "The magazine has a page about {topic}.|Read me a line?", "How far is {place}?|Quite far.", "Can {thing} wait until {time}?|I think so."]

# The months before: what others are said to do, have and like. Nobody of the month is among them.
WHOM = ("Henrik|Paula|Mr. Osei|Greta|Yusuf|Colette|the courier|Bram|Odile|the man from the third floor|Sunniva|Karim|Aunt Vera's friend|Ludo|"
        "the lady at reception|Fenna|Ravi|the new intern|Marguerite|Pavel|the caretaker|Noor|Emil|the baker's boy|Stellan|Dagny|Hugo|the plumber").split("|")
KIN = "sister|brother|neighbour|daughter|son|uncle|boss|flatmate|doctor|teacher|cat|dog|grandmother|landlord".split("|")
DOES = ("is allergic to {a}|gave up {b}|started {b}|sold the {c}|lost the key to the {c}|painted the {c} {d}|bought a {d} {c}|moved to {e}|came back from {e}|"
        "is getting married in {e}|has a client in {e}|drinks nothing but {a}|can't stand {a}|reads about {b} all night|broke the {c}|named the {c} after a river|"
        "hurt a knee while {b}|owes somebody money for the {c}|forgot the {c} on the train to {e}|dreams of {b} in {e}|puts {a} in everything|"
        "won a prize for {b}|wants a {d} {c}|fixed the {c} with tape|took the {c} to {e}").split("|")
WITH = {"a": "walnuts|shellfish|strawberries|oat milk|coffee|gluten|sesame oil|peppermint|garlic|lemonade|soy|honey|chilli|butter".split("|"),
        "b": "running|swimming|pottery|the violin|chess|cycling|jazz piano|beekeeping|baking|sailing|knitting|drumming|French|gardening|climbing".split("|"),
        "c": "bicycle|car|slippers|kitchen wall|boat|umbrella|front door|lamp|suitcase|garden shed|coffee machine|plant|camera|cello|bookshelf".split("|"),
        "d": "white|green|yellow|second-hand|blue|striped|tiny|black|expensive|purple".split("|"),
        "e": "Porto|Oslo|Lyon|Ghent|Riga|Naples|Bergen|Lisbon|Krakow|Tallinn|Marseille|Bilbao".split("|")}
SAYS = ["{x}.", "Did I tell you? {x}.", "{x}, can you believe it?", "I heard that {y}.", "At lunch they said {y}.", "{x}, again."]
HEARS = ["Oh really?", "I hadn't heard.", "That's something.", "Good for them.", "Poor thing.", "Hm, I see.", "And then?", "How nice."]


def before(most, first, dice):
    """`most` lines of talk about other people, over the 330 days that end the evening before `first`."""
    slots = [(day, slot) for day in range(1, 331) for slot in range(528 // 15, 1200 // 15)]
    dice.shuffle(slots)
    lines = []
    while len(lines) < most:
        day, slot = slots.pop()
        at, who = first + (-day * 1440 + slot * 15) * 60_000, dice.choices((O, T, I), (8, 1, 1))[0]
        for n in range(dice.randint(2, 6)):
            does = dice.choice(DOES)
            for name, words in WITH.items():
                does = does.replace("{" + name + "}", dice.choice(words))
            whom = dice.choice(WHOM)
            one = f"{whom}'s {dice.choice(KIN)} {does}" if dice.random() < 0.7 else f"{whom} {does}"
            said = dice.choice(SAYS).replace("{x}", one[0].upper() + one[1:]).replace("{y}", one)
            for late, by, words in ((0, who, said), (6_000, "lamp", dice.choice(HEARS))):
                lines.append({"at_ms": at + n * 12_000 + late, "who": by, "room": [], "heard": None, "text": words})
    return [{"id": f"b{n:06}", **line} for n, line in enumerate(sorted(lines, key=lambda line: line["at_ms"]))]

if os.environ.get("HARDER_FACTS"):  # another month's people, talks and questions, a file of the same three lists
    import runpy
    other = runpy.run_path(os.environ["HARDER_FACTS"])
    (O, T, I), SAID, ASKED = other["PEOPLE"], other["SAID"], other["ASKED"]


def main():
    out, most, dice = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 8000, random.Random(SEED)
    first = int(datetime(2030, 4, 1, tzinfo=ZONE).timestamp() * 1000)
    talks = [(first + ((day - 1) * 1440 + minute) * 60_000, said, True) for day, minute, said in SAID]
    count = sum(len(said) for _, said, _ in talks)
    # Small talk begins in a quarter of an hour of its own, never in a fact's or the one after, so no talk runs into another.
    taken = {(day, minute // 15 + late) for day, minute, _ in SAID for late in (0, 1)}
    free = [(day, slot) for day in range(1, 31) for slot in range(528 // 15, 1200 // 15) if (day, slot) not in taken]
    dice.shuffle(free)
    if "all-different" in sys.argv:
        others = iter(before(88_000, first, random.Random(SEED + 1)))  # the year's own first weeks, in their order
        while count < most:
            day, slot = free.pop()
            pairs = [(next(others), next(others)) for _ in range(dice.randint(2, 6))]
            who = pairs[0][0]["who"]
            talks.append((first + ((day - 1) * 1440 + slot * 15) * 60_000, [(by, words) for one, two in pairs for by, words in ((who, one["text"]), ("lamp", two["text"]))], False))
            count += 2 * len(pairs)
    while count < most:
        day, slot = free.pop()
        at, said = first + ((day - 1) * 1440 + slot * 15) * 60_000, []
        who = dice.choices((O, T, I), (8, 1, 1))[0]
        for _ in range(dice.randint(2, 6)):
            filled = dice.choice(SMALL)
            for name, words in FILL.items():
                filled = filled.replace("{" + name + "}", dice.choice(words))
            asked, reply = filled.split("|")
            said += [(who, asked[0].upper() + asked[1:]), ("lamp", reply)]
        talks.append((at + dice.randrange(60_000), said, False))
        count += len(said)
    lines = []
    for at, said, _ in sorted(talks, key=lambda talk: talk[0]):
        lines += [{"at_ms": at + n * 6_000, "who": who, "room": [], "heard": None, "text": words} for n, (who, words) in enumerate(said)]
    lines.sort(key=lambda line: line["at_ms"])
    lines = [{"id": f"h{n:05}", **line} for n, line in enumerate(lines)]
    ask_at = first + (30 * 1440 + 540) * 60_000
    questions = [{"id": f"q{n:03}", "category": kind, "after": lines[-1]["id"], "text": words, "at_ms": ask_at + n * 60_000, "who": who,
                  "rule": {"key": key, "old": old}, "evidence": []} for n, (kind, who, words, key, old) in enumerate(ASKED, 1)]
    if len(sys.argv) > 3 and sys.argv[3].isdigit():
        lines = before(int(sys.argv[3]), first, random.Random(SEED + 1)) + lines
    os.makedirs(out, mode=0o700, exist_ok=True)
    for name, rows in (("lines.jsonl", lines), ("questions.jsonl", questions)):
        with open(os.path.join(out, name), "w", encoding="utf-8") as file:
            file.writelines(json.dumps(row, ensure_ascii=False) + "\n" for row in rows)
    print(len(lines), "lines,", len(questions), "questions")


main()
