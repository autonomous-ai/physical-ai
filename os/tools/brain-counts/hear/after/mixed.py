"""Sentences that mix Vietnamese and English, as offices do: which reader has them? Made up, a computer's voice, 12 dB over noise. Counts words right, by order.
   mixed.py OUT.jsonl     RELAY_ENV as in tongue2.py"""
import concurrent.futures as cf, difflib, json, sys
from tongue2 import clip, read
MIX = ["Em gửi file cho client chưa?", "Meeting dời sang ba giờ nhé.", "Cái laptop này hết pin rồi.", "Anh check email giúp em với.", "Deadline là thứ sáu tuần này.", "Mình order trà sữa không?", "Cái design này nhìn cũng ok.", "Em update lại slide rồi đó.",
       "Server lại bị down rồi.", "Để anh book phòng họp.", "Hey Lamp, set timer mười phút nhé.", "Hey Lamp, bật nhạc jazz đi.", "Hey Lamp, mở đèn cool white đi.", "Hey Lamp, nhắc anh gọi cho marketing lúc bốn giờ.", "Hey Lamp, weather ngày mai thế nào?"]
W = lambda t: ["".join(c for c in w if c.isalnum()) for w in t.lower().split() if any(c.isalnum() for c in w)]
mean = lambda w: sum(w) / len(w) if w else 0
right = lambda said, got: sum(b.size for b in difflib.SequenceMatcher(None, W(said), W(got), autojunk=False).get_matching_blocks())
ENG = set("file client meeting laptop check email deadline order design ok update slide server down book hey lamp set timer jazz cool white marketing weather".split())
if __name__ == "__main__":
    L = [(970 + i, "mixed", "Linh", t) for i, t in enumerate(MIX)]; C = {l[0]: clip(l[0], *l[2:]) for l in L}
    with cf.ThreadPoolExecutor(2) as p: R = list(p.map(read, [(l, w, C[l[0]]) for l in L for w in ("nova", "nova-vi", "parakeet")]))
    open(sys.argv[1], "w").write("\n".join(json.dumps(r, ensure_ascii=False) for r in R)); A = {}
    for r in R: A.setdefault(r["k"], {})[r["who"]] = r
    n = sum(len(W(t)) for t in MIX); e = sum(w in ENG for t in MIX for w in W(t))
    for who in ("nova", "nova-vi", "parakeet"): print(who, "words right", sum(right(d[who]["said"], d[who].get("got") or "") for d in A.values()), "of", n, "| English words among them written", sum(w in W(d[who].get("got") or "") for d in A.values() for w in W(d[who]["said"]) if w in ENG), "of", e, "| no words", sum(not d[who].get("got") for d in A.values()))
    print("surer as Vietnamese", sum(mean(d["nova-vi"].get("words", [])) > mean(d["nova"].get("words", [])) for d in A.values()), "of", len(A))
    for d in A.values(): print(d["nova"]["said"], "| en", d["nova"].get("got"), round(mean(d["nova"].get("words", [])), 2), "| vi", d["nova-vi"].get("got"), round(mean(d["nova-vi"].get("words", [])), 2), "| pk", d["parakeet"].get("got"))
