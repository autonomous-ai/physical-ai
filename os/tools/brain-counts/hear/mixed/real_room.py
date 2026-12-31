#!/usr/bin/env python3
"""The real room for calls_mixed.py: what loudspeaker, walls and the lamp's own microphone do to a voice, worked out from clips that were played once and recorded at mic2.

    real_room.py RECORDING ROOM.npy      RECORDING: played.csv (kind, voice, from_ms, to_ms, clip), clips/, x/mic2_audio.jsonl. Numbers alone are printed; the sound stays where it is

ROOM.npy: 0.5 s of answer to one click, 16 kHz, its loudest place at 5 ms. Made from the odd clips; tried on the even ones: how alike the clean clip sent through it is to what was recorded, beside the clean clip itself and a wrong clip."""
import sys, os, csv, json, base64, subprocess, tempfile, wave, numpy as np
R, N, KEEP = 16000, 32768, 8000
def rows(f):
    for l in open(f):
        try: d = json.loads(l)
        except ValueError: continue
        h = d.get("header") or d; y = base64.b64decode(d["payload_b64"]) if "payload_b64" in d else b""
        if b"\n" in y: yield h, y[y.index(b"\n") + 1:]
def clean(path, t):
    subprocess.run(["afconvert", "-f", "WAVE", "-d", "LEI16@16000", "-c", "1", path, t], check=True)
    with wave.open(t) as w: return np.frombuffer(w.readframes(10 ** 9), "<i2").astype(float)
def sent(x, h): n = len(x) + len(h); k = 1 << (n - 1).bit_length(); return np.fft.irfft(np.fft.rfft(x, k) * np.fft.rfft(h, k), k)[:len(x)]
def alike(a, b):
    """by the ten bands of each hundredth: what the ear for the name goes by"""
    def f(x):
        e = np.abs(np.fft.rfft(np.lib.stride_tricks.sliding_window_view(x, 400)[::160] * np.hanning(400), 512)) ** 2; k = np.unique(np.geomspace(4, 250, 21).astype(int)); return np.log(np.stack([e[:, i:j].sum(1) for i, j in zip(k, k[1:])], 1) + 1e3)
    p, q = f(a), f(b); return np.corrcoef((p - p.mean(0)).ravel(), (q - q.mean(0)).ravel())[0, 1]
def main(rec, out):
    P = [p for p in csv.DictReader(open(rec + "/played.csv")) if p["kind"] == "loud"]; T, S = [], []
    lo, hi = min(int(p["from_ms"]) for p in P) - 2000, max(int(p["to_ms"]) for p in P) + 3000
    for h, y in rows(rec + "/x/mic2_audio.jsonl"):
        ms = h["at_unix_ms"]
        if lo <= ms <= hi: T.append((h["at_us"], ms, y))
    T.sort(key=lambda t: t[0]); off = np.median([ms - us / 1000 for us, ms, _ in T]); base = T[0][0] - len(T[0][2]) / 32000e-6; buf = np.zeros(int((T[-1][0] - base) * .016) + R)
    for us, _, y in T: a = np.frombuffer(y, "<i2"); e = int((us - base) * .016); buf[max(0, e - len(a)):e] = a[-e:] if e < len(a) else a
    pairs = []
    with tempfile.TemporaryDirectory() as t:
        for p in P:
            x = clean(f"{rec}/{p['clip']}", t + "/a.wav"); s = int((int(p["from_ms"]) - off - base / 1000) * 16) - 8000; y = buf[max(0, s):s + len(x) + 24000]
            k = 1 << (len(x) + len(y)).bit_length(); X, Y = np.fft.rfft(x, k), np.fft.rfft(y, k); g = np.fft.irfft(Y * np.conj(X) / (np.abs(Y * np.conj(X)) + 1e-3), k)[:len(y)]; d = int(np.argmax(np.abs(g[:24000]))); sharp = np.abs(g).max() / np.abs(g).std(); d = max(0, d - 80); z = y[d:d + len(x)]; x = x[:len(z)]
            pairs.append((x, z, sharp, d / 16 - 500))
    print(len(pairs), "clips; found in the recording, times over chance:", sorted(round(p[2]) for p in pairs)[:3], "at least; begun behind the player's word by", round(np.median([p[3] for p in pairs])), "ms"); good = [p for p in pairs if p[2] > 15]; print("used", len(good))
    def room(Q):
        A = np.zeros(N // 2 + 1, complex); B = np.zeros(N // 2 + 1); w = np.hanning(N // 2)
        for x, z, _, _ in Q:
            for i in range(0, max(1, len(x) - N // 2), N // 8):
                a, b = x[i:i + N // 2], z[i:i + N // 2 + KEEP]; X = np.fft.rfft(a * w[:len(a)], N); Y = np.fft.rfft(sent_w(b, w), N); A += Y * np.conj(X); B += np.abs(X) ** 2
        h = np.fft.irfft(A / (B + B.mean() * 1e-3), N)[:KEEP]; return h
    def sent_w(b, w): v = np.zeros(len(b)); n = min(len(b), len(w)); v[:n] = b[:n] * w[:n]; return v
    h = room(good[1::2]); print("alike, the clips it wasn't made from: through the room", round(np.mean([alike(sent(x, h), z) for x, z, _, _ in good[::2]]), 2), "· clean", round(np.mean([alike(x, z) for x, z, _, _ in good[::2]]), 2), "· a wrong clip", round(np.mean([alike(sent(a[0][:min(len(a[0]), len(b[1]))], h), b[1][:min(len(a[0]), len(b[1]))]) for a, b in zip(good[::2], good[2::2])]), 2))
    for db in (0, 4, 8, 12): r = np.random.default_rng(1231).standard_normal(6400) * 10 ** (-3 * np.arange(6400) / 6400); r[:32] = 0; r *= 10 ** (-db / 20) / np.sqrt((r ** 2).sum()); r[0] = 1; print(f"   made-up echo {db} dB below:", round(np.mean([alike(sent(x, r), z) for x, z, _, _ in good[::2]]), 2))
    h = room(good); at = int(np.argmax(np.abs(h))); e = h ** 2; d = e[max(0, at - 16):at + 64].sum(); print("loudest at", round(at / 16, 1), "ms; what comes later than 4 ms lies", round(10 * np.log10(d / e[at + 64:].sum()), 1), "dB below"); np.save(out, h / np.sqrt(d))
if __name__ == "__main__": main(*sys.argv[1:])
