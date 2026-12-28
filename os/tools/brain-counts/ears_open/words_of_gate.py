"""What the gate's own words could still shut the ears for, once the page's reading of them is mended:
a word too late, one missed, another gate, a real shut. By when each came to the recorder, so a late one is an upper bound.
words_of_gate.py FOLDER/bus.jsonl.gz ... ; prints counts and times only."""
import gzip, json, sys
for path in sys.argv[1:]:
    last = None; n = late = missed = other = shut = 0; gaps = []; t0 = t1 = None
    for line in gzip.open(path, "rt", errors="replace"):
        if '"gate/senses"' not in line[:80]: continue
        r = json.loads(line)
        if r["t"] != "gate/senses": continue
        n += 1; t1 = r["at"]; t0 = t0 or t1
        if not r["b"].get("open"): shut += 1
        if last:
            gaps.append(r["at"] - last["at"])
            if r.get("boot") is not None:
                other += r["boot"] != last["boot"]; missed += r["boot"] == last["boot"] and r["seq"] != last["seq"] + 1
        last = r
    if not n: print(path.split("/")[-2], "no word of the gate"); continue
    gaps.sort()
    print(f"{path.split('/')[-2]:28} {(t1-t0)/3.6e6:.2f} h, {n} words; said shut {shut}, missed {missed}, another gate {other}; "
          f"between two: middle {gaps[len(gaps)//2]} ms, longest {gaps[-5:]}")
