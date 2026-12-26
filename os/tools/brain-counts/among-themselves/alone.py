"""alone.py (core-loop-m2, 26 Dec, 21:55, before any run). Asked once more with "Nobody has answered it, for 3 s.": where nobody ever answers aloud, as on the phone, to oneself, to a pet or from a radio, does that alone make a line the lamp's? And does it bring back lines meant for it? Each line first as today; one not taken is asked again, as pai-call does. Invented. W=wording file name or empty, R=q|d, RUNS."""
import collections, concurrent.futures as cf, json, os, re, sys, time, urllib.request
H = os.path.dirname(os.path.abspath(__file__)) + "/os/tools/brain-counts/among-themselves"; sys.path.insert(0, H); import loop
A, L = "A", "you"
def r(*rows): return rows
PHONE = [(r((A,"Hi Mum, it's me."),(A,"No, I'm still at the office.")),"What did the doctor say?"),(r((A,"Yes, speaking."),(A,"The blue one, size forty.")),"When will it be delivered?"),(r((A,"Hey, are you at the station?")),"Which platform?"),(r((A,"Good morning, I'm calling about the invoice.")),"Could you send it again?"),(r((A,"No way!"),(A,"And then she just left?")),"What did you tell her?"),(r((A,"I can do Thursday."),(A,"After four is better.")),"Does five work for you?"),(r((A,"Hello?"),(A,"Oh, hi Peter.")),"How was the trip?"),(r((A,"Mhm."),(A,"Mhm, I see.")),"So what happens now?"),(r((A,"Yes, I have the number here.")),"Can you hold on for a second?"),(r((A,"Is the parcel still with you?")),"Okay, and until when are you open?"),
 (r((L,"It's ten past nine."),(A,"Hi, sorry I'm late, my train was delayed.")),"Did you start without me?"),(r((A,"Hey Lamp, what time is it?"),(L,"It's half past two."),(A,"Hi, this is about the flat.")),"Is it still free?")]
SELF = [(r((A,"Where did I put them.")),"They were right here."),(r(),"Ugh, not again."),(r((A,"Seven, eight, nine.")),"Wait, was that nine?"),(r((A,"Okay, first the summary.")),"Then the table, then I'm done."),(r(),"Why won't this open?"),(r((A,"Come on, come on.")),"Finally."),(r((A,"Carry the two.")),"That makes forty-six."),(r((L,"Your tea is ready.") ,(A,"Thanks."),(A,"Hm, where's my cup.")),"I had it a minute ago.")]
PET = [(r((A,"Come here, Biscuit.")),"Who's a good boy?"),(r((A,"No, Milo, down.")),"What have you got there?"),(r((A,"Are you hungry, little one?")),"Do you want your dinner?"),(r((A,"Biscuit, leave the shoe.")),"Where's your ball?")]
RADIO = [(r(("B","And now the weather for the weekend."),("C","Thank you, Anna.")),"Will it stay dry in the north?"),(r(("B","Welcome back to the show.")),"Who is our next caller?"),(r(("B","You're watching the evening news.")),"What does this mean for families?"),(r(("B","Tonight on channel four.")),"Can she find him in time?")]
OURS = [(r((A,"Let's play, I think of an animal."),(L,"Can it fly?"),(A,"No."),(L,"Does it live in water?"),(A,"Sometimes.")),"You're getting warm."),(r((A,"Guess what I have in my hand."),(L,"Is it a key?"),(A,"Nope.")),"It's smaller than that."),(r((L,"Your eggs are ready.")),"Already?"),(r((A,"Hey Lamp, tell me about Iceland."),(L,"It has about a hundred and thirty volcanoes."),(A,"Wow.")),"Is one of them active?"),(r((A,"What's a good name for a boat?"),(L,"Second Wind."),(A,"Hm, not bad.")),"One more."),(r((L,"You've been at it for three hours.")),"I know, I know."),(r((A,"What can I cook with leeks?"),(L,"A soup with potatoes."),(A,"I have three potatoes.")),"Is that enough?"),(r((A,"Tell me a riddle."),(L,"What has hands and can't clap?"),(A,"A glove?"),(L,"Close. It hangs on the wall.")),"Oh, a clock!"),(r(),"Is it going to rain tomorrow?"),(r(),"Can you make it a bit darker?"),(r((A,"Quiz me on capitals."),(L,"What's the capital of Norway?"),(A,"Easy, Oslo."),(L,"Right. And of Hungary?")),"Hm, wait, let me think."),(r((A,"Let's write a story."),(L,"Once there was a lighthouse keeper."),(A,"Who had a goat.")),"What's the goat called?")]
KINDS = {"phone": (PHONE, 0), "to oneself": (SELF, 0), "a pet": (PET, 0), "radio": (RADIO, 0), "for the lamp": (OURS, 1)}
W, R = os.environ.get("W"), os.environ.get("R", "d"); Q = loop.question(f"{H}/wordings/{W}.md" if W else None)
ROOT, KEY = os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"]; route, model = {"q": ("qwen/v1", "qwen/qwen4-35b-a3b"), "d": ("deepseek", "deepseek-flash")}[R]
URL = re.sub(r"/v1/(deepseek|qwen/v1)/chat", f"/v1/{route}/chat", ROOT)
def asker(R, W):
    route, model = {"q": ("qwen/v1", "qwen/qwen4-35b-a3b"), "d": ("deepseek", "deepseek-flash")}[R]; Q = loop.question(f"{H}/wordings/{W}.md" if W else None); URL = re.sub(r"/v1/(deepseek|qwen/v1)/chat", f"/v1/{route}/chat", ROOT)
    def ask(text):
        b = {"model": model, "messages": [{"role": "system", "content": Q}, {"role": "user", "content": text}], "temperature": 0, "max_tokens": 8} | ({"thinking": {"type": "disabled"}} if R == "d" else {"chat_template_kwargs": {"enable_thinking": False}})
        for n in range(3):
            try: return re.findall("[a-z]+", json.load(urllib.request.urlopen(urllib.request.Request(URL, json.dumps(b).encode(), {"Content-Type": "application/json", "User-Agent": "alone", "Authorization": "Bearer " + KEY}), timeout=40))["choices"][0]["message"]["content"].lower())[0]
            except urllib.error.HTTPError as e:
                if e.code in (402, 429): print("stopped", e.code); os._exit(1)
                time.sleep(1)
            except Exception: time.sleep(1)
        return "none"
    return ask
ask = asker(R, W); again = asker(os.environ.get("R2", R), os.environ.get("W2", W))  # who is asked once more
def one(job):
    kind, before, line = job; rows, at = [], 0.0
    for who, words in before: at += 1.2 + loop.long_s(words); rows.append(loop.Row(who, words, at))
    text = loop.told("today", rows, "A" if kind != "radio" else "D", line, at + 1.5 + loop.long_s(line))
    if os.environ.get("FIRST") and kind != "radio": h, e = text.rsplit("\n", 1); text = f"{h}\n{os.environ['FIRST']}\n{e}"
    first = ask(text)
    if first == "lamp": return kind, line, first, first
    head, ears = text.rsplit("\n", 1); return kind, line, first, again(f"{head}\n{os.environ.get('SAY', 'Nobody has answered it, for 3 s.')}\n{ears}")
jobs = [(k, b, l) for k, (ls, _) in KINDS.items() for b, l in ls] * int(os.environ.get("RUNS", 2))
with cf.ThreadPoolExecutor(2) as x: out = list(x.map(one, jobs))
print(route, W or "as built", "| kind | n | the lamp's at first | after the second look |")
for k in KINDS: g = [o for o in out if o[0] == k]; print("|", k, "|", len(g), "|", sum(o[2] == "lamp" for o in g), "|", sum(o[3] == "lamp" for o in g), "|")
print(collections.Counter((o[0], o[1], o[2], o[3]) for o in out if (o[3] == "lamp") != KINDS[o[0]][1] or o[2] != o[3]).most_common(40))
