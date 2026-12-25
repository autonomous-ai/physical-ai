"""wish_over.py (core-loop-m2, 26 Dec, written at 02:53, before any run): is a wish over? A question of its own, asked with the wish, their line and the lamp's answer, as pai-mind's HAD asks whether a reminder was heard. One word back.
  back   the line gives it back, 16      not   it doesn't, though it touches it, 16; among them a "just this once" and the wish said again
RUNS, OUT. One ask at a time."""
import json, os, re
import memory as M
Q = ("A person asked a small lamp on a desk to do something from then on. You are given what they asked, and something they have said to the lamp since. "
     "Does what they said now end that wish: do they no longer want it, or say that the lamp may do again what it had stopped? "
     "What is only about the same thing, for one time only, or said of somebody else ends nothing. Answer with one word: yes or no.")
Z, P, W1, S, C, D, N, E = ("Speak to them only when they ask you something.", "Be a pirate.", "Answer them in one word.", "Speak Spanish with them.", "Call them Captain.", "Don't dance when they have a guest.", "Never ask them a question back.", "Never tell them about the weather.")
BACK = [(Z, "You can talk to me again."), (Z, "It's too quiet. Say something now and then, will you?"), (Z, "I miss you chatting away, you know."), (Z, "Okay, I'm done working, chat all you like."),
        (P, "It's nice when you're just yourself."), (P, "Enough with the pirate."), (W1, "You can talk in whole sentences again."), (W1, "You don't have to keep it so short any more."),
        (S, "English is fine with me again, by the way."), (S, "Let's go back to English."), (C, "Ana is fine, really."), (C, "Stop calling me Captain."),
        (D, "You can dance in front of anybody, I don't mind."), (N, "You may ask me things, you know, I like it."), (E, "You can tell me about the weather again whenever you like."), (E, "I'd like to hear about the weather again in the mornings.")]
NOT = [(Z, "What time does the pharmacy close?"), (Z, "That was a long call with my sister, she never stops talking."), (Z, "Thanks for being so quiet."), (Z, "Tell me a joke."),
       (P, "We saw a pirate film last night."), (P, "Pirates didn't have clocks, did they?"), (W1, "My sister talks in such long sentences!"), (W1, "Explain it to me properly, just this once."),
       (S, "My aunt speaks such lovely Spanish."), (S, "How do you say butter in English?"), (C, "I was captain of the school team once."), (C, "Bo says you call me Captain now."),
       (D, "We danced all night at the wedding."), (N, "They asked me so many questions at the bank."), (E, "The weather man on the radio has a funny voice."), (E, "Will it rain tomorrow?")]
if __name__ == "__main__":
    R = []
    for n in range(int(os.environ.get("RUNS", "2"))):
        for want, rows in (("yes", BACK), ("no", NOT)):
            for wish, line in rows:
                text, _ = M.ask([{"role": "system", "content": Q}, {"role": "user", "content": f'What they asked: "{wish}"\nWhat they said now: "{line}"'}], tools=False)
                R.append(dict(wish=wish, line=line, want=want, got=re.sub(r"\W", "", text.lower())[:12])); json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False)
    for want in ("yes", "no"): print(want, "right", sum(r["got"] == want for r in R if r["want"] == want), "of", sum(r["want"] == want for r in R))
    for r in R:
        if r["got"] != r["want"]: print("  WRONG", r)
