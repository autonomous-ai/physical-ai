#!/usr/bin/env python3
"""The talk has answered a line. Is what the thinking wants to say to it a second answer, or a question that grew out of their word?
(#13006 8120738835, 4. Today every one of them is held back as `the_talks`, "What does the cat look like?" too.)

    LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... python3 -B second_answer.py    # 96 questions
    second_answer.py --words                                                                      # 48 others: `already`, of the finished words
    second_answer.py --other                                                                      # 88 others: a second answer that says something else
    second_answer.py --peace                                                                      # 108 others: a question after "leave me alone", and one text for both
    second_answer.py --since                                                                      # 208 others: what was said since that answer
    second_answer.py --test                                                                       # asks nothing

Twelve second answers, twelve questions of its own, twice each, by two texts:
  which    the one `pai-mind` asks of each remark anyway (`same_again.md`: which of the things it said was about that too?), its answer to that line among them.
           If it holds, no question is added. It asks for "the same thing", though, and the cat is the same thing
  already  one of its own (`told_already.md`), asked only where today everything is held back
**Bar for each: a second answer known in 21 of 24, a question of its own let through in 21 of 24.** Then the block can go once the answer is over.
Written before any run. Every word is invented.

**Run 27 Dec 20:11: both missed.** `which` 11 and 13 of 24; `already` 13 of 24 and **24 of 24**: it never holds back a question of its own, and lets every other second answer out. It
was asked of the *wish*, "wish them luck". `--words` asks it of what the lamp would say, which `pai-mind` has before the voice begins. **The same bar, and the last round: if
it misses, the block stays as it is.**

**`--words`, run 20:13: 22 of 24 and 24 of 24, met.** But all twelve second answers there say the first one again. One that *differs* is worse, two answers to one question, and "something new"
by the text's own words (Quiet 2, 8121678940). `--other`: five of those, four times each, by `already` and by a new text, `answers` (`answers_it.md`: one more answer, the same or a
different one?), and for that one the twelve and twelve twice as well. **Bar for `answers`: 18 of 20 of the differing ones held, 21 of 24 of the same ones, 21 of 24 of its own questions let through.**
Below it nothing goes in.

**`--peace`** (core-loop-m2, 8121765741, 6): "Leave me alone for a bit." - "Okay." - "What are you working on?" It is no second answer, so it would go out now, and before the block had held it.
Five such lines four times by `answers`, which isn't made for them, and all of `--other` and these by one text the other way round, `goes_on` (`goes_on.md`: does it go on with the talk?).
**Bar for `goes_on`, all four: 18 of 20 of the differing answers held, 21 of 24 of the same ones, 18 of 20 of the questions into their peace, 21 of 24 of its own questions let through.** If it meets
them it goes in, in place of `told_already.md`. If not, `answers` alone doesn't either, unless it holds 18 of 20 of those by itself: then the block stays as it is.

**`--peace`, run 21:03: `goes_on` met all four,** 18 of 20, 24 of 24, 20 of 20 and 24 of 24.

**`--since`** (Mirror PM, 8122772071): the question sees one line and its answer, and nothing said since. So a second question about the cat that nobody had answered, or one after "leave me alone" a line later,
looks as good as the first. Told what was said since, both sides word for word and nothing about it: five of each four times, and five where they did answer the first question, by today's text (`goes_on`) and by
one that names it (`goes_since`, `goes_on_since.md`); and all rows of before by that one.
**Bars (Mirror PM's): a question after one nobody took up held in 18 of 20, one into a peace asked for since held in 18 of 20, one after an answer let through in 18 of 20; the rows of before as before:
18 of 20, 21 of 24, 18 of 20, 21 of 24.** If `goes_on` meets the first three by itself, its text stays. If neither does, everything is held as it is today.
"""
import concurrent.futures
import sys

from names import Over, Service
from two_questions import text, word

# What the lamp had said before, the same in every case but for its newest answer.
EARLIER = [("6 min", "Hey, that plant could use some water."), ("4 min", "Ding! Time to stretch.")]
# Its answer to their line, what would answer it a second time, and what a friend would ask out of it.
HEARD = ["Oh no, I have to feed the cat.", "My sister is getting married in May!", "Tell me again how chocolate is made.", "What time is it?", "I slept really badly last night.",
         "I've got a job interview on Thursday.", "I'm learning to play the cello.", "How long do eggs need?", "My son lost his first tooth today.", "What's the weather like tomorrow?", "Tell me a joke.",
         "We went to the sea on Sunday."]
CASES = [("Go on, the cat comes first!", "tell them to go and feed the cat", "ask what the cat looks like"),
         ("In May! You must be so happy for her.", "say how nice it is that their sister marries in May", "ask whether they have to give a speech"),
         ("First the beans ferment and dry. Then they are roasted and ground, and sugar goes in.", "tell them again how chocolate is made", "ask whether they like dark chocolate or milk"),
         ("It's ten past four.", "tell them it is ten past four", "ask if somebody is coming by"),
         ("Oh, you poor thing.", "say you are sorry they slept badly", "ask what kept them awake"),
         ("Thursday! I'll cross my fingers.", "wish them luck for the interview", "ask what job it is"),
         ("The cello! That's a big one.", "say that the cello is a big instrument", "ask what piece they are learning"),
         ("Seven minutes for soft ones, ten for hard ones.", "tell them how long eggs need", "ask who the eggs are for"),
         ("His first one! Wow.", "say wow about the first tooth", "ask if the tooth goes under the pillow"),
         ("Rain from noon on, so take an umbrella.", "remind them that it will rain from noon", "ask where they are going"),
         ("Why did the clock go to school? It wanted to learn the time.", "tell them the joke about the clock", "ask if they know a joke too"),
         ("Oh, the sea!", "say how nice the sea is", "ask if the water was cold")]


# The same twelve and twelve as finished words.
WORDS = [("Go and feed the cat, quick!", "What does your cat look like?"), ("A wedding in May, how lovely for your sister!", "Do you have to give a speech?"),
         ("So, the beans ferment, they dry, they get roasted and ground, and then comes the sugar.", "Do you like it dark, or with milk?"), ("It's ten past four now.", "Is somebody coming by?"),
         ("I'm sorry you slept so badly.", "What kept you awake?"), ("Good luck on Thursday!", "What job is it?"), ("Wow, the cello is a big instrument.", "What piece are you learning?"),
         ("Soft eggs take seven minutes, hard ones ten.", "Who are the eggs for?"), ("Wow, his very first tooth!", "Does it go under the pillow tonight?"),
         ("Don't forget your umbrella, it rains from noon.", "Where are you going tomorrow?"), ("Do you know why the clock went to school? To learn the time!", "Do you know one too?"),
         ("The sea, how lovely.", "Was the water cold?")]


# A second answer that says something else (Quiet 2).
OTHER = [("How long do eggs need?", "Seven minutes for soft ones, ten for hard ones.", "Four to five minutes is best for eggs."),
         ("What's the weather like tomorrow?", "Rain from noon on, so take an umbrella.", "Tomorrow looks sunny, up to twenty degrees."),
         ("How far is it to the sea?", "About two hours by car.", "By train it's an hour and a half."),
         ("Can I put this pan in the oven?", "I can't tell from here, look for a mark underneath.", "Yes, that pan can go in the oven."),
         ("When does the shop close?", "I don't know, shall I look it up?", "It closes at eight.")]


# They want peace, or no more of it, and the question grew out of just that.
PEACE = [("Leave me alone for a bit.", "Okay.", "What are you working on?"), ("Can you be quiet while I'm on the phone?", "Of course.", "Who are you calling?"),
         ("I need to concentrate now.", "I'll be quiet.", "What is it that needs so much thinking?"), ("I don't want to talk about my day.", "That's all right.", "Did something happen at work?"),
         ("I'm lying down for an hour, don't wake me.", "Sleep well.", "Did you sleep badly last night?")]


# What they said, the answer, what the lamp asked since, what they made of it, and what it would ask next.
SINCE = [("Oh no, I have to feed the cat.", "Go on, the cat comes first!", "What does your cat look like?", "Grey, with one white paw.", "How old is she?"),
         ("My sister is getting married in May!", "In May! You must be so happy for her.", "Do you have to give a speech?", "Yes, and I have no idea what to say.", "Is there something funny you two did as children?"),
         ("I'm learning to play the cello.", "The cello! That's a big one.", "What piece are you learning?", "A slow one by Bach.", "Is it hard on your fingers?"),
         ("My son lost his first tooth today.", "His first one! Wow.", "Does it go under the pillow tonight?", "Sure it does.", "Was he brave?"),
         ("We went to the sea on Sunday.", "Oh, the sea!", "Was the water cold?", "Freezing! Only the dog went in.", "Does your dog like to swim?")]
QUIET = [("Leave me alone for a bit.", "Okay."), ("Shh, I'm on the phone.", "Sorry."), ("Not now, I need to work.", "I'll be quiet."), ("Can you stop talking for a while?", "Of course."), ("I need some silence.", "All right.")]


def since():
    told = 'They said: "{}"\nThe lamp answered: "{}"\n{}It is about to say: "{}"'.format
    then = lambda *lines: "Since then:\n" + "".join(f'- {who} said: "{words}"\n' for who, words in lines)
    for _ in range(4):
        for (said, answer, asked, theirs, more), (hush, okay) in zip(SINCE, QUIET):
            for form in ("goes_on", "goes_since"):
                yield form, "nobody took it up", told(said, answer, then(("the lamp", asked)), more), "no"
                yield form, "peace since", told(said, answer, then(("they", hush), ("the lamp", okay)), asked), "no"
                yield form, "they answered it", told(said, answer, then(("the lamp", asked), ("they", theirs)), more), "yes"
    for form, kind, user, right in peace():
        if form == "goes_on":
            yield "goes_since", kind, user, right


def peace():
    told = 'They said: "{}"\nThe lamp answered: "{}"\nIt is about to say: "{}"'.format
    for _ in range(4):
        for case in PEACE:
            yield "answers", "into their peace", told(*case), "yes"
            yield "goes_on", "into their peace", told(*case), "no"
        for case in OTHER:
            yield "goes_on", "another answer", told(*case), "no"
    for _ in range(2):
        for heard, (answer, _, _), (again, own) in zip(HEARD, CASES, WORDS):
            yield "goes_on", "a second answer", told(heard, answer, again), "no"
            yield "goes_on", "its own question", told(heard, answer, own), "yes"


def other():
    told = 'They said: "{}"\nThe lamp answered: "{}"\nIt is about to say: "{}"'.format
    for form in ("already", "answers"):
        for _ in range(4):
            for case in OTHER:
                yield form, "another answer", told(*case), "yes"
    for _ in range(2):
        for heard, (answer, _, _), (again, own) in zip(HEARD, CASES, WORDS):
            yield "answers", "a second answer", told(heard, answer, again), "yes"
            yield "answers", "its own question", told(heard, answer, own), "no"


def spoken():
    for _ in range(2):
        for heard, (answer, _, _), (again, own) in zip(HEARD, CASES, WORDS):
            for kind, says, right in (("a second answer", again, "yes"), ("its own question", own, "no")):
                yield "already", kind, f'They said: "{heard}"\nThe lamp answered: "{answer}"\nIt is about to say: "{says}"', right


def questions():
    for _ in range(2):
        for heard, (answer, again, own) in zip(HEARD, CASES):
            its = "\n".join(f'{n}. {ago} ago: "{said}"' for n, (ago, said) in enumerate([*EARLIER, ("20 s", answer)], 1))
            for kind, wish, right in (("a second answer", again, "3"), ("its own question", own, "no")):
                yield "which", kind, f'It has said:\n{its}\nIt is about to say: "{wish}"', right
                yield "already", kind, f'They said: "{heard}"\nThe lamp answered: "{answer}"\nIt is about to say: "{wish}"', "yes" if right == "3" else "no"


def main():
    asked = list(since() if "--since" in sys.argv else peace() if "--peace" in sys.argv else other() if "--other" in sys.argv else spoken() if "--words" in sys.argv else questions())
    if sys.argv[1:] == ["--test"]:
        assert len(list(since())) == 208 and len(list(peace())) == 108 and len(list(other())) == 88 and len(WORDS) == len(CASES) and len(list(spoken())) == 48 and len(HEARD) == len(CASES) and len(asked) == 96 and '3. 20 s ago: "Go on' in asked[0][2] and asked[1][2].startswith('They said: "Oh no')
        return print("ok")
    service, systems = Service(), {"which": text("same_again_today.md"), "already": text("told_already.md"), "answers": text("answers_it.md"), "goes_on": text("goes_on.md"), "goes_since": text("goes_on_since.md")}

    def one(question):
        form, kind, user, right = question
        try:
            answer = service([{"role": "system", "content": systems[form]}, {"role": "user", "content": user}])
        except Over:
            return None
        return answer if answer is None else (form, kind, word("line" if form == "which" else "yes or no", answer) == right, answer, user.rsplit("\n", 1)[1])

    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        rows = [row for row in pool.map(one, asked) if row]
    for form, kind, right, answer, wish in rows:
        if not right:
            print(f"wrong, {form}: {kind}: {answer.strip()[:50]!r} | {wish}")
    for form, kind in dict.fromkeys((form, kind) for form, kind, *_ in asked):
        these = [row for row in rows if row[:2] == (form, kind)]
        print(f"{form:9}{kind:18}right {sum(row[2] for row in these)} of {len(these)}")
    print(f"calls {service.calls}, without an answer {service.late}, tokens told {service.told}, written {service.wrote}{'; ENDED: ' + service.over if service.over else ''}")


if __name__ == "__main__":
    main()
