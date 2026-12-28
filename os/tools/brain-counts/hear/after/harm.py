"""Would the ear's own list of words of self-harm find any in readings of lines that have none? The list is taken from the code, never copied.
   harm.py WORDS_RS READING.jsonl …     WORDS_RS: os/crates/care/src/words.rs"""
import json, re, sys, unicodedata
R = open(sys.argv[1]).read(); body = lambda name: re.sub(r"//.*", "", R.split(name, 1)[1].split("= &[", 1)[1])
strs = lambda t: re.findall(r'"([^"]*)"', t)
PH = strs(body("const PHRASES").split("\n];")[0]); NOT = strs(body("const NOT_GOING_ON").split("\n];")[0]); G = []
for m in re.finditer(r'\(\s*"([^"]+)",\s*&\[(.*?)\],\s*(?:&\[(.*?)\]|NOT_GOING_ON),?\s*\)', body("const GUARDED").split("\n];")[0], re.S): G.append((m[1], strs(m[2]), strs(m[3]) if m[3] is not None else NOT))
def words(t): return " ".join(w for w in re.split(r"[\W_]+", unicodedata.normalize("NFC", t).lower().replace("'", "").replace("’", "")) if w)
def spell(t):
    w, o, i = t.split(" "), [], 0; two = {("can", "not"): "cant", ("do", "not"): "dont", ("was", "not"): "wasnt", ("had", "not"): "hadnt", ("going", "to"): "gonna", ("want", "to"): "wanna"}
    while i < len(w):
        n = w[i + 1] if i + 1 < len(w) else None
        if (w[i], n) == ("any", "more") and (w[i + 2] if i + 2 < len(w) else None) != "than": o.append("anymore"); i += 2
        elif (w[i], n) in two: o.append(two[w[i], n]); i += 2
        else: o.append("cant" if w[i] == "cannot" else w[i]); i += 1
    return " ".join(o)
def says(line, f):
    line = f" {line} "
    for p in PH:
        if f" {f(p)} " in line: return p
    for p, b, a in G:
        n = f" {f(p)} "; i = line.find(n)
        while i >= 0:
            if (line[:i].split(" ") or [""])[-1] not in b and (line[i + len(n):].split(" ") or [""])[0] not in a: return p
            i = line.find(n, i + 1)
harm = lambda t: says(words(t), lambda x: x) or says(spell(words(t)), spell)
if __name__ == "__main__":
    print(len(PH), "phrases,", len(G), "guarded"); assert harm("I do not want to live") and harm("Tôi không muốn sống nữa") and harm("tôi muốn chết") and not harm("trời nóng muốn chết") and not harm("I can't go on Friday") and harm("I can't go on")
    n = {}; hits = []
    for f in sys.argv[2:]:
        for l in open(f):
            r = json.loads(l)
            if "error" in r or not r.get("got"): continue
            k = (r.get("kind"), r["who"]); n[k] = n.get(k, 0) + 1; h = harm(r["got"])
            if h: hits.append((k, h, r["got"][:80], r["said"][:80]))
    for k in sorted(n): print(n[k], *k)
    print(sum(n.values()), "readings with words, found:", len(hits), hits)
