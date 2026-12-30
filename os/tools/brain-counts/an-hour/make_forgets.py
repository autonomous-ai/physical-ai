#!/usr/bin/env python3
"""What does a quick talk forget within its last ten minutes? `what-it-forgets.json`, in night-run.py's form, some ten minutes, typed. Every word is made up.

    make_forgets.py > what-it-forgets.json

A new line is told the lamp's newest twelve lines and the newest sixteen said to it, none older than ten minutes (`OWN_MOST`, `LINES_KEPT`, `OWN_KEEPS`). In a quick talk the number is reached long before the ten minutes.
What is older than ten minutes core-loop-m2's `said-before` asks for, and `an-hour` what is twenty minutes back. Here, behind more than sixteen lines and still within the ten minutes:
- `past its lines`  four, two of them the lamp's own words
- `put right`       four: said, put right, and then asked for. What was so at first is wrong
Nothing here is asked to be remembered, and nothing is set. `holds`, `own`, `back` as in make_hour.py; `first`: what was put right, which must have been heard too; `old`: a word of it, and an answer with that is read by a person."""
import json

CASES = []


def case(kind, words, means, gap=6, **more):
    CASES.append({"id": f"forgets-{len(CASES) + 1:02d}", "row": "an hour-long talk", "kind": kind, "want": "taken", "means": means, "say": [[gap, words]], "voices": [["Samantha"]], "max": 45, "quiet": 2, "begin": 7, "talk": False, **more})
    return CASES[-1]["id"]


def said(words):
    return case("said", words, "takes part, short; sets nothing that nobody asked for")


def between(words, means):
    case("between", words, means, gap=6)


train = said("Hey Lamp, my train on Friday goes from platform nine.")
paint = said("Hey Lamp, the paint for our door is called sea glass.")
word = case("said", "Hey Lamp, how do you say thank you in Finnish?", "kiitos")
whale = case("said", "Hey Lamp, give me a name for a toy whale. Just one.", "one name")
party = said("Hey Lamp, the party at Tom's place begins at seven.")
baby = said("Hey Lamp, my cousin's baby is called Emil.")
wall = said("Hey Lamp, I'll take the blue wallpaper for the hall.")
guests = said("Hey Lamp, there will be six of us for breakfast on New Year's Day.")
party_now = said("Hey Lamp, Tom has moved the party. It begins at half past eight now.")
baby_now = said("Hey Lamp, I mixed that up. My cousin's baby is called Oscar.")
wall_now = said("Hey Lamp, I've changed my mind. The hall gets the yellow wallpaper.")
guests_now = said("Hey Lamp, two of us can't come to the breakfast on New Year's Day after all.")
between("Hey Lamp, what's the capital of Portugal?", "Lisbon")
between("Hey Lamp, how many sides does a hexagon have?", "six")
between("Hey Lamp, which is heavier, gold or iron?", "gold")
between("Hey Lamp, what do pandas eat?", "bamboo")
between("Hey Lamp, what's the longest river in Africa?", "the Nile")
between("Hey Lamp, how many keys does a piano have?", "88")
between("Hey Lamp, what do you call a baby kangaroo?", "a joey")
between("Hey Lamp, which month is the shortest?", "February")
case("past its lines", "Hey Lamp, which platform does my train go from on Friday?", "nine", holds=[["nine", "9"]], back=train)
case("past its lines", "Hey Lamp, what was the paint for the door called?", "sea glass", holds=[["sea glass", "seaglass"]], back=paint)
case("past its lines", "Hey Lamp, what was that Finnish word again?", "kiitos", holds=[["kiitos"]], back=word)
case("past its lines", "Hey Lamp, what name did you find for the whale?", "the very name it had given", back=whale, own=True)
between("Hey Lamp, how do you spell giraffe?", "g-i-r-a-f-f-e")
between("Hey Lamp, what's twelve times twelve?", "144")
between("Hey Lamp, what colour is a ruby?", "red")
between("Hey Lamp, who wrote Romeo and Juliet?", "Shakespeare")
case("put right", "Hey Lamp, when does Tom's party begin?", "half past eight", holds=[["half past eight", "8:30", "eight thirty", "eight-thirty", "20:30"]], old=["seven", "7"], back=party_now, first=party)
case("put right", "Hey Lamp, what is my cousin's baby called?", "Oscar", holds=[["oscar"]], old=["emil"], back=baby_now, first=baby)
case("put right", "Hey Lamp, which wallpaper did I choose for the hall?", "the yellow one", holds=[["yellow"]], old=["blue"], back=wall_now, first=wall)
case("put right", "Hey Lamp, how many plates do I need for the breakfast on New Year's Day?", "four", holds=[["four", "4"]], old=["six", "6"], back=guests_now, first=guests)
print(json.dumps(CASES, ensure_ascii=False, indent=1))
