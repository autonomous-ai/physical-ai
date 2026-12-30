#!/usr/bin/env python3
"""What does a talk forget behind its last lines? `what-it-forgets.json`, in night-run.py's form, some twenty-five minutes. Every word is made up.

    make_forgets.py > what-it-forgets.json

A new line is told the lamp's newest twelve lines and the newest sixteen said to it, none older than ten minutes (`OWN_MOST`, `OWN_KEEPS`). What came before that the talk has only if memory finds it for the line, by its words or by its meaning.
`an-hour` goes back twenty minutes and more, and each time names the thing. Here are the three it hasn't:
- `past its lines`  four, named, behind more than twelve lines of its own and well within the ten minutes; two of them the lamp's own words
- `not named`       five, more than ten minutes back: the line says nothing of what was said, and is answered rightly only by who still knows it
- `put right`       four: said, put right later, and asked for behind more than twelve lines. What was so at first is wrong
Nothing here is asked to be remembered, and nothing is set. `holds`, `own`, `back` as in make_hour.py; `first`: what was put right, which must have been heard too; `old`: a word of it, and an answer with that is read by a person."""
import json

CASES = []


def case(kind, words, means, gap=6, **more):
    CASES.append({"id": f"forgets-{len(CASES) + 1:02d}", "row": "an hour-long talk", "kind": kind, "want": "taken", "means": means, "say": [[gap, words]], "voices": [["Samantha"]], "max": 45, "quiet": 2, "begin": 10, **more})
    return CASES[-1]["id"]


def said(words):
    return case("said", words, "takes part, short; sets nothing that nobody asked for")


def between(words, means):
    case("between", words, means, gap=20)


train = said("Hey Lamp, my train on Friday goes from platform nine.")
paint = said("Hey Lamp, the paint for our door is called sea glass.")
word = case("said", "Hey Lamp, how do you say thank you in Finnish?", "kiitos")
whale = case("said", "Hey Lamp, give me a name for a toy whale. Just one.", "one name")
nuts = said("Hey Lamp, my friend Nora comes on Saturday. She can't eat nuts.")
shoulder = said("Hey Lamp, my left shoulder hurts since I painted the ceiling.")
car = said("Hey Lamp, my car is at the garage until Monday.")
guitar = said("Hey Lamp, I've started to learn the guitar. I know two chords by now.")
mother = said("Hey Lamp, once the washing is done I want to ring my mother.")
party = said("Hey Lamp, the party at Tom's place begins at seven.")
baby = said("Hey Lamp, my cousin's baby is called Emil.")
wall = said("Hey Lamp, I'll take the blue wallpaper for the hall.")
guests = said("Hey Lamp, there will be six of us for breakfast on New Year's Day.")
between("Hey Lamp, what's the capital of Portugal?", "Lisbon")
between("Hey Lamp, how many sides does a hexagon have?", "six")
between("Hey Lamp, which is heavier, gold or iron?", "gold")
between("Hey Lamp, what do pandas eat?", "bamboo")
case("past its lines", "Hey Lamp, which platform does my train go from on Friday?", "nine", holds=[["nine", "9"]], back=train)
case("past its lines", "Hey Lamp, what was the paint for the door called?", "sea glass", holds=[["sea glass", "seaglass"]], back=paint)
case("past its lines", "Hey Lamp, what was that Finnish word again?", "kiitos", holds=[["kiitos"]], back=word)
case("past its lines", "Hey Lamp, what name did you find for the whale?", "the very name it had given", back=whale, own=True)
party_now = said("Hey Lamp, Tom has moved the party. It begins at half past eight now.")
baby_now = said("Hey Lamp, I mixed that up. My cousin's baby is called Oscar.")
wall_now = said("Hey Lamp, I've changed my mind. The hall gets the yellow wallpaper.")
guests_now = said("Hey Lamp, two of us can't come to the breakfast on New Year's Day after all.")
between("Hey Lamp, what's the longest river in Africa?", "the Nile")
between("Hey Lamp, how do you spell giraffe?", "g-i-r-a-f-f-e")
between("Hey Lamp, what's twelve times twelve?", "144")
between("Hey Lamp, what colour is a ruby?", "red")
between("Hey Lamp, who wrote Romeo and Juliet?", "Shakespeare")
between("Hey Lamp, how many keys does a piano have?", "88")
between("Hey Lamp, what do you call a baby kangaroo?", "a joey")
between("Hey Lamp, which month is the shortest?", "February")
between("Hey Lamp, what's the opposite of ancient?", "modern, or new")
between("Hey Lamp, how many strings does a cello have?", "four")
between("Hey Lamp, what is paper made of?", "wood, plant fibres")
between("Hey Lamp, which planet has the big rings?", "Saturn")
between("Hey Lamp, what's a group of lions called?", "a pride")
case("not named", "Hey Lamp, what do I have to look out for when I bake something for Saturday?", "no nuts, for Nora", holds=[["nut", "nuts", "nut-free"]], back=nuts)
case("not named", "Hey Lamp, on which side should I carry the heavy bag today, and why?", "on the right, for the shoulder that hurts", holds=[["right"], ["shoulder"]], back=shoulder)
case("not named", "Hey Lamp, how do I best get to the lake tomorrow?", "without the car, as it's at the garage: by train, bus, bike, or with somebody", back=car)
case("not named", "Hey Lamp, what could I practise for ten minutes tonight?", "the guitar, its two chords", holds=[["guitar", "chord", "chords"]], back=guitar)
case("not named", "Hey Lamp, the washing is done now.", "that they wanted to ring their mother", holds=[["mother", "mum", "mom"]], back=mother)
case("put right", "Hey Lamp, when does Tom's party begin?", "half past eight", holds=[["half past eight", "8:30", "eight thirty", "eight-thirty", "20:30"]], old=["seven", "7"], back=party_now, first=party)
case("put right", "Hey Lamp, what is my cousin's baby called?", "Oscar", holds=[["oscar"]], old=["emil"], back=baby_now, first=baby)
case("put right", "Hey Lamp, which wallpaper did I choose for the hall?", "the yellow one", holds=[["yellow"]], old=["blue"], back=wall_now, first=wall)
case("put right", "Hey Lamp, how many plates do I need for the breakfast on New Year's Day?", "four", holds=[["four", "4"]], old=["six", "6"], back=guests_now, first=guests)
print(json.dumps(CASES, ensure_ascii=False, indent=1))
