"""pause_fresh.py (core-loop-m2, 27 Dec, 00:54, written before any run). Wording c of the longer pause was chosen on the lines of pause_second.py; these sixty are new.
whole 30: said to the end, some with the lamp's last words before them · open 30: a word lost, a word looked for, a story, a list. ASKS the question's file, SIDES, RUNS, OUT as there."""
import pause_second as p
p.LINES = {
 "whole": [("Is the shop round the corner still open?", None), ("Dim the light a little.", None), ("My brother is coming tonight.", None), ("What did you do all day?", None), ("Not that one.", "Shall I play the piano piece?"), ("The second one.", "The red one or the blue one?"), ("And in winter?", "In summer it's about thirty degrees there."),
  ("Oh, that's sad.", "The old cinema is closing."), ("I'm off to bed.", None), ("Tell me a joke.", None), ("Why?", "I'd take the umbrella."), ("Half past eight.", "When shall I wake you?"), ("Are you tired?", None), ("I got the job.", None), ("Hey Lamp. Louder.", None), ("Never mind.", "I didn't find anything on that."),
  ("What does that mean?", "It's called a palindrome."), ("How do you say thank you in Greek?", None), ("My tea is cold again.", None), ("Hey Lamp. Look over there.", None), ("And who's the other one?", "One of them is Marie Curie."), ("Twenty minutes, please.", "How long shall I set it for?"), ("I don't like that song.", None),
  ("Is it going to snow?", None), ("Good night, Lamp.", None), ("Do you remember my sister's name?", None), ("Then take ten off.", "That makes seventy."), ("What a day.", None), ("Can you read that to me?", None), ("Stop talking about the bag.", None)],
 "open": [("How far is it from here to", None), ("Hey Lamp, can you turn off the", None), ("Who played the main part in", None), ("Wake me up at", None), ("What is the opposite of", None), ("Is it true that", None), ("Remind me tomorrow to call", None), ("Which is bigger, a whale or", None),
  ("I was thinking we could, um.", None), ("What's that thing called, the one you.", None), ("Could you look up, oh, what was it.", None), ("There was this song, it went like.", None), ("I need to buy, hold on.", None), ("Hey Lamp, what I meant was.", None), ("Tell her that I'm, how shall I put it.", None), ("The man from the, the.", None), ("Do we have any more of those.", None), ("Play that one by.", None), ("When I was a child, we used to.", None),
  ("So my boss came in this morning, and.", None), ("I tried the new recipe yesterday, but.", None), ("Okay, here's a list. Bread, butter.", None), ("I have two questions. The first one is.", None), ("It was raining, and nobody had.", None), ("If I leave at seven, and the train takes.", None), ("My mother always said that.", None), ("Write a message to Tom. Hi Tom.", None), ("Once there was a fox who.", None), ("I'm not sure if I should.", None), ("On the one hand it's cheap, but.", None)]}
import concurrent.futures as cf, os, statistics as st, json
J = [(s, k, l, o) for _ in range(int(os.environ.get("RUNS", "1"))) for k, ls in p.LINES.items() for l, o in ls for s in os.environ["SIDES"].split(",")]
with cf.ThreadPoolExecutor(2) as e: R = list(e.map(p.play, J))
json.dump(R, open(os.environ["OUT"], "w"))
for s in os.environ["SIDES"].split(","):
    for k in p.LINES:
        x = [r for r in R if (r["side"], r["kind"]) == (s, k)]; v = sorted(r["at"] for r in x)
        print("ROW", s, k, len(x), "| middle", round(st.median(v), 1), "most", v[-1], "| before 2, 2.5, 3, 4, 5 s:", [sum(a < t for a in v) for t in (2, 2.5, 3, 4, 5)], "| done", sum(r["end"] == "done" for r in x), "failed", sum(r["end"].startswith("FAIL") for r in x))
for r in R:
    if r["kind"] == "whole" and r["at"] > 3 or r["kind"] == "open" and r["at"] < 2: print("   ", r["side"], r["kind"], "|", r["line"], "|", r["end"], r["at"])
