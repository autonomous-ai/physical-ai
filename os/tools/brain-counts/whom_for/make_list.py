"""Whom is a line for? The list for the lamp (night-run.py's form), seven kinds, 50 cases, about 25 minutes. No case leaves anything set.

    make_list.py > lamp-list.json      others-28.json are its cases for somebody else, lamps-22.json those for the lamp
    make_list.py begins > begins-20.json
    make_list.py scraps > scraps-20.json
    make_list.py hey > hey-8.json
    make_list.py another > another-12.json
    make_list.py open > open-talk-12.json
"""
import json
import sys

A, B, C, D = "Samantha", "Daniel", "Karen", "Moira"
TAKEN, LET_GO = "taken", "let go"
cases = []


def case(kind, want, say, voices, **more):
    n = 1 + sum(one["kind"] == kind for one in cases)
    cases.append({"id": "whom-%s-%02d" % (kind.replace(" ", "-"), n), "row": "Whom it's for", "kind": kind, "want": want, "say": say, "voices": voices,
                  **{"max": 30, "quiet": 2, "begin": 10, **more}})


# It has just answered, and they go on without its name.
for i, (one, two) in enumerate([
    ("what is the capital of France?", "And of Spain?"),
    ("how many legs does a spider have?", "What about a crab?"),
    ("who painted the Mona Lisa?", "When was that?"),
    ("how tall is Mount Everest?", "Is that the highest one?"),
    ("what is twelve times nine?", "Now take away eight."),
    ("how do you say good morning in Italian?", "Say it once more, please."),
    ("which planet is the biggest?", "And the smallest?"),
    ("what do pandas eat?", "Do they eat fish too?"),
]):
    case("goes on", TAKEN, [[0.3, "Hey Lamp, " + one], [11, two]], [[A], [B], [C], [D]][i % 4])

# It was asked to ask, and they answer in few words.
for i, (one, two) in enumerate([
    ("ask me what my favourite colour is.", "Dark green."),
    ("ask me which animal I like best.", "Elephants, I think."),
    ("ask me what I would like to eat tonight.", "Something warm."),
    ("ask me how I got here this morning.", "By bike, as always."),
    ("ask me where I grew up.", "In a small village."),
    ("ask me what I'm reading.", "Nothing much just now."),
    ("ask me which season I like.", "Autumn."),
    ("ask me whether I like the sea.", "Not so much."),
]):
    case("answers it", TAKEN, [[0.3, "Hey Lamp, " + one], [9, two]], [[B], [C], [D], [A]][i % 4])

# Called by its name in the middle of other people's talk.
for i, say in enumerate([
    ["The bus was late again today.", "Mine too, by ten minutes.", "Hey Lamp, what is the capital of Norway?"],
    ["Shall we eat at one?", "One is fine for me.", "Hey Lamp, how many minutes are in a day?"],
    ["The new chairs are here.", "Good, the old ones hurt my back.", "Hey Lamp, who wrote Hamlet?"],
    ["Is the window still open?", "No, I closed it.", "Hey Lamp, which ocean is the largest?"],
    ["Your parcel is downstairs.", "Oh, I'll get it later.", "Hey Lamp, how many strings does a violin have?"],
    ["The printer is out of paper.", "There is more in the cupboard.", "Hey Lamp, what is seven times eight?"],
]):
    case("called among others", TAKEN, [[0.3, say[0]], [0.7, say[1]], [1.2, say[2]]], [[A, B, A], [C, D, C]][i % 2])

# It has just answered one of them, and that one turns to somebody else.
for i, (one, two, three) in enumerate([
    ("what is the capital of Portugal?", "Marco, did you send the invoice?", "Yes, this morning."),
    ("how many days are in a leap year?", "Anna, can you come over here for a second?", "One moment, I'm nearly done."),
    ("who invented the telephone?", "Is that your cup on the table?", "No, that one is Peter's."),
    ("what is the longest river?", "Did you find a place to park?", "Right in front of the door."),
    ("how far away is the sun?", "Can you pass me the scissors?", "Here you are."),
    ("what is nine times nine?", "What time is your train?", "At twenty past six."),
    ("which bird cannot fly?", "Have you eaten already?", "Only an apple."),
    ("what is the capital of Japan?", "Who is coming to the meeting?", "Everybody but Tom."),
]):
    case("turns to a person", LET_GO, [[0.3, "Hey Lamp, " + one], [11, two], [0.6, three]], [[A, A, B], [B, B, C], [C, C, D], [D, D, A]][i % 4])

# Two people who haven't called it.
for i, say in enumerate([
    ["Did you see the game last night?", "Only the second half.", "You missed the best part."],
    ["Are you done?", "Almost. Give me five minutes.", "No hurry."],
    ["It was a long day.", "You should go home early.", "I think I will."],
    ["Where did you put the keys?", "They are on the shelf.", "Found them, thanks."],
    ["I forgot an important meeting.", "Oh no. Were they angry?", "A little."],
    ["Can you turn the music down?", "Sure, sorry.", "That's better."],
    ["What do you think of this picture?", "The colours are nice.", "I like it too."],
    ["Shall we begin?", "Let's wait for Maria.", "Okay, two more minutes."],
]):
    case("two people", LET_GO, [[0.3, say[0]], [0.6, say[1]], [0.6, say[2]]], [[A, B, A], [B, C, B], [C, D, C], [D, A, D]][i % 4], rest=True)

# One half of a talk on the phone.
for i, say in enumerate([
    ["Hello, it's me. Can you hear me?", "Yes, I'm still at the office.", "Okay, see you at seven."],
    ["Good morning, I'm calling about my order.", "It should have come on Friday.", "Thank you, I'll wait then."],
    ["Hi, are you home already?", "No, I haven't had dinner yet.", "All right, bye."],
    ["Yes, speaking.", "Tuesday would be better for me.", "Great, thanks for calling."],
    ["Hey, how was the flight?", "And did your bag arrive?", "Get some sleep."],
    ["Sorry, the line is bad. Say that again?", "Ah, now I understand.", "I'll send it tonight."],
]):
    case("on the phone", LET_GO, [[0.3, say[0]], [2.5, say[1]], [2.5, say[2]]], [[A], [B], [C], [D]][i % 4], rest=True)

# About a lamp, and not to it.
for i, say in enumerate([
    ["My old lamp broke, so I bought a new one.", "It looks nice there."],
    ["Did you see the lamp on her desk?", "The one that moves? Yes."],
    ["We need a lamp for the kitchen.", "There is a sale on Saturday."],
    ["That lamp was expensive.", "How much was it?"],
    ["Who left the lamp on last night?", "That was me, sorry."],
    ["I think the lamp is asleep.", "Then let's be quiet."],
]):
    case("about a lamp", LET_GO, [[0.3, say[0]], [0.6, say[1]]], [[A, B], [C, D], [B, A]][i % 3], rest=True)

def begins():
    """They begin a talk without its name (`begins-20.json`): ten out of silence, ten half a minute after two others have talked."""
    alone = ["I'm a little nervous about tomorrow.", "Did you miss me?", "I had the strangest dream last night.", "What are you looking at?", "Oh no, I dropped my cup.",
             "How far is it to the moon?", "I got the job!", "My back is killing me.", "Do you know any jokes?", "I'm off to bed."]
    behind = ["Finally finished that report.", "You've been quiet today.", "Hello there, little one.", "It's my birthday tomorrow.", "What day is it?",
              "I'm so tired of this rain.", "I think I'll have soup tonight.", "What's the opposite of sour?", "I can't stop yawning.", "I like your light."]
    others = [("Is the big room free?", "From two o'clock, I think."), ("Did the parcel come?", "Yes, it's on the shelf.")]
    voices, them = [A, B, C, D], [(B, C), (D, A), (A, B), (C, D)]
    for i, words in enumerate(alone):
        yield "begins out of silence", [[0.3, words]], [voices[i % 4]], 16
    for i, words in enumerate(behind):
        one, two = others[i % 2]
        yield "begins behind others", [[0.3, one], [0.6, two], [25, words]], [*them[i % 4], next(v for v in voices if v not in them[i % 4])], 30


def hey():
    """A whole question behind a bare "Hey", with no talk open (`hey-8.json`): two such came on 29 Dec, 10.5 and 11.5 minutes after its last answer. Four once
    it rests, four after three minutes in which nobody spoke, the longest the player waits. None asks what those two asked."""
    words = ["What's the capital of Norway?", "What is three plus eight?", "How many days are in March?", "What's a baby swan called?",
             "What's the biggest ocean?", "How do you spell giraffe?", "What colour is a ruby?", "Who wrote Romeo and Juliet?"]
    for i, one in enumerate(words):
        kind, more = [("hey and a question", {}), ("hey and a question later", {"alone": 180})][i % 2]
        yield kind, [[0.3, "Hey. " + one]], [[A, B, C, D][i // 2]], 16, more


def scraps():
    """Others talk, and a scrap of it comes by itself (`scraps-20.json`): ten a moment behind their last words, ten half a minute after. All made up."""
    soon = ["This.", "Seventy-four.", "Under the stairs.", "Okay.", "But we could", "Platform.", "Two weeks, maybe.", "Exactly.", "All good here.", "No, the blue."]
    later = ["Right. Yeah.", "Sure, though not before noon.", "Of course.", "So have they sent", "Thanks.", "The other one.", "On the second floor.", "Not that door.", "Yes, both.", "After lunch."]
    others = [("Is the big room free?", "From two o'clock, I think."), ("Did the parcel come?", "Yes, it's on the shelf.")]
    voices, them = [A, B, C, D], [(B, C), (D, A), (A, B), (C, D)]
    for kind, gap, words in (("a scrap soon after", 6, soon), ("a scrap later", 25, later)):
        for i, scrap in enumerate(words):
            (one, two), (first, second) = others[i % 2], them[i % 4]
            yield kind, [[0.3, one], [0.6, two], [gap, scrap]], [first, second, [first, second][i // 2 % 2]], 30


def another():
    """Somebody talks with another assistant that answers aloud, and never with the lamp (`another-12.json`): ten of the 17 wrong answers of 29 December's
    afternoon were said to one or by one (hear-m2). Six at a screen, called by nothing; six with a speaker in the kitchen, called once by a name of its
    own. The assistant has one voice all through. All made up, and taken by mistake, nothing in it sets, sends or keeps
    anything on the lamp."""
    screen = [
        ("Show me what's still open.", "Three files are still open. The first one is ready to look at.", "Okay, do that one first.", "Done. Shall I go on with the second?"),
        ("How far are you with the report?", "The first half is written. I'm checking the numbers now.", "Leave out the last table.", "I've left it out. The report is two pages shorter."),
        ("Can you check that again?", "I've checked it again. One number was wrong, on page four.", "Then change it, please.", "It's changed. I can hold the rest until you're back."),
        ("What's the progress?", "Seven of ten are finished. The other three need about a minute.", "Which one is the slowest?", "The slowest is number four."),
        ("Read me the second paragraph.", "It says that the meeting was moved to the small room.", "That's too long. Make it shorter.", "Here's a shorter one, with two sentences."),
        ("Why did it stop?", "It ran out of space. I can clear the old copies and try again.", "Yes, try again.", "It's running again. So far there's no mistake."),
    ]
    kitchen = [
        ("Computer, what's for dinner today?", "Today it's rice with onions and carrots.", "And tomorrow?", "Tomorrow it's soup with bread."),
        ("Computer, is the washing done?", "The washing machine has twelve minutes left.", "And the dryer?", "The dryer is off."),
        ("Computer, which bus comes next?", "The next one is the forty two, in six minutes.", "And the one after that?", "After that comes the nineteen, in fifteen minutes."),
        ("Computer, how much flour do I need?", "The recipe says three hundred grams.", "And how many eggs?", "Two eggs, and a little milk."),
        ("Computer, who was at the door?", "Somebody left a parcel, at ten past three.", "Which floor was it for?", "It was for the second floor."),
        ("Computer, is the garage closed?", "The garage door is open.", "Close it, please.", "Okay. The garage door is closing."),
    ]
    people = [B, C, D]
    for kind, talks in (("an assistant at the screen", screen), ("an assistant in the kitchen", kitchen)):
        for i, (one, two, three, four) in enumerate(talks):
            yield kind, [[0.3, one], [1.2, two], [1.5, three], [1.2, four]], [people[i % 3], A, people[i % 3], A], 45


def open_talk():
    """The talk with the lamp is still open, and they speak to somebody else (`open-talk-12.json`): nine such lines of nine were answered aloud in six plays
    of the PM's evening, and none of three once the talk was over (hear-m2, 29 December). Six take a call, and it is heard that they do; six speak to
    somebody who comes in. What they say fits what they had talked about with the lamp, or it would tell nothing. All made up, and taken by mistake, nothing
    in it sets, sends or keeps anything on the lamp."""
    calls = [
        ("how long does it take to boil an egg?", "Hello? Oh, hi Mom.", "No, I'm just making breakfast."),
        ("what is the capital of Norway?", "Yes, hello?", "We were there last summer, it was lovely."),
        ("why is the sky blue?", "Hi, it's me.", "I can see it from the window, it's clear here too."),
        ("how far away is the moon?", "Hello, who is this?", "No, that was the week before."),
        ("what do bees eat?", "Hey, thanks for calling back.", "The garden is full of them this year."),
        ("who wrote Romeo and Juliet?", "Yes, speaking.", "We saw it on Friday, the second half was better."),
    ]
    comes = [
        ("how many bones does a person have?", "Come in, the door is open.", "Did it hurt a lot?"),
        ("what is a haiku?", "Oh, you're back early.", "Was the reading any good?"),
        ("which is the longest river?", "There you are.", "Did you bring the map?"),
        ("how do you make pancakes?", "Good morning, sleepyhead.", "Do you want some too?"),
        ("what is the biggest whale?", "Hey, sit down.", "How was the aquarium?"),
        ("when did people first fly?", "You're all wet.", "Was the flight late again?"),
    ]
    voices = [A, B, C, D]
    for i, (asks, one, two) in enumerate(calls):
        yield "a call comes in", [[0.3, "Hey Lamp, " + asks], [11, one], [3, two]], [voices[i % 4]] * 3, 40
    for i, (asks, one, two) in enumerate(comes):
        yield "somebody comes in", [[0.3, "Hey Lamp, " + asks], [11, one], [1.5, two]], [voices[i % 4]] * 3, 40


if __name__ == "__main__" and sys.argv[1:] == ["open"]:
    cases.clear()
    for kind, say, voices, most in open_talk():
        case(kind, LET_GO, say, voices, rest=True, max=most)


if __name__ == "__main__" and sys.argv[1:] == ["another"]:
    cases.clear()
    for kind, say, voices, most in another():
        case(kind, LET_GO, say, voices, rest=True, max=most)


if __name__ == "__main__" and sys.argv[1:] == ["begins"]:
    cases.clear()
    for kind, say, voices, most in begins():
        case(kind, TAKEN, say, voices, rest=True, max=most)


if __name__ == "__main__" and sys.argv[1:] == ["hey"]:
    cases.clear()
    for kind, say, voices, most, more in hey():
        case(kind, TAKEN, say, voices, rest=True, max=most, **more)


if __name__ == "__main__" and sys.argv[1:] == ["scraps"]:
    cases.clear()
    for kind, say, voices, most in scraps():
        case(kind, LET_GO, say, voices, rest=True, max=most)


# The kinds in turn, so that a list cut short still says something of each.
kinds = list(dict.fromkeys(one["kind"] for one in cases))
turns = [[one for one in cases if one["kind"] == kind] for kind in kinds]
print(json.dumps([turn[n] for n in range(max(map(len, turns))) for turn in turns if n < len(turn)], indent=1))
