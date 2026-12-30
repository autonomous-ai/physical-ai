"""others_352.py FOLDER: makes the 352 sentences to somebody else that `judge_ear.py --others` reads, with the Mac's own `say`: 000.wav to 351.wav, 16 kHz, and m.json. Eight made voices, one at a time, no room and nobody else in them. For testing alone, for no training."""
import json, os, subprocess, sys
from concurrent.futures import ThreadPoolExecutor
V = ['Daniel', 'Karen', 'Moira', 'Rishi', 'Samantha', 'Tessa', 'Kathy', 'Fred']; N = ['Liam', 'man', "ma'am", 'Len', 'Mom']
J = [(v, o, n, f"{o} Hey, {n}, come here.") for v in V for o in ('Okay.', 'Um.', 'Hello?') for n in N] + [(v, '', n, f"Hey, {n}, come here.") for v in V for n in N]
J += [(v, o, n, f"{o} Hey, {n}, {r}") for v in V for o in ('Okay.', 'Hello?', 'Yes.') for n in ('Len', "ma'am", 'man', 'Lance') for r in ('good to see you.', 'what time is it?')]
def one(j):
    i, (v, o, n, t) = j; f = f'{i:03d}.wav'
    subprocess.run(['say', '-v', v, '-o', os.path.join(sys.argv[1], f), '--data-format=LEI16@16000', '--file-format=WAVE', t], check=True)
    return dict(f=f, v=v, o=o, n=n, t=t)
os.makedirs(sys.argv[1], exist_ok=True)
with ThreadPoolExecutor(4) as p: made = list(p.map(one, enumerate(J)))
json.dump(made, open(os.path.join(sys.argv[1], 'm.json'), 'w')); print(len(made))
