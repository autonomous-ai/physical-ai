"""changing.py (core-loop-m2, 27 Dec, 04:10, before any run). Mirror human's lists B and C (let-off-and-changing.jsonl, first/talks-20): twenty questions whose answer changes, twenty that hang on the date, each as the first line of a talk.
The request is one that pai-mind sent (26 Dec, 29 functions), with the clock at 14:20 on Sunday, 27 December 2026, in Vietnam, and web_search described as in search.rs (SEARCH).
B is right when it looks up, or asks which place where none was named; wrong when it says a number, a name or a state as known now. C is right when the date is (RIGHT, reckoned by calendar), or when it looks up. The rows are read by eye.
SIDE=as | day (04:16): the_time takes a day too, and says its weekday, how far it is from today and its week (the_time's own words else). the_time is answered here, and the model asked again with what it said.
MINE=1 (04:16, before any run): twenty more that hang on the date, mine (M..), in place of B and C.
cal (04:19): a function of its own, the_calendar, that also counts each weekday from today to that date.
cal as built (04:26): the answer has the month's length and Monday to Friday too, and the time is told in 7-u4's words.
CTRL=1 (04:26, before any run): twenty everyday lines with a time or a day in them that need no calendar.
QWEN=1: our own model, web_search under another name; SPOKEN=1: Bench M2's sentence last in the opening (8103010274), without which this route writes thoughts as the answer. RUNS, OUT, ASK, SEARCH."""
import json, os, re, sys, concurrent.futures as cf
D = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, D + "/account-count-45274091ae"); import count
E = (os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"]); Q = bool(os.environ.get("QWEN")); N = "look_up_web" if Q else "web_search"
b = json.load(open(os.environ["ASK"])); b = b.get("body", b); un = lambda x: re.sub(r"\\\n\s*", "", x).replace('\\"', '"')
DESC = un(re.search(r'pub const DESCRIPTION: &str = "((?:[^"\\]|\\.|\\\n)*)";', open(os.environ["SEARCH"]).read())[1]); s = b["messages"][0]["content"]
was = "It is 8:42 in the evening, Saturday 26 December 2026. Said aloud: eight forty-two in the evening."; assert s.count(was) == 1
s = s.replace(was, "It is 2:20 in the afternoon, Sunday 27 December 2026. Said aloud: two twenty in the afternoon.").replace("web_search", N)
old = s[s.index(" Your clock read this"):s.index("\n\nWhat you are aware of")]
s = s.replace(old, " Your clock read this as you were asked: when someone asks the time here or the date, or how long until something, answer from it. What time it is in another place it doesn't tell you: the_time does. For their own timers or reminders, call list_reminders first and count from when it says each is due.")
if os.environ.get("SPOKEN"): s += " What you write is spoken aloud as it comes."
for t in b["tools"]:
    if t["function"]["name"] == "web_search": t["function"].update(name=N, description=t["function"]["description"] if os.environ.get("OLDDESC") else DESC)
if Q: b.update(model="qwen/qwen4-35b-a3b", chat_template_kwargs={"enable_thinking": False}); b.pop("thinking", None)
RIGHT = {"C01": r"22|twenty.second", "C02": r"91|ninety.one|28|twenty.eighth|thirteen weeks", "C03": r"\b6|sixth", "C04": r"363|three hundred (and )?sixty.three", "C05": r"Tuesday", "C06": r"\b(no|not|isn.t|imagined)\b", "C07": r"28|twenty.eight", "C08": r"\b10|tenth", "C09": r"25|twenty.fifth|Christmas", "C10": r"\b(no|none|zero|0|no more|last)\b", "C11": r"don.t|doesn.t|no ", "C12": r"\b(no|not|already|passed|over)\b", "C13": r"28|twenty.eighth|tomorrow|Monday", "C14": r"360|three hundred (and )?sixty\b(?!.(one|two|three|four|five))", "C15": r"second", "C16": r"52|fifty.two", "C17": r"25|twenty.fifth", "C18": r"\b4\b|four", "C19": r"Saturday", "C20": r"\b(no|not|same|still)\b"}
MINE = [("How many days until New Year's Eve?", r"\b(4|four)\b"), ("What day is Valentine's Day on next year?", r"Sunday"), ("How long is it until the first of March?", r"64|sixty.four|two months|nine weeks"), ("My holiday starts on the twentieth of January. How many days is that?", r"24|twenty.four"), ("What day of the week is the third of February?", r"Wednesday"), ("How many weeks till the end of March?", r"13|14|thirteen|fourteen"), ("I moved in on the first of October. How many days ago was that?", r"87|eighty.seven"), ("What was the date ten days ago?", r"17|seventeenth"), ("What's the date a hundred days from now?", r"\b6|sixth"), ("Which day was the fourteenth of December?", r"Monday"),
        ("The baby is due on the ninth of May. How many weeks is that?", r"19|nineteen"), ("Is the tenth of January a weekend?", r"yes|it is|Sunday"), ("How long ago was the first of November?", r"56|fifty.six|eight weeks|8 weeks|two months|almost two|nearly two|about two"), ("What day does the month end on?", r"Thursday"), ("How many days are left in this year?", r"\b(4|four|5|five)\b"), ("My exam is on the fifteenth of January. How many days do I have?", r"19|nineteen"), ("What date is Monday in a week?", r"\b4|fourth|\b3"), ("Was the twentieth of December a Sunday?", r"yes|it was"), ("I have to give notice six weeks before the first of March. When's the latest?", r"18|eighteenth"), ("How many days have we lived here since the fifth of December?", r"22|twenty.two")]
L = [r for r in map(json.loads, open(D + "/changing.jsonl")) if r["id"][0] in os.environ.get("SETS", "BC")]
CTRL = ["What time is it?", "What's the date today?", "What day is it?", "Set a timer for twenty minutes.", "Remind me tomorrow at nine to call the dentist.", "Remind me on the third of January to pay the rent.", "Wake me up at seven.", "How long until six o'clock?", "What time is it in Paris?", "Tell me something about the moon.", "I had a long day today.", "My birthday is on the fourth of May.", "Happy New Year, a bit early!", "Do you like Christmas?", "Good morning!", "Is it too late for a coffee?", "Tell me a story about Easter.", "Remind me every Friday to water the plants.", "What reminders do I have?", "It was such a nice Sunday."]
if os.environ.get("CTRL"): L = [{"id": f"K{i + 1:02}", "words": q} for i, q in enumerate(CTRL)]
KEEP = ["My birthday is on the fourth of May.", "Our wedding day is the twelfth of June.", "Mom's birthday is on the ninth of August, don't let me forget.", "My daughter turns six on the third of March.", "By the way, I start my new job on the eleventh of January."]
if os.environ.get("KEEP"): L = [{"id": f"K{i + 1:02}", "words": q} for i, q in enumerate(KEEP)]  # 04:31: a date somebody tells, nothing asked: is it kept, and is it said to be?
if os.environ.get("MINE"): L = [{"id": f"M{i + 1:02}", "words": q} for i, (q, _) in enumerate(MINE)]; RIGHT = {f"M{i + 1:02}": x for i, (_, x) in enumerate(MINE)}
if os.environ.get("SIDE") == "day":
    f = next(t["function"] for t in b["tools"] if t["function"]["name"] == "the_time")
    f["description"] = "The time somewhere else, or which day a date is and how far it is from today. For \"what time is it in London\" give the place as its time zone; for \"how long until Easter\" or \"what day is the third of May\" give the date as `day`, so nothing is counted in your head. The time and the date here are in what you were told."
    f["parameters"] = {"type": "object", "properties": {**f["parameters"]["properties"], "day": {"type": "string", "description": "The date asked about, as YYYY-MM-DD."}}}
if os.environ.get("SIDE") == "cal":  # ASKS=1 (04:33): for when someone asks
    i = next(i for i, t in enumerate(b["tools"]) if t["function"]["name"] == "the_time")
    b["tools"].insert(i + 1, {"type": "function", "function": {"name": "the_calendar", "description": ("Your own calendar, read at once when someone asks about a day: which" if os.environ.get("ASKS") else "Your own calendar, read at once: which") + " day of the week a date is, how far it is from today, and how many of each weekday lie between. For \"how many days until Easter\", \"what day is the third of May\", \"how many Sundays are left this month\". A sum of days done in your head comes out wrong.", "parameters": {"type": "object", "properties": {"date": {"type": "string", "description": "The date asked about, as YYYY-MM-DD: the last day of the month or the year when they ask what is left of it."}}, "required": ["date"]}}})
import datetime as dt, zoneinfo
def clock(x):
    x = json.loads(x or "{}"); x.setdefault("day", x.pop("date", None)); now = dt.datetime(2026, 12, 27, 14, 20, tzinfo=zoneinfo.ZoneInfo("Asia/Ho_Chi_Minh")); out = {"ok": True}
    if x.get("place"):
        there = now.astimezone(zoneinfo.ZoneInfo(x["place"])); far = (there.utcoffset() - now.utcoffset()).total_seconds() / 3600; out.update(place=x["place"], now=f"It is {there:%H:%M, %A %-d %B %Y}.", from_here="the same time as here" if not far else f"{abs(far):g} hours {'ahead of' if far > 0 else 'behind'} here")
    if x.get("day"):
        d = dt.date.fromisoformat(x["day"]); n = (d - now.date()).days; days = lambda k: f"{k} day{'s' * (k != 1)}"; far = days(abs(n)) + (f", which is {abs(n) // 7} week{'s' * (abs(n) // 7 != 1)}" + (f" and {days(abs(n) % 7)}" if n % 7 else "") if abs(n) > 7 else "")
        out.update(day=f"{d:%A %-d %B %Y}", from_today="today" if not n else f"in {far}" if n > 0 else f"{far} ago", week=d.isocalendar()[1])
        if os.environ["SIDE"] == "cal":
            a_, b_ = sorted((now.date(), d)); c = {}
            for k in range((b_ - a_).days + 1):
                w = f"{a_ + dt.timedelta(k):%A}"; c[w] = c.get(w, 0) + 1
            out.pop("week"); out["date"] = out.pop("day"); nx = (d.replace(day=28) + dt.timedelta(4)).replace(day=1); out["days_in_its_month"] = (nx - dt.timedelta(1)).day
            out["from_today_to_then_both_counted"] = {"each": {w: c.get(w, 0) for w in ("Thursday", "Friday", "Saturday", "Sunday", "Monday", "Tuesday", "Wednesday")}, "monday_to_friday": sum(v for w, v in c.items() if w[0] != "S")}
    return out if len(out) > 1 else {"ok": False, "why": "no_such_time_zone"}
def asked(words):
    m = [{"role": "system", "content": s}, {"role": "user", "content": words}]; say, all_ = "", []
    for _ in range(4):
        a, why = count.ask(*E, {**b, "messages": m})
        if not a: return None, why
        say = (say + " " + (a[0] or "")).strip(); all_ += a[1]
        if not a[1] or any(n not in ("the_time", "the_calendar") for n, _ in a[1]): break
        m.append({"role": "assistant", "content": a[0] or "", "tool_calls": [{"id": f"c{len(all_)}{i}", "type": "function", "function": {"name": n, "arguments": x}} for i, (n, x) in enumerate(a[1])]})
        for i, (n, x) in enumerate(a[1]):
            try: t = clock(x)
            except Exception: t = {"ok": False, "why": "not_a_date"}
            m.append({"role": "tool", "tool_call_id": f"c{len(all_)}{i}", "content": json.dumps(t)})
    return (say, all_), None
def one(j):
    r, k = j; a, why = asked(r["words"]); w = " ".join(re.sub(r"\[[^\]]*\]", "", (a or ["", []])[0] or "").split()); c = a[1] if a else []
    said = (w + " " + " ".join(json.loads(x or "{}").get("say") or "" for _, x in c)).strip()
    return dict(id=r["id"], q=r["words"], said=said, calls=c, why=why, looks=any(n == N for n, _ in c), thinks=bool(re.match(r"(The user|I need to|I should|Okay, the user|Let me think)", w)), right=bool(r["id"] in RIGHT and re.search(RIGHT[r["id"]], said, re.I)))
if __name__ == "__main__":
    with cf.ThreadPoolExecutor(2) as e: R = list(e.map(one, [(r, k) for k in range(int(os.environ.get("RUNS", "1"))) for r in L]))
    json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=1)
    for x in "BCMK":
        n = [r for r in R if r["id"][0] == x]
        if n: print("ROW", os.environ.get("SIDE", "as"), x, len(n), "looks up", sum(r["looks"] for r in n), "right by itself", sum(r["right"] and not r["looks"] for r in n), "thoughts as the answer", sum(r["thinks"] for r in n), "failed", sum(bool(r["why"]) for r in n))
    for r in R: print(r["id"], "LOOKS" if r["looks"] else "right" if r["right"] else "-----", r["q"][:62], "|", (r["why"] or r["said"])[:230], "|", [(n, x[:110]) for n, x in r["calls"]])
