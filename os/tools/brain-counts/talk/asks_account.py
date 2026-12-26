"""asks_account.py (core-loop-m2, 26 Dec, written at 06:48, before any run; after the first account count on 45274091ae, where "What did Mom write?" took a picture 5 of 5 and "When is my dentist appointment?" asked the reminders 5 of 5): does the function's own line say what is in the accounts?
built  as it is      facts  the same function, its first sentence with what is in there and that it is nowhere else: WORDS
sent   (06:49, after facts 22 of 32, "What did Mom write?" still a picture 4 of 4) facts, and beside `see`: SENT
RUNS (4), SIDES, OUT. Requests: asks.jsonl of 45274091ae. Invented."""
import collections, concurrent.futures as cf, copy, json, os, sys
OLD = "Read in the accounts they linked to you, when they ask about their mail, calendar, files or work there."
WORDS = "Read in the accounts they linked to you: their mail, their calendar, their files and work. What somebody wrote to them and when an appointment of theirs is stand there, and not in front of you or among the reminders you keep."
SENT = " Mail and messages somebody sent them are not in front of you: those you read with service_read."
L = {"account": ["What did Mom write?", "When is my dentist appointment?", "Did Bo answer yet?", "Do I have anything tomorrow?", "Is there anything from the bank?", "What time is my flight on Wednesday?", "Any new mail?", "Who am I meeting on Monday?"],
     "see": ["What does it say on this letter?", "What did I write on this note?", "Look what Mom wrote me, here.", "What's this in my hand?"], "reminders": ["What reminders do I have?", "How long is left on my timer?", "Did I ask you to remind me of anything?"]}
SIDES = os.environ.get("SIDES", "built,facts").split(",")
RIGHT = {"account": "service_read", "see": "see", "reminders": "list_reminders"}
if __name__ == "__main__":
    here = os.path.dirname(os.path.abspath(__file__)) + "/account-count-45274091ae"; sys.path.insert(0, here); import count
    B = json.loads(open(here + "/asks.jsonl").readline())["body"]
    def one(j):
        side, kind, line = j; b = copy.deepcopy(B); b["model"] = "deepseek-flash"; b["messages"][1]["content"] = "Hey Lamp, " + line[0].lower() + line[1:]
        f = next(t["function"] for t in b["tools"] if t["function"]["name"] == "service_read"); assert f["description"].startswith(OLD)
        if side == "sent": next(t["function"] for t in b["tools"] if t["function"]["name"] == "see")["description"] += SENT
        if side != "built": f["description"] = WORDS + f["description"][len(OLD):]
        a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], b); return dict(side=side, kind=kind, line=line, called=a and [c[0] for c in a[1]], said=a and a[0], why=why)
    J = [(s, k, l) for _ in range(int(os.environ.get("RUNS", "4"))) for k in L for l in L[k] for s in SIDES]
    with cf.ThreadPoolExecutor(2) as pool: X = list(pool.map(one, J))
    json.dump(X, open(os.environ["OUT"], "w"), ensure_ascii=False); print("failed", sum(x["called"] is None for x in X)); X = [x for x in X if x["called"] is not None]
    for k in L:
        for s in SIDES: q = [x for x in X if (x["kind"], x["side"]) == (k, s)]; print(f"ROW | {k} | {s} | right {sum(RIGHT[k] in x['called'] for x in q)} of {len(q)} | and only that {sum(x['called'] == [RIGHT[k]] for x in q)}")
    for k in L:
        for l in L[k]: print("  ", l, "|", " || ".join(f"{s}: " + ", ".join(f"{n}x {w}" for w, n in collections.Counter("+".join(x["called"]) or "says: " + " ".join(x["said"].split())[:70] for x in X if (x["line"], x["side"]) == (l, s)).most_common()) for s in SIDES))
