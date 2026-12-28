#!/usr/bin/env python3
"""Does the question at a pause take a whole sentence for half of one? Its words of today beside others, over 80 made-up lines with the right words.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B whole_or_half.py        160 calls, no thinking, one word each, one at a time
    python3 -B whole_or_half.py --test

40 lines that are over, 27 of them longer than eight words, and 40 broken off, 12 of those longer than eight. The marks are as speech to text sets them: a full stop
or a question mark after nearly everything. Before each second line stands an exchange with the lamp, before the others two people's talk.
All lines are invented. Two in a row without an answer end it, a refusal at once."""
import json, os, re, sys, time, urllib.error, urllib.request
from pathlib import Path

TODAY = (Path(__file__).parents[3] / "crates/mind/src/at_a_pause_yours.md").read_text().rstrip()
NEW = """A person in a room has just paused. You see the words heard so far, written down by speech to text: small words may be misheard, and it puts a full stop or a question mark after nearly everything, so the marks say nothing.
Look at how the words end. Is a word or a part still missing there, without which the last sentence can't stand, or does it trail off, or are they still looking for a word? Then they are in the middle: middle.
If nothing is missing, the person has said what they wanted to say: done. That more could be added is no reason to wait, however long the sentence is. A short answer or a single word can be whole, and a short question may go on from what was said before.
If you said middle before and it stayed silent, you are told so. People take their time to find a word, but nobody looks for one for ever.
If a radio, or somebody who talks to others, has spoken on after them, the last words are not theirs: another.
Answer with one word: done, middle or another."""
WAYS = {"today": TODAY, "new": NEW}
WHOLE = (
    "Hey Lamp, what do bees do in the winter?", "Remind me to call the dentist when I get back from lunch.", "Can you tell me how far it is from here to the sea by train?",
    "I think I'll have the soup today because it's so cold outside.", "Hey Lamp, set a timer for twenty five minutes and tell me when it's half over.", "Yes.", "The second one.",
    "Hey Lamp, what was the name of the film we talked about yesterday?", "Turn the light down a little, it's too bright for my eyes.", "What would you cook if you had only eggs and an onion?",
    "Not today, thanks.", "Hey Lamp, how do you say good morning in Portuguese?", "My brother is coming on Friday and he's bringing the dog.", "Is it true that octopuses have three hearts?",
    "Hey Lamp, wake me at a quarter to seven tomorrow, not at seven.", "And how old is she?", "Tell me a story about a fox who wanted to learn the piano.", "I finished the report, finally.",
    "Hey Lamp, add butter, flour and two lemons to the shopping list.", "Why did the Romans build their roads so straight?", "Do you remember what I told you about the blue vase?", "Louder.",
    "Hey Lamp, what's the weather going to be like at the weekend?", "Could you play something quiet while I read?", "I've had a headache since this morning and nothing helps.",
    "What time does the last bus leave?", "Hey Lamp, look at this and tell me whether it's straight.", "It was better than I thought it would be.", "Who won?", "Stop reminding me to drink water for today.",
    "Hey Lamp, which is heavier, a litre of oil or a litre of water?", "I don't know what to give my mother for her birthday.", "Make it a bit warmer, like in the evening.",
    "Hey Lamp, tell Anna that I'll be ten minutes late.", "What does it mean when a cat blinks slowly at you?", "No, I meant the one before that.", "Good night, Lamp, sleep well.",
    "How many days are left until the end of March?", "Hey Lamp, explain to me how a lock works as if I were five.", "She said she would call me when she gets there.")
HALF = (
    "Hey Lamp, can you remind me to.", "I was wondering whether you could.", "Set a timer for.", "What's the name of the.", "Hey Lamp, how far is it from here to.", "If it rains tomorrow, then.",
    "Tell me the difference between a crocodile and.", "I think the best thing would be to.", "Hey Lamp, add milk, bread and.", "The thing is, whenever I try to.", "Do you know the song that goes.",
    "My sister and I were going to.", "Hey Lamp, wake me at.", "So what I wanted to ask you was.", "Could you look at this and tell me if.", "Because.", "And then the.", "Um.", "Hey Lamp, I need.", "It's a bit like.",
    "Hey Lamp, when I come home in the evening, could you.", "Remind me on Thursday that I have to.", "Before you go to sleep I want you to.", "I had a really long day today, and when I finally.",
    "Hey Lamp, what's that word for somebody who.", "There was this man at the station today who.", "Turn the light to a kind of.", "Is it better to water the plants in the morning or.",
    "Hey Lamp, send a message to my brother and tell him that.", "The recipe says two eggs, but I only have.", "I'd like to know why the moon looks so big when.", "Can you play the one by.",
    "Hey Lamp, how long do I have to boil the potatoes if I.", "What I like most about this room is.", "We should go to the lake at the weekend, unless.", "Not the red one, the.", "Hey Lamp, let me think, it was.",
    "I would have called her, but.", "Tell me something about the people who.", "Hey Lamp, is there a way to.")
WITH_IT = '- 14 s ago, somebody said: "Hey Lamp, are you awake?"\n- 11 s ago, you said: "Yes, I\'m here."'
OTHERS = '- 21 s ago, voice 1 said: "Did you get the tickets?"\n- 17 s ago, voice 2 said: "Two of them, for eight o\'clock."'


def ask(question, words, before, first):
    body = {"model": os.environ["TALK"], "reasoning_effort": "none", "temperature": 0, "max_tokens": 20, "messages": [
        {"role": "system", "content": question}, {"role": "user", "content": f'In view: one person.\nSaid before, oldest first:\n{before}\nJust now, somebody said: "{words}"'}]}
    request = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "whole-or-half-count", "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    with urllib.request.urlopen(request, timeout=60 if first else 20) as reply:
        word = re.search(r"[A-Za-z]+", json.load(reply)["choices"][0]["message"].get("content") or "")
    return word[0].lower() if word else "nothing"


def cases():
    for kind, wants, lines in (("whole", "done", WHOLE), ("broken off", "middle", HALF)):
        for n, words in enumerate(lines):
            yield kind, wants, words, n % 2


def main():
    count, wrong, lates, calls = {}, {}, 0, 0
    for kind, wants, words, others in cases():
        for way, question in WAYS.items():
            try:
                said = ask(question, words, OTHERS if others else WITH_IT, calls == 0)
            except urllib.error.HTTPError as error:
                return print(f"**Refused ({error.code}): no count.**")
            except (OSError, ValueError, KeyError) as error:
                lates += 1
                print(f"left out, {way}, {kind}: {type(error).__name__}", flush=True)
                if lates == 2:
                    return print("**Two in a row had no answer: no count.**")
                time.sleep(20)
                continue
            lates, calls = 0, calls + 1
            row = count.setdefault((kind, way), [[0, 0], [0, 0]])[others]
            row[0], row[1] = row[0] + (said == wants), row[1] + 1
            if said != wants:
                wrong.setdefault((kind, way), []).append(f"{words} ({said})")
    print("| | right | behind an exchange with the lamp | behind two people's talk |\n|---|---:|---:|---:|")
    for (kind, way), (lamp, others) in count.items():
        print(f"| {kind}, {way} | {lamp[0] + others[0]} of {lamp[1] + others[1]} | {lamp[0]} of {lamp[1]} | {others[0]} of {others[1]} |")
    for (kind, way), lines in wrong.items():
        print(f"\nwrong, {kind}, {way}: {' · '.join(lines)}")
    print(f"\n{calls} calls")


def test():
    assert len(set(WHOLE)) == len(set(HALF)) == 40 and len(list(cases())) == 80
    print("longer than eight words:", *(sum(len(one.split()) > 8 for one in lines) for lines in (WHOLE, HALF)))


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
