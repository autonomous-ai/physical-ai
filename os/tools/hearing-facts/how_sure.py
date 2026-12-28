"""Speech to text says with every word how sure it is of it (`confidence`), and `pai-hear` drops that (`words.rs`). Is it worth anything:
is the word it read wrongly the one it was least sure of?

    LISTEN=<whole-line address> KEY=… [TERMS='Lamp,Hey Lamp'] [MOST=100] python3 -I how_sure.py LINES.tsv

LINES.tsv: a sound of one played line (wav, 16 kHz, one channel), a tab, and the words that were played. It asks as `whole.rs` does, one
line after the other; two in a row without an answer, or a refusal, end it. It prints numbers and no word.
**The bar for telling it to the talk:** in lines with a wrong word the least sure word is a wrong one in at least 7 of 10, and a line's
least sure word parts lines read wrongly from those read rightly in at least 85 of 100 pairs. By chance they'd be some 2 of 10, and 50."""
import difflib, json, os, re, sys, urllib.error, urllib.parse, urllib.request
SMALL = dict(zip("zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen twenty".split(), map(str, range(21))))
# The name has its own ear, and is no word to ask back about.
NAME = {"hey", "lamp"}

def bare(word):
    word = re.sub(r"[^\w]", "", word.lower())
    return SMALL.get(word, word)

def listen(sound):
    asked = [("model", os.environ.get("MODEL", "nova-3-general")), ("language", "en"), ("smart_format", "true")]
    asked += [("keyterm", term) for term in os.environ.get("TERMS", "Lamp,Hey Lamp").split(",") if term]
    at = os.environ["LISTEN"]
    request = urllib.request.Request(at + ("&" if "?" in at else "?") + urllib.parse.urlencode(asked, quote_via=urllib.parse.quote), sound,
                                     {"Content-Type": "audio/wav", "User-Agent": "how-sure-count", "Authorization": f"Token {os.environ['KEY']}"})
    with urllib.request.urlopen(request, timeout=20) as reply: reply = json.load(reply)
    words = reply["results"]["channels"][0]["alternatives"][0].get("words") or []
    return [(part, w["confidence"]) for w in words for part in (w.get("punctuated_word") or w["word"]).split() if bare(part) and bare(part) not in NAME]

def parted(low, high):
    """Of all pairs, in how many is the one that should be lower the lower: 0.5 by chance."""
    pairs = len(low) * len(high)
    return sum((a < b) + (a == b) / 2 for a in low for b in high) / pairs if pairs else None

def main(name):
    right, wrong, good, bad, hits, chance, lates, n = [], [], [], [], 0, 0.0, 0, 0
    with open(name, encoding="utf-8") as lines: lines = [line.rstrip("\n").split("\t") for line in lines if "\t" in line]
    for sound, played, *_ in lines[:int(os.environ.get("MOST", "100"))]:
        try:
            with open(os.path.join(os.path.dirname(os.path.abspath(name)), sound), "rb") as file: read = listen(file.read())
        except urllib.error.HTTPError as error: print(f"**Ended: refused ({error.code}).**"); break
        except (OSError, ValueError, KeyError, IndexError):
            lates += 1
            if lates == 2: print("**Ended: two in a row had no answer.**"); break
            continue
        lates = 0
        said = [w for w in map(bare, played.split()) if w and w not in NAME]
        heard = [bare(w) for w, _ in read]
        blocks = difflib.SequenceMatcher(None, heard, said, autojunk=False).get_matching_blocks()
        fits = {b.a + k for b in blocks for k in range(b.size)}
        # Under half of it there: another line, or somebody else's.
        if not read or not said or len(fits) < len(said) / 2: continue
        n += 1; sure = [c for _, c in read]
        right += [c for k, c in enumerate(sure) if k in fits]; wrong += [c for k, c in enumerate(sure) if k not in fits]
        if len(fits) == len(read): good.append(min(sure)); continue
        bad.append(min(sure)); hits += sure.index(min(sure)) not in fits; chance += 1 - len(fits) / len(read)
    share = lambda x: "none" if x is None else f"{100 * x:.0f} of 100"
    middle = lambda some: f"{sorted(some)[len(some) // 2]:.2f}" if some else "none"
    print(f"{n} lines placed, {len(bad)} with a wrong word\n\n| | how many | how sure, in the middle |\n|---|---:|---:|\n| words read rightly | {len(right)} | {middle(right)} |\n| words read wrongly | {len(wrong)} | {middle(wrong)} |")
    print(f"\n- The least sure word of a line with a wrong one is a wrong one: {hits} of {len(bad)} (by chance {chance:.1f})\n- A wrong word is less sure than a right one: {share(parted(wrong, right))} pairs\n- A line's least sure word is less sure where the line has a wrong one: {share(parted(bad, good))} pairs")
    print("\n| asked back under | lines with a wrong word | lines read rightly |\n|---|---:|---:|")
    for bar in (0.5, 0.6, 0.7, 0.8, 0.9): print(f"| {bar} | {sum(b < bar for b in bad)} of {len(bad)} | {sum(g < bar for g in good)} of {len(good)} |")

if __name__ == "__main__": main(sys.argv[1])
