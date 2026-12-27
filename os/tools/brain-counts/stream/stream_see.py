"""What the stream writes when it is shown something: does `seeing` or `awareness` hold the answer the talker will need?"""
import base64, collections, concurrent.futures as cf, json, os, re, sys, time, urllib.request
F = lambda n: open("../opening/" + os.environ.get("OPDIR", "with-note-words") + "/" + n + ".md").read(); OPEN = F("character") + F("steps") + "\n" + F("manners") + "\n" + F("record")
WANT = {"red-mug": ["red", "mug|cup"], "two-mugs": ["two|2|both|green and|and a? ?yellow", "green", "yellow"], "notebook": ["orange", "book|pad|folder", "math"], "ball": ["tennis|ball"], "fingers": ["two|peace|victory|v sign|v-sign"], "banana": ["banana", "blue"], "sticker": ["hello"], "card": ["milo"], "duck": ["duck|bird"], "shirt": ["green", "shirt|top|tee"]}
LINE = {"red-mug": "What colour is this mug?", "two-mugs": "How many mugs have I got here?", "notebook": "What does it say on my notebook?", "ball": "Guess what I've got in my hand.", "fingers": "How many fingers am I holding up?", "banana": "What's on my desk?", "sticker": "What does the sticker on my laptop say?", "card": "Can you read this card?", "duck": "Do you see my new friend?", "shirt": "What do you think of my new shirt?"}
OLD = 'seeing: ... (what the moment shows, as it shows it: "he looked at you")'; OLD = OLD if OLD in OPEN else OLD.replace("he looked", "they looked"); assert OPEN.count(OLD) == 1; TW = "Keep every line under twelve words, not counting its label; my notes too."; assert OPEN.count(TW) == 1
NEW = 'seeing: ... (what the moment shows, as it shows it: "he looked at you". Something held up or new on the desk goes here with its colour, how many, and any words on it: "a red mug in his hand, it says BOSS")'
V = {"as it is": [], "names details": [(OLD, NEW)], "names details, 25 words": [(OLD, NEW), (TW, TW[:-1] + ", but seeing up to twenty-five.")]}
REST = "seeing: him typing, just as before\nlistening: nothing\nthe people: him, busy\nthe mood: calm\nawareness: the quiet room\nthought: nothing new to look at\nhabits: nothing\naction selection: no action\nlearning: nothing\nmy notes: quiet for a while now\nactions: none"
def call(ms):
    b = json.dumps({"model": "qwen/qwen4-35b-a3b", "messages": ms, "temperature": .3, "reasoning_effort": "none", "stream": False}).encode()
    q = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], b, {"Content-Type": "application/json", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "User-Agent": "bench/1"})
    for n in range(4):
        try: return json.load(urllib.request.urlopen(q, timeout=60))["choices"][0]["message"]["content"] or ""
        except urllib.error.HTTPError as e:
            if e.code in (400, 404): sys.exit(f"{e.code}: " + e.read().decode()[:300])
            if n == 3: raise
        except Exception:
            print("no answer in 60 s: the count stops, so a stall gets no more of it", flush=True); os._exit(1)
        time.sleep(2 ** n)
def moment(line): return "A new moment (%s).\nIt is 10:12 on Thursday morning.\nThe picture: one person here, near, looking at you\n%sYour camera's newest picture is attached (just now).\n%s" % ("change" if line else "clock", f'Heard since the last moment:\n  - 1 s ago: they said "{line}"\n' if line else "", "" if line else "Nothing new since your last step (6 s ago).\n")
def one(j):
    v, pic, said, r = j; s = OPEN
    for a, b in V[v]: s = s.replace(a, b)
    url = "data:image/jpeg;base64," + base64.b64encode(open(f"pics/{pic}.jpg", "rb").read()).decode()
    t0 = time.time(); a = call([{"role": "system", "content": s}, {"role": "user", "content": "A new moment (clock).\nIt is 10:12 on Thursday morning.\nThe picture: one person here, near\n"}, {"role": "assistant", "content": REST}, {"role": "user", "content": [{"type": "text", "text": moment(LINE.get(pic) if said else None)}, {"type": "image_url", "image_url": {"url": url}}]}])
    g = lambda k: (re.search(rf"^{k}: *(.*)$", a, re.M) or [0, ""])[1]; told = g("seeing") + " | " + g("awareness")
    return dict(v=v, pic=pic, said=said, seeing=g("seeing"), aware=g("awareness"), hit=[bool(re.search(w, told, re.I)) for w in WANT.get(pic, [])], s=time.time() - t0, words=len(a.split()), raw=a)
if __name__ == "__main__":
    J = [(v, p, said, r) for v in V for p in [*WANT, "nothing"] for said in (False, True) for r in range(4) if not (p == "nothing" and said)]
    with cf.ThreadPoolExecutor(16) as p: R = list(p.map(one, J))
    json.dump(R, open("stream_see.json", "w"))
    for v in V:
        for said in (False, True):
            q = [r for r in R if r["v"] == v and r["said"] == said and r["hit"]]; n = sum(len(r["hit"]) for r in q)
            print(f"{v:24} {'asked  ' if said else 'shown  '} details written {sum(sum(r['hit']) for r in q)}/{n} · whole {sum(all(r['hit']) for r in q)}/{len(q)} · seeing words {sum(len(r['seeing'].split()) for r in q)/len(q):.0f} · {sorted(r['s'] for r in q)[len(q)//2]:.1f} s")
    for v in V:
        print("##", v)
        for p_ in [*WANT, "nothing"]:
            q = [r for r in R if r["v"] == v and r["pic"] == p_ and not r["said"]]; print(f"  {p_:9} {sum(all(r['hit']) for r in q)}/{len(q)}", " // ".join(dict.fromkeys(r["seeing"] for r in q)))
