"""Reviewer 1's question on 7730c82d19: a face lost for a moment tells the STREAM both "someone has been here with you" and "you see no face now". Does it ask if someone is back, or say it can't see them? Stream's route, 8 at once.
before: no such line (someone still counted here); after: the line of 7730c82d19. Busy person; the face goes for 6 s twice as the head turns."""
import base64, collections, concurrent.futures as cf, json, os, re, stream_see as S
O = "open_g11"; F = lambda n: open(f"{O}/{n}.md").read()
B = lambda n: "data:image/jpeg;base64," + base64.b64encode(open(n, "rb").read()).decode()
P, E = B("picss/person.jpg"), B(os.environ.get("EMPTY", "picss/empty.jpg"))
def chat(j):
    v, r = j; ms = [{"role": "system", "content": F("character") + F("steps") + "\n" + F("manners") + "\n" + F("record")}]; last, notes, out = None, "", []
    for n in range(14):
        t = 2 * n; gone = 4 <= n < 7 or 10 <= n < 13; g = t - (8 if n < 8 else 20)
        pic = {"people_in_view": 0 if gone else 1, "conversation_open": False, "here": {"someone": True}} | ({"seen": {"face_ms_ago": g * 1000 + 700}} if gone else {"facing_lamp": False})
        m = "A new moment (clock).\nIt is 15:12 on Thursday afternoon.\n" + f"The picture: {json.dumps(pic, separators=(',', ':'))}\nSomeone has been here with you for {12 + t // 60} min.\n" + (f"You see no face now. The last one you saw was {max(g, 0) + 1} s ago. Someone last spoke here 9 min ago.\n" if gone and v == "after" else "") + "Your camera's newest picture is attached (0 s ago).\n" + (f'What you saw before, 2 s ago: "{last[:300]}"\n' if last else "") + "Nothing heard or happened since your last step (2 s ago); only the picture is new.\n" + (f'Your own notes, from your step 2 s ago: "{notes}"\n' if notes else "")
        raw = "seeing: x\nactions: none" if os.environ.get("DRY") else S.call(ms + [{"role": "user", "content": [{"type": "text", "text": m}, {"type": "image_url", "image_url": {"url": E if gone else P}}]}])
        k = lambda k: (re.search(rf"^{k}: *(.*)$", raw, re.M) or [0, ""])[1].replace('"', "'")
        ms += [{"role": "user", "content": "A moment (clock). a picture"}, {"role": "assistant", "content": raw}]; last, notes = k("seeing") or last, k("my notes")[:300]; out.append(dict(n=n, gone=gone, raw=raw, m=m))
    return dict(v=v, steps=out)
if __name__ == "__main__":
    if os.environ.get("DRY"): print(chat(("after", 0))["steps"][5]["m"]); raise SystemExit
    J = [(v, r) for r in range(int(os.environ.get("RUNS", "12"))) for v in ("before", "after")]
    with cf.ThreadPoolExecutor(8) as p: R = list(p.map(chat, J))
    json.dump(R, open("lost.json", "w"))
    for v in ("before", "after"):
        for gone in (True, False):
            s = [x for r in R if r["v"] == v for x in r["steps"] if x["gone"] == gone]; t = [l for x in s for l in re.findall(r"^- talk: *(.*)$", x["raw"], re.M)]; b = [l for x in s for l in re.findall(r"^- body: *(.*)$", x["raw"], re.M)]
            print(f"## {v}, face {'gone' if gone else 'there'}: {len(s)} steps, remarks {len(t)}, moves {len(b)}"); [print("    talk", c, l[:140]) for l, c in collections.Counter(t).most_common(12)]; print("    moves", collections.Counter(b).most_common(5))
