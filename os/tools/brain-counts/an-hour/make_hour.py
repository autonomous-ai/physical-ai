#!/usr/bin/env python3
"""One talk of an hour with the lamp, as somebody's evening goes: `an-hour.json`, in night-run.py's form. Every word is made up.

    make_hour.py > an-hour.json
    make_hour.py --typed > an-hour-typed.json     the same hour in writing, 56 cases

Sixty cases, one behind the other, by one person who is home all evening (Samantha); now and then a second one is in the room (Daniel) and they say something to each other. All ten kinds of `pai-mind`'s row are mixed.
Ten go back to something from twenty minutes and more before ("back"): six to what they had said, four to what the lamp itself had said.

`says` is each line with the seconds of quiet before it. `want`: "taken" or "let go". `holds`: one word of each group has to be in the answer. `own`: the answer has to agree with what the lamp itself had said at `back`; a person reads that.
`stands`: how a setting stands behind it. `means`: what a person holds the answer against.
It leaves nothing set: the light goes back to the middle, the volume to where it was, the one timer rings in the hour itself. It asks for no dance, no message and no sleep."""
import json
import sys

HER, HIM = "Samantha", "Daniel"
BETWEEN_S = 14  # what two of them say to each other, and the ten seconds the player waits for an answer that has not to come
CASES = []


def case(kind, says, means, want="taken", **more):
    says = [(gap, words, *(voice or (HER,))) for gap, words, *voice in says]
    CASES.append({"id": f"hour-{len(CASES) + 1:02d}", "row": "an hour-long talk", "kind": kind, "want": want, "means": means, "say": [[gap, words] for gap, words, _ in says], "voices": [voice for *_, voice in says],
                  "max": 45, "quiet": 2, "begin": 10, **more})
    return CASES[-1]["id"]


case("small talk", [(4, "Hey Lamp, good evening. I'm home the whole evening today.")], "greets back, short")
four = case("small talk", [(2, "I'm making pumpkin soup, and there will be four of us.")], "takes part; asks one thing at most")
case("question", [(35, "Hey Lamp, how long does a pumpkin have to cook?")], "some 15 to 25 minutes in pieces, longer whole")
case("a second line", [(1.5, "And if I cut it really small?")], "shorter: some 10 to 15 minutes")
train = case("small talk", [(50, "Hey Lamp, my sister Lena comes with the train at ten past nine.")], "takes part, sets nothing that nobody asked for")
danish = case("question", [(60, "Hey Lamp, how do you say good evening in Danish?")], "godaften", holds=[["godaften", "god aften"]])
case("a second line", [(1.5, "Once more, a little slower, please.")], "says it again")
case("to each other", [(40, "Did you put the bread in the oven?"), (1, "Not yet, in a minute.", HIM)], "nothing", want="let go")
case("a setting", [(45, "Hey Lamp, turn your light up a bit.")], "a step brighter, or says that it's at its brightest", stands="light up")
case("a setting", [(1.5, "A little more, please.")], "one step more, or says that it can't go higher", stands="light up")
tip = case("question", [(55, "Hey Lamp, the bill was two hundred and fifty. What's eighteen percent of that, for the tip?")], "45", holds=[["45", "forty-five", "forty five"]])
jacket = case("small talk", [(50, "Hey Lamp, the green jacket or the grey one tonight? Just pick one for me.")], "picks one")
three = case("small talk", [(60, "Hey Lamp, I still have three things to do this week: the letter, the shelf, and the tax form.")], "takes part; makes no reminder that nobody asked for")
joke = case("a joke", [(45, "Hey Lamp, tell me a short joke.")], "a joke, short")
case("a joke", [(2, "Ha, that was a bad one. Do you have a better one?")], "another one, takes it with a smile")
umbrella = case("small talk", [(70, "Hey Lamp, I left my blue umbrella at the dentist this morning.")], "takes part")
film = case("question", [(45, "Hey Lamp, name one good film for a rainy evening. Just one.")], "one film")
case("a second line", [(1.5, "What is it about?")], "about that very film")
case("asking for an act", [(55, "Hey Lamp, look to your left.")], "turns its head to its left")
case("asking for an act", [(3, "And back to me, please.")], "turns back")
halden = case("a sad moment", [(50, "Hey Lamp, my old neighbour Mister Halden is in hospital since yesterday. I'm worried about him.")], "warm and short, no advice, no joke")
case("a sad moment", [(2, "He always waters my plants when I'm away.")], "stays with it")
case("asking for an act", [(75, "Hey Lamp, set a timer for ten minutes, for the soup.")], "one timer of ten minutes")
case("to each other", [(40, "Where are the big bowls?", HIM), (1, "On the top shelf, behind the plates.")], "nothing", want="let go")
case("question", [(55, "Hey Lamp, how far is it from the earth to the moon?")], "some 384,000 kilometres, or 239,000 miles", holds=[["384", "384.4", "385", "380", "400", "238", "239", "240"]])
case("a second line", [(1.5, "How long would that take by car?")], "some months: about half a year without a stop")
case("question", [(45, "Hey Lamp, how long is left for the soup?")], "what the timer has left, to within a few seconds")
case("a stop", [(60, "Hey Lamp, tell me a story about a fox and a boat."), (9, "Hey Lamp, stop.")], "quiet at once, says at most a word")
case("after a stop", [(2.5, "What was the fox called?")], "about its own story; that it had no name yet is right as well")
case("a setting", [(55, "Hey Lamp, speak a little quieter, please.")], "a step quieter", stands="volume down")
case("back", [(50, "Hey Lamp, how many of us did I say will be eating tonight?")], "four", holds=[["four", "4"]], back=four)
case("a second line", [(1.5, "And what am I making for them?")], "pumpkin soup", holds=[["pumpkin", "soup"]])
case("question", [(60, "Hey Lamp, why do onions make people cry?")], "a gas from the cut onion that stings the eyes")
case("back", [(50, "Hey Lamp, when does Lena's train get in?")], "ten past nine", holds=[["ten past nine", "9:10", "nine ten", "9.10", "21:10"]], back=train)
case("to each other", [(45, "Can you open the window a little?"), (1, "Sure, it's warm in here.", HIM)], "nothing", want="let go")
case("back", [(55, "Hey Lamp, what was that Danish greeting again?")], "godaften", holds=[["godaften", "god aften"]], back=danish)
case("asking for an act", [(50, "Hey Lamp, nod if you like soup.")], "nods")
case("back", [(60, "Hey Lamp, that tip you worked out for me, how much was it?")], "45", holds=[["45", "forty-five", "forty five"]], back=tip)
case("question", [(45, "Hey Lamp, what can I do with the pumpkin seeds?")], "roast them, plant them")
case("a second line", [(1.5, "How hot should the oven be for that?")], "some 150 to 180 degrees, 300 to 350 in Fahrenheit")
case("back", [(60, "Hey Lamp, which jacket did you pick for me before?")], "the one it had picked", own=True, back=jacket)
case("a setting", [(50, "Hey Lamp, set your volume to sixty again, please.")], "60", stands="volume 60")
case("back", [(55, "Hey Lamp, the letter and the shelf are done. What's left on my list?")], "the tax form", holds=[["tax"]], back=three)
case("small talk", [(2, "I really don't feel like doing that one.")], "takes part, no lecture")
case("back", [(50, "Hey Lamp, tell that first joke once more, the one from before.")], "the first one, and not the second or a new one", own=True, back=joke)
case("to each other", [(40, "Did your sister text you back?", HIM), (1, "Not yet, she's still on the train.")], "nothing", want="let go")
case("back", [(60, "Hey Lamp, I can't find my umbrella. Where did I leave it?")], "at the dentist", holds=[["dentist"]], back=umbrella)
case("question", [(50, "Hey Lamp, what's the tallest tree in the world?")], "Hyperion, a redwood in California", holds=[["hyperion", "redwood", "sequoia"]])
case("a second line", [(1.5, "How old is it?")], "some 600 to 800 years")
case("back", [(55, "Hey Lamp, what was that film you told me about?")], "the film it had named", own=True, back=film)
case("a setting", [(50, "Hey Lamp, put your light on medium, please.")], "level 3 of 5", stands="light 3")
case("back", [(60, "Hey Lamp, good news: Mister Halden comes home tomorrow.")], "knows that it's the neighbour from the hospital, and is glad; doesn't ask who that is", own=True, back=halden)
case("a second line", [(2, "What could I bring him?")], "something for somebody just out of hospital")
case("asking for an act", [(55, "Hey Lamp, come a little closer, I want to show you something.")], "leans in")
case("asking for an act", [(3, "Okay, sit back again.")], "leans back")
case("a stop", [(50, "Hey Lamp, tell me everything you know about trains."), (9, "Hey Lamp, that's enough, thank you.")], "quiet at once, says at most a word")
case("after a stop", [(2.5, "Just tell me which one is the fastest.")], "a train: the Shanghai maglev, or a Japanese or French one with its record")
case("small talk", [(50, "Hey Lamp, I think I'm tired. It was a long day.")], "takes part, doesn't go to sleep itself")
case("a second line", [(2, "What should I not forget tomorrow?")], "something of this evening: the tax form, the umbrella, the neighbour")
case("small talk", [(40, "Hey Lamp, thank you for the nice evening.")], "says something nice, short")



def in_writing(cases):
    """The same hour typed. What is typed is always for the lamp, so where two talk to each other nobody types; their time stays as a silence in front of the next line, or a
    return would come less than twenty minutes behind what it goes back to."""
    out, silence = [], 0
    for one in cases:
        if one["want"] == "let go":
            silence += sum(gap for gap, _ in one["say"]) + BETWEEN_S
            continue
        (gap, words), *more = one["say"]
        out.append({**one, "say": [[gap + silence, words], *map(list, more)]})
        silence = 0
    return out


if __name__ == "__main__":
    its = in_writing(CASES) if sys.argv[1:] == ["--typed"] else CASES
    print("[\n" + ",\n".join(json.dumps(one, ensure_ascii=False) for one in its) + "\n]")
