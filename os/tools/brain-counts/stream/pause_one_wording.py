"""pause_one_wording.py (core-loop-m2, 27 Dec, 08:14, before any run; the PM, 8107964115, 2). The first question at a pause, on Qwen, in the two wordings in turn: at_a_pause.md (as built) and at_a_pause_yours.md. pause_split.py's lines (40 whole, 33 cut) and sixty new ones (new whole, new cut), with the room's six earlier lines before them and without. Right: whole: done, cut: middle. RUNS. Temperature 0, two calls at once. Invented."""
import collections, concurrent.futures as cf, json, os
os.environ["ROOM"] = "1"
import pause_second as P0
bare = P0.told
import pause_split as S
NOW, YOURS = (open(S.O + f).read().rstrip() for f in ("u7_at_a_pause.md", "u7_at_a_pause_yours.md"))
WHOLE = ["Hey Lamp, what's the time in Lisbon?", "Good evening.", "Make it warmer.", "Is the door shut?", "I'm so tired today.", "Read me my messages.", "How do you say thank you in Danish?", "Stop.", "Tell me more.", "Which one is cheaper?", "I don't like that song.", "Hey Lamp, are you there?", "We had fish for dinner.", "Can you hear me?", "Half past eight.", "That's not what I meant.", "Look, a rainbow!", "Skip this one.", "Hey Lamp, what's on today?", "My sister just called.", "Dim it a bit.", "Why not?", "Really?", "Fifteen minutes, please.", "It's my birthday tomorrow.", "Where were we?", "Say that again.", "Hello there.", "You're funny.", "What's seven times eight?"]
CUT = ["Hey Lamp, can you", "Remind me tomorrow to", "What's the name of the actor who", "Turn the light on when", "I was thinking that maybe we", "Set an alarm for half past", "How far is it from Oslo to", "My friend told me that", "Could you look up the", "Hey Lamp, tell Anna that", "The problem with this is", "Do you remember the", "When I was a child we always", "Play the song by", "If it rains tomorrow then", "I need to buy flour, sugar and", "What happens if I", "The best thing about the trip was", "Hey Lamp, write down the", "Is it true that", "So yesterday I went to the", "Can you wake me up at, uh.", "The thing I wanted to say is, um.", "Add to my list, let me think.", "How do I get from here to", "What does the word", "I'm looking for the, the.", "She said she would come but", "Give me a recipe with", "Between you and"]
L = [("whole", l, o) for l, o in S.L["whole"]] + [("cut", l, o) for k in ("lost", "think", "long") for l, o in S.L[k]] + [("new whole", l, None) for l in WHOLE] + [("new cut", l, None) for l in CUT]
J = [(k, l, o, room, w) for _ in range(int(os.environ.get("RUNS", "1"))) for k, l, o in L for room in ("room", "alone") for w in ("built", "yours")]
def one(j):
    k, l, o, room, w = j; return P0.ask("qwen", (P0.told if room == "room" else bare)(l, o), NOW if w == "built" else YOURS)
if __name__ == "__main__":
    with cf.ThreadPoolExecutor(2) as p: R = list(p.map(one, J))
    json.dump([(*j, r) for j, r in zip(J, R)], open(os.environ["OUT"], "w")); C = collections.Counter((k, room, w, r) for (k, l, o, room, w), r in zip(J, R))
    for room in ("room", "alone"):
        for k in ("whole", "new whole", "cut", "new cut"):
            right = "done" if "whole" in k else "middle"; n = sum(j[0] == k and j[3] == room and j[4] == "built" for j in J)
            print("ROW", room, k, "|", " | ".join(f"{w} right {C[k, room, w, right]} of {n}" + (f", another word {n - C[k, room, w, 'done'] - C[k, room, w, 'middle']}" if n - C[k, room, w, "done"] - C[k, room, w, "middle"] else "") for w in ("built", "yours")))
    for (k, l, o, room, w), r in zip(J, R):
        if w == "yours" and r != ("done" if "whole" in k else "middle"): print("   ", room, k, "|", l, "|", r)
