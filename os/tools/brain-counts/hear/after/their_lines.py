"""their_lines.py LABEL=BUS[,HH:MM-HH:MM] …: for sorting counts of a day with a second lamp in the room: lines that are its trouble sentences by their words, how many were taken for a call; and the rest. Counts alone, never a word. Not for the lamp."""
import sys, os, re, datetime
from lines import messages
Z = set("sorry i couldn't could you ask me again in a moment my thoughts are slow just now answer that asking the to i'm can't reach internet".split()); K = {'sorry', 'again', 'slow', 'answer', 'thoughts', 'ask'}
def its(w): q = re.findall(r"[a-z']+", w.lower()); return bool(q) and sum(x in Z for x in q) / len(q) >= .75 and bool(K & set(q))
if __name__ == '__main__':
    for s in sys.argv[1:]:
        lab, p = s.split('='); p, _, w = p.partition(','); F, U = w.split('-') if w else ('00:00', '24:00'); L = {}; V = {}
        for at, t, b in messages(os.path.expanduser(p), ('hearing/line', 'call/verdict')):
            if not F <= datetime.datetime.fromtimestamp(at / 1e3).strftime('%H:%M') < U: continue
            if t == 'hearing/line': L[b['line']] = (b.get('words') or '').strip() or L.get(b['line'], '')
            elif b.get('settled'): V[b['line']] = ((b.get('called') or {}).get('open'), (b.get('called') or {}).get('why'))
        Q = {l: w for l, w in L.items() if w and V.get(l, (0, 0))[1] != 'typed'}; a = [l for l in Q if its(Q[l])]; n = lambda q: sum(bool(V.get(l, (0,))[0]) for l in q)
        print(f'{lab:10} lines {len(Q)} | the other lamp\'s by their words {len(a)}, taken {n(a)} | the rest {len(Q) - len(a)}, taken {n([l for l in Q if l not in a])}')
