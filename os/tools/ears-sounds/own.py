"""How often the ears' layer (crates/ears/src/names.rs) names a knock, a clap or glass while the lamp itself moves, and while it is still. Prints counts, never sound or words.

python3 own.py MODEL_DIR NAMES.csv REC.jsonl [REC2.jsonl ...] [--people]

REC: `pai-bus record DIR mic1/audio body/joint_states voice/state --max-mb 2048`, with PAI_BUS_AUDIO=on in pai-ears and nobody in the room.
NAMES.csv: os/crates/ears/src/names.csv of the head to count. --people: somebody was there; then these are events an hour, not false ones.
Needs numpy and onnxruntime. The model is fed as pai-ears feeds it, once as it is and once 20 dB louder."""
import argparse, base64, collections, csv, json, re
import numpy as np, onnxruntime as ort
TOLD = ('knock', 'clap', 'glass')
mel = lambda f: 1127 * np.log(1 + f / 700)
_b, _e = mel(np.arange(257) * 16000 / 512), np.linspace(mel(125), mel(7500), 66)
MEL = np.maximum(0, np.minimum((_b[:, None] - _e[None, :-2]) / (_e[1:-1] - _e[:-2]), (_e[None, 2:] - _b[:, None]) / (_e[2:] - _e[1:-1]))); MEL[0] = 0
HANN = np.zeros(512); HANN[56:456] = .5 - .5 * np.cos(2 * np.pi * np.arange(400) / 400)


class Layer:
    def __init__(self, model, names):
        self.ort = ort.InferenceSession(model + '/yamnet.onnx'); self.input = self.ort.get_inputs()[0].name
        rows = list(csv.reader(open(names))); self.kinds = rows[0][1:]
        self.begin = np.array(rows[1][1:], float); self.keep = [int(r[0]) for r in rows[2:]]; self.w = np.array([r[1:] for r in rows[2:]], float)

    def ask(self, x):
        x = np.pad(x, 256, 'reflect'); f = np.stack([x[i * 160:i * 160 + 512] * HANN for i in range(96)])
        return self.ort.run(None, {self.input: np.log(abs(np.fft.rfft(f)) @ MEL + .001).astype('f4')[None, None]})[0][0]

    def name(self, x):
        both = np.clip(np.r_[self.ask(x), self.ask(np.clip(x * 10, -1, 1))], -25, 10)
        kind = self.kinds[int((both[self.keep] @ self.w + self.begin).argmax())]
        return kind if kind in TOLD else None


def read(files):
    """The unbroken pieces of sound, when the lamp asked its joints to move, and when it spoke. Times are the lamp's, in seconds."""
    runs, moves, spoke, joints, last, bad = [], [], [], [], None, 0
    for file in files:
        now = None
        for line in open(file, errors='replace'):
            topic = re.search(r'"topic":"(mic1/audio|body/joint_states|voice/state)"', line)
            if not topic or 'payload_b64' not in line: continue
            try: d = json.loads(line); at = d['header']['at_unix_ms'] / 1000; p = base64.b64decode(d['payload_b64'])
            except (ValueError, KeyError): bad += 1; continue
            if topic[1] == 'mic1/audio':
                head, pcm = p.split(b'\n', 1); q = json.loads(head)['sequence']
                if now is None or q != now[1] + 1: now = [at - .02, q, []]; runs.append(now)
                now[1] = q; now[2].append(pcm)
            elif topic[1] == 'voice/state':
                if json.loads(p)['state'] == 'speaking': spoke.append(at)
            else:
                asked = json.loads(p)['commanded']; joints.append(at)
                if last is not None and asked != last: moves.append(at)
                last = asked
    return runs, np.array(sorted(moves)), np.array(sorted(spoke)), np.array(sorted(joints)), bad


def near(times, a, b):
    i = np.searchsorted(times, a); return i < len(times) and times[i] <= b


def main():
    a = argparse.ArgumentParser(); a.add_argument('model'); a.add_argument('names'); a.add_argument('rec', nargs='+'); a.add_argument('--people', action='store_true'); a = a.parse_args()
    layer = Layer(a.model, a.names); runs, moves, spoke, joints, bad = read(a.rec)
    seconds, told, loud = collections.Counter(), collections.Counter(), collections.defaultdict(list)
    for t0, _, blocks in runs:
        x = np.frombuffer(b''.join(blocks), '<i2') / 32768; before = None
        for i in range(0, len(x) - 15871, 8000):
            t = t0 + i / 16000
            if near(spoke, t - 1.2, t + 1.5): before = None; continue  # the lamp spoke into it: pai-ears names nothing then
            # pai-ears hears a second; the joints are told at least every 0.1 s, and a motor settles after its last order
            if not near(joints, t - .5, t + 1.5): where = 'joints not told'
            elif near(moves, t - .1, t + 1.1): where = 'moving'
            elif near(moves, t - 1.1, t): where = 'in the second after a move'
            else: where = 'still'
            y = x[i:i + 15872]; kind = layer.name(y); seconds[where] += .5
            if kind and kind != before:
                told[where, kind] += 1; loud[where].append(20 * np.log10(np.sqrt((y[:15680].reshape(-1, 320) ** 2).mean(1)).max() + 1e-9))
            before = kind
    if not seconds: raise SystemExit('no mic1/audio long enough in it')
    print(f'{sum(seconds.values()) / 60:.1f} minutes heard in {len(runs)} pieces, {bad} lines not read; ' + ('somebody was there' if a.people else 'nobody was there'))
    print('\n| The lamp | Minutes | ' + ' | '.join(TOLD) + ' | All, an hour | Loudest moment, middle |\n|---' + '|---:' * 6 + '|')
    for where in ('moving', 'in the second after a move', 'still', 'joints not told'):
        if not seconds[where]: continue
        n = [told[where, k] for k in TOLD]
        print(f'| {where} | {seconds[where] / 60:.1f} | ' + ' | '.join(map(str, n)) + f" | {sum(n) / seconds[where] * 3600:.1f} | {f'{np.median(loud[where]):.0f} dBFS' if loud[where] else '–'} |")


if __name__ == '__main__': main()
