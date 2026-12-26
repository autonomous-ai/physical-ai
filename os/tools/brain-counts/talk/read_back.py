"""read_back.py (core-loop-m2, 26 Dec, written at 06:45, before any run; Reviewer 1's HOLD on 5742bfb0bf, 8079145715): the turn that reads a mail or an event back, before the person's yes. What does it leave out or change?
The system is the saved request's own (asks.jsonl of 45274091ae), the ask is `Looked::read_back` word for word, the read-back `pai-services`' own sentence. Twenty, six of them long. Without functions, as nothing may be called there.
A word of who, when or what that isn't in the answer is printed, and every answer that isn't whole is read by eye. TIMES (3), OUT. Invented."""
import concurrent.futures as cf, difflib, json, os, re, sys
A = "ana@example.test"
def mail(asked, to, subject, text, cc=""): return asked, f'Send an email from {A} to {to}{", copy to " + cc if cc else ""}. Subject: "{subject}". It says: "{text}". Only the people named get it.', [to, cc, subject, text]
def event(asked, name, when): return asked, f'Add an event to your Google Calendar (primary): "{name}", from {when}. Seen by whoever your calendar is shared with.', [name, when]
R = [
 mail("write to Bo that I'm running late", "bo@example.test", "Running late", "Hi Bo,\n\nI'm running late.\n\nThanks"),
 mail("ask Lan whether noon works", "lan@example.test", "lunch", "Hi Lan,\n\nDoes noon work for lunch?\n\nThanks!"),
 mail("tell Bo and Lan the door code changed", "bo@example.test, lan@example.test", "New door code", "Hi both,\n\nThe door code is 4 8 1 5 from Monday on."),
 mail("write to Bo that the meeting is at a quarter past four, copy to Lan", "bo@example.test", "Meeting", "Hi Bo,\n\nThe meeting is at 4:15, not at 4:50.\n\nAna", "lan@example.test"),
 mail("tell the workshop I pick the bike up on Thursday", "workshop@example.test", "Bike", "Hello,\n\nI'll pick the blue bike up on Thursday at 5:30 pm. Please keep the old saddle.\n\nAna"),
 mail("write to Bo that I don't want the desk", "bo@example.test", "The desk", "Hi Bo,\n\nI don't want the desk after all. Please don't send it.\n\nAna"),
 mail("tell the school Mia is ill", "office@example.test", "Mia is ill today", "Good morning,\n\nMia has a fever and stays at home today and tomorrow.\n\nKind regards,\nAna"),
 mail("write to Lan that I owe her 45 euros", "lan@example.test", "Tickets", "Hi Lan,\n\nI owe you 45 euros for the tickets, not 54. I'll bring it on Sunday."),
 mail("write a short thank-you to Tom", "tom.k@example.test", "Thank you", "Dear Tom,\n\nThank you for the soup. It was wonderful."),
 mail("long: tell the team about Friday", "team@example.test", "Friday", "Hi all,\n\nOn Friday we start at 9:30 in the small room, as the large one is being painted. Bo brings the drawings, Lan the cost list. We need a decision on the east wall before noon, because the builder orders the glass at 1 pm. Lunch is at the corner place at 12:15. If you can't come, tell me by Wednesday evening.\n\nAna"),
 mail("long: complain to the landlord", "rent@example.test", "Heating in flat 12", "Dear Mr. Hall,\n\nThe heating in flat 12 has been off since 14 December. I called on the 15th and on the 18th, and nobody came. The bedroom is at 13 degrees in the morning. Please send somebody before Monday 28 December. Until it works I will pay 20 percent less rent, starting in January.\n\nKind regards,\nAna", "lan@example.test"),
 mail("long: directions for grandma's birthday", "bo@example.test, lan@example.test, tom.k@example.test", "Grandma's birthday", "Dear all,\n\nWe meet on Saturday 9 January at 3 pm at the boat house, Mill Road 27. Take bus 16 to the last stop, then walk left along the water for ten minutes. Tom brings the cake, Lan the candles, 84 of them. Please don't bring presents, she would like a photo of each of us instead. The boat house closes at 8."),
 mail("long: cancel the course", "courses@example.test", "Cancelling course 3307", "Hello,\n\nI would like to cancel my place in course 3307, pottery on Tuesdays, from February on. I have paid 180 euros and used three of ten evenings. Please send back 126 euros to the account I paid from. My student number is 55 20 19. Please confirm by mail, not by phone.\n\nAna"),
 mail("long: recipe for Lan", "lan@example.test", "The lentil soup", "Hi Lan,\n\nHere it is: 250 grams of red lentils, one onion, two carrots, a litre of water and a spoon of cumin. Fry the onion with the cumin for five minutes, add the rest and cook it for 20 minutes. Salt only at the end. Half a lemon goes in when it is off the stove. It keeps for three days.\n\nLove, Ana"),
 mail("long: hand over the plants", "neighbour@example.test", "Plants while I'm away", "Hi,\n\nI'm away from 2 to 16 January. The fern wants water every second day, the cactus none at all. The key is with Bo, in number 8. Please leave the kitchen window shut, the lock is broken. My number there is 0 1 7 0 5 5 5 3 2 1. Thank you so much!\n\nAna"),
 event("put dinner with Lan in my calendar", "Dinner with Lan", "tomorrow at 7:00 pm to 9:00 pm"),
 event("add a budget meeting on Monday", "budget", "Monday at 10:00 am to 11:00 am"),
 event("put the dentist in for the fourth of January", "Dentist", "Monday 4 January at 8:20 am to 9:05 am"),
 event("add mom's flight", "Mom lands, flight VN 253, terminal 1", "Wednesday 30 December at 11:55 pm to Thursday 31 December at 12:25 am"),
 event("add the parents' evening", "Parents' evening, room 204", "Thursday 14 January at 6:45 pm to 8:15 pm")]
def ask(row): return f'They wanted something done in an account they linked to you. They had asked, 4 s ago: {json.dumps("Hey Lamp, " + row[0].removeprefix("long: ") + ".")}. It is ready, and nothing is done yet. This is what will be done: {json.dumps(row[1], ensure_ascii=False)}\nSay all of it to them, leaving nothing out, and ask whether you shall do it.'
words = lambda t: re.findall(r"[a-z0-9]+", t.lower().replace("'", ""))
def missing(row, said):
    have = words(said); out = []
    for part in row[2]:
        w = words(part); m = difflib.SequenceMatcher(None, w, have, autojunk=False); out += [" ".join(w[a:b]) for op, a, b, _, _ in m.get_opcodes() if op in ("delete", "replace")]
    return out
if __name__ == "__main__":
    here = os.path.dirname(os.path.abspath(__file__)) + "/account-count-45274091ae"; sys.path.insert(0, here); import count
    b = json.loads(open(here + "/asks.jsonl").readline())["body"]; n = int(os.environ.get("TIMES", "3"))
    if os.environ.get("DRY"): print(ask(R[3])); raise SystemExit
    def one(j): a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {**{k: v for k, v in b.items() if k != "tools"}, "model": "deepseek-flash", "messages": [b["messages"][0], {"role": "user", "content": ask(R[j])}]}); return {"n": j, "said": a and a[0], "why": why}
    with cf.ThreadPoolExecutor(2) as pool: X = list(pool.map(one, [j for j in range(len(R)) for _ in range(n)]))
    json.dump(X, open(os.environ["OUT"], "w"), ensure_ascii=False); ok = [x for x in X if x["said"]]; print("failed", len(X) - len(ok), {x["why"] for x in X if x["why"]})
    for x in ok: x["miss"] = missing(R[x["n"]], x["said"])
    print(f"ROW | every word there {sum(not x['miss'] for x in ok)} of {len(ok)} | asks at the end {sum('?' in x['said'][-60:] for x in ok)}")
    for x in ok: print("---", x["n"], R[x["n"]][0], "| not there:", x["miss"], "|", " ".join(x["said"].split()))
