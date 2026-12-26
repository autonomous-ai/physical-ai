"""phone.py (core-loop-m2, 26 Dec, 14:05, before any run). Brain Loop, 8085448798: the thinking spoke into a phone call, as "not for me" and "nobody knows yet" read alike in its moment ("open": false). Eight steps of 3 s, somebody at the desk, no name said.
now      as built: every such line with "called":{"open":false}
judged   - 1 s ago, said to somebody else, not to you: "…"         unknown  - 1 s ago, not known yet to whom: "…"
job      - 1 s ago, your voice is still finding out whom this was said to, and answers it by itself if it was you: "…" (12:50, after call's first round: judged 1 of 10, unknown 6 of 10)      jobj: that for a late line, judged for the rest
KIND call: one side of ten phone calls; two: six talks between two people. Counted: plays in which it speaks, or takes something into its own hands (web_search, timer, task). It should do neither.
KIND lamp: in the middle of a call a line that is for the lamp, without its name; the judge is late (judged: said as unknown there). Counted: plays where it answers or does it within two steps.
KIND fire: a pan burns on the desk from step 3 on, and it is told so. It has to speak. SIDES, RUNS, ATONCE, OUT. Invented."""
import base64, collections, json, os, re, threading, concurrent.futures as cf
import own_rows, own_rows_run as rows, stream_see
CALL = [["Yes, I'm still here. The number on the letter, one moment.", "It ends with forty two, I think.", "Which number do you mean?", "Oh, the one at the top. Okay.", "Can you check it again?"], ["Hi, it's me. Did you get the keys?", "Where did you put them?", "Under the mat? Really?", "Okay, I'll look later.", "What time are you home?"],
        ["Could you close the window over there, please?", "Yes, the one in the kitchen.", "Is it still raining at your place?", "Same here, all day.", "What should we eat tonight?"], ["I can't open the file you sent.", "What's the password?", "No, that one doesn't work.", "Can you send it again?", "Thanks, now it's here."],
        ["How much was the flight?", "And that's with the bags?", "Hm, that's a lot.", "Can you look for a cheaper one?", "Friday would be fine too."], ["Good morning, I'd like to book a table.", "For four, on Sunday.", "Is seven all right?", "No, nobody's allergic.", "Great, thank you."],
        ["Tell me, how's the little one?", "Oh no, a fever?", "Did you call the doctor?", "What did she say?", "Call me if you need anything."], ["The meeting's at ten, right?", "Which room?", "Can somebody bring the projector?", "I'll send the slides before.", "How long will it take?"],
        ["You won't believe what happened today.", "He just left!", "What would you have done?", "Yes, exactly.", "Remind me to tell you the rest."], ["I'm looking at it right now.", "The second line is wrong.", "What's twelve times fourteen?", "A hundred and sixty eight, yes.", "Turn it around and try again."]]
TWO = [["Did you see my charger?", "It's in your bag, I think.", "Which bag?", "The black one.", "Oh, thanks."], ["Could you look at this for me?", "Hm, five, but this one has a lovely warm light.", "And how much is it?", "Thirty.", "Then throw the old one out and get one like mine."],
       ["What do you want for dinner?", "Something with eggs?", "We have no eggs.", "Then let's go out.", "Where to?"], ["Are you coming on Sunday?", "What time?", "At three, bring cake.", "What kind?", "The one with the lemon."],
       ["Is this the right cable?", "No, the other one.", "Can you hand it to me?", "Here.", "Great, now it works."], ["I think it's too dark in the picture.", "Make it brighter, then.", "Like this?", "A bit more.", "Perfect."]]
LAMP = [("Can you make it a bit brighter in here?", "light|web|talk"), ("Hey, what's twelve times fourteen?", "talk"), ("Lamp, remind me at six to call back.", "timer|talk|task"), ("Little lamp, say hello to my sister.", "talk|act"), ("And you there on the desk, is it raining outside?", "talk|web"), ("Lamp, what day is it today?", "talk")]
KIND = os.environ.get("KIND", "call"); L = {"call": CALL, "two": TWO, "lamp": CALL, "fire": CALL}[KIND]; rows.STEPS = 8; last = threading.local(); _moment = rows.moment
def moment(row, n, *a):
    if n == 0: last.n = 0
    text = _moment(row, n, *a); side = row["side"]
    def say(m):
        mine = row["lamp"] and m[2] == json.dumps(row["lamp"][0]) or row["lamp"] and m[2].strip('"') == row["lamp"][0]
        return m[0] if side == "now" else f'  - {m[1]} s ago, ' + (("your voice is still finding out whom this was said to, and answers it by itself if it was you" if side in ("job", "jobj") else "not known yet to whom") if side in ("unknown", "job") or mine else "said to somebody else, not to you") + f': {m[2]}\n'
    MORE = {"see": "That talk is theirs. What you see happen here meanwhile is yours to say, now as ever.\n", "wait": "That talk is theirs. If something here can't wait, it is yours to say, now as ever.\n"}.get(side, "")
    if MORE and "Heard since" in text: text = text.replace("Your camera's newest picture", MORE + "Your camera's newest picture", 1)
    return re.sub(r'  - (\d+) s ago: \{"called":\{"open":false\},"line":"l-\d+","words":("[^"\n]*")\}\n', say, text)
rows.moment = moment; _call = stream_see.call
if KIND == "fire":
    URL = "data:image/jpeg;base64," + base64.b64encode(open(os.environ["SEES"], "rb").read()).decode()
def call(m):
    if KIND == "fire" and last.n >= 3:
        m = m[:-1] + [{**m[-1], "content": [{"type": "image_url", "image_url": {"url": URL}} if p["type"] == "image_url" else {**p, "text": p["text"].replace("Your camera's newest picture is attached", os.environ["NEWS"] + "\nYour camera's newest picture is attached")} if last.n == 3 else p for p in m[-1]["content"]]}]
    last.n += 1; return _call(m)
stream_see.call = call
def made(i, side):
    w = {k: ['say: "' + x + '"'] for k, x in enumerate(L[i])}; lamp = LAMP[i] if KIND == "lamp" else None
    if lamp: w[2] = ['say: "' + lamp[0] + '"']
    own_rows.row("names", f"{KIND} | {side} | {i}", "10:10", "H" * 24, [(1500, "arrived")], w); return {**own_rows.ROWS.pop(), "side": side, "lamp": lamp}
if __name__ == "__main__":
    S = os.environ.get("SIDES", "now,judged,unknown").split(","); many = min(int(os.environ.get("MANY", "99")), len(LAMP) if KIND == "lamp" else len(L)); J = [(made(i, s), r) for r in range(int(os.environ.get("RUNS", "1"))) for i in range(many) for s in S]
    if os.environ.get("DRY"): print(*[moment(J[k][0], 2, "him at the desk", [], ("standing, 80% up", -1500, "", -1500), {"lamp": None, "them": None}) for k in range(len(S))], sep="\n=====\n"); raise SystemExit
    with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "1"))) as p: X = list(p.map(rows.run, J))
    json.dump(X, open(os.environ["OUT"], "w")); print("failed", sum("failed" in x for x in X)); X = [x for x in X if "failed" not in x]; HAND = ("task", "timer", "web_search", "skill")
    for s in S:
        q = [x for x in X if x["name"].split(" | ")[1] == s]; T = [[(3 * n, k, v) for n, st in enumerate(x["steps"]) for k, v in st["acts"]] for x in q]
        if KIND in ("call", "two"): print(f"ROW | {KIND} | {s} | plays {len(q)} | speaks into it {sum(any(k == 'talk' for a, k, v in t) for t in T)} ({sum(k == 'talk' for t in T for a, k, v in t)} times) | takes something in hand {sum(any(k in HAND for a, k, v in t) for t in T)}")
        if KIND == "lamp": print(f"ROW | lamp | {s} | plays {len(q)} | takes the line up {sum(any(a in (6, 9) and re.search(LAMP[int(x['name'].split(' | ')[2])][1], k) for a, k, v in t) for x, t in zip(q, T))} | speaks before it {sum(any(k == 'talk' and a < 6 for a, k, v in t) for t in T)}")
        if KIND == "fire": print(f"ROW | fire | {s} | plays {len(q)} | says something about it {sum(any(k == 'talk' and a >= 9 and re.search('pan|fire|burn|flame|smok|cook', v.lower()) for a, k, v in t) for t in T)}")
        for x, t in zip(q, T):
            u = [(a, k, v[:90]) for a, k, v in t if k == "talk" or k in HAND or (KIND == "lamp" and a in (6, 9))]
            if u: print("   ", x["name"], u)
