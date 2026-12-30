"""make_soft20.py FOLDER: writes twenty calls as sound files and `soft20.json`, the list for the player, with whole paths in it. Ten soft ones and ten normal ones: the same ten questions and the same voices, 10 dB apart, no question twice in a row.
Every clip has the same loudness over its spoken part, so that voices don't differ by it. Soft is the same voice turned down; a person who speaks softly also sounds different, and that isn't in here.
Refuses to write the list if a file is missing or silent."""
import sys, os, json, wave, array, math, subprocess
Q = ["What is seven times eight?", "How far away is the moon?", "What is the capital of Norway?", "How many legs does a spider have?", "What do pandas eat?", "Which planet is the largest?", "How many minutes are in three hours?", "What colour is an emerald?", "Which ocean is the deepest?", "What is a baby kangaroo called?"]
V = ["Samantha", "Daniel", "Karen", "Moira", "Rishi", "Tessa", "Samantha", "Daniel", "Karen", "Moira"]
SOFT, LEVEL, LEAD = 10, -16.0, 800   # -16 is as loud as `say` itself, so normal here is normal in the other lists
def frames(x, r): n = r // 50; return [math.sqrt(sum(v * v for v in x[i:i + n]) / n) for i in range(0, len(x) - n, n)]
def clip(out, name, voice, words, less):
    raw = os.path.join(out, name + '.raw.wav'); subprocess.run(['say', '-v', voice, '-r', '165', '--file-format=WAVE', '--data-format=LEI16@22050', '-o', raw, words], check=True)
    w = wave.open(raw); r = w.getframerate(); x = array.array('h', w.readframes(w.getnframes())); w.close(); os.remove(raw)
    f = frames(x, r); top = max(f); on = [i for i, v in enumerate(f) if v > top / 30]; loud = [f[i] for i in on]; now = 20 * math.log10(math.sqrt(sum(v * v for v in loud) / len(loud)) / 32768)
    g = 10 ** ((LEVEL - less - now) / 20); y = array.array('h', (max(-32768, min(32767, round(v * g))) for v in x)); cut = sum(abs(v) >= 32767 for v in y)
    p = os.path.join(out, name + '.wav'); w = wave.open(p, 'wb'); w.setnchannels(1); w.setsampwidth(2); w.setframerate(r); w.writeframes(bytes(2 * (r * LEAD // 1000)) + y.tobytes() + bytes(2 * (r // 2))); w.close()
    if not on or cut: raise SystemExit(f'{name}: silent or cut off ({cut})')
    return p, LEAD + on[0] * 20, LEAD + (on[-1] + 1) * 20
if __name__ == '__main__':
    out = os.path.abspath(sys.argv[1]); os.makedirs(out, exist_ok=True); L = []
    for i in range(10):
        for soft in ((True, False) if i % 2 else (False, True)):
            q = i if soft else (i + 5) % 10; v = V[i]; k = 'soft' if soft else 'normal'; words = 'Hey Lamp, ' + Q[q][0].lower() + Q[q][1:]
            p, a, z = clip(out, f'{k}-{i + 1:02}', v, words, SOFT if soft else 0)
            L.append(dict(id=f'{k}-{i + 1:02}', row="I call it, and it's there", kind='a soft voice, 10 dB under normal' if soft else 'the same voice, normal', want='taken and answered', voice=v, wav=p, say=[], begin=14, quiet=2, max=30, rest=True, lines=[{'from': a, 'to': z, 'voice': v, 'words': words, 'role': 'person'}]))
    if not all(os.path.getsize(c['wav']) > 40000 for c in L): raise SystemExit('a file is missing')
    json.dump(L, open(os.path.join(out, 'soft20.json'), 'w'), indent=1); print(len(L), 'cases,', round(sum(c['lines'][0]['to'] for c in L) / 1000), 's of sound ->', os.path.join(out, 'soft20.json'))
