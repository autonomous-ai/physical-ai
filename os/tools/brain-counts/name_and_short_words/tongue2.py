"""Can the ear tell from what its readers give that a line isn't in the lamp's language? Made-up lines, computer voices, 12 dB over noise.
   tongue2.py OUT.jsonl [READER ...]     READER: nova parakeet nova-vi   RELAY_ENV: the file with the relay's address and key   PEOPLE: a file; while it exists nothing is read

Bars, written before the first call. "It can tell" if one thing the readers give, by itself, finds at least 8 of 10 lines in another language and takes at most
1 of 50 English ones for one, accents included, and none that calls the lamp in English. Two streams at a time, at the speed of speech."""
import array, collections, concurrent.futures as cf, json, math, os, random, subprocess, sys, threading, time, urllib.parse, wave
sys.path[:0] = [os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../brain-v3-bench")]; import stt_arm_deepgram as arm
from tongue import VI, EN
P = {"parakeet": "/api/v1/ai/v1/ws/parakeet/audio/transcriptions", "nova": "/api/v1/ai/v1/ws/audio/transcriptions", "nova-vi": "/api/v1/ai/v1/ws/audio/transcriptions"}
VI2 = VI + ["Em làm xong chưa?", "Sáng mai anh có rảnh không?", "Để đó đi, lát chị dọn.", "Cái máy này bị hư rồi.", "Gọi cho nó thử xem sao.", "Tối nay ăn gì đây?", "Khách sắp tới rồi, chuẩn bị đi.", "Trời ơi, lại mưa nữa rồi."]
ACC = ["Set a timer for ten minutes.", "Turn the light down a little.", "What's the weather like tomorrow?", "Remind me to call my sister.", "Did you send the file to the client?", "I think the printer is broken again."]
CALL = ["Hey Lamp, set a timer for ten minutes.", "Hey Lamp, what's the weather like?", "Hey Lamp, turn the light down.", "Hey Lamp, tell me a joke.", "Hey Lamp, how are you today?", "Hey Lamp, stop the music."]
CALLVI = ["Hey Lamp, mấy giờ rồi?", "Hey Lamp, tắt đèn đi.", "Hey Lamp, hôm nay trời thế nào?", "Hey Lamp, kể chuyện cười đi.", "Hey Lamp, đặt báo thức sáu giờ sáng nhé.", "Hey Lamp, mở nhạc nhẹ nhẹ thôi."]
OTHER = {"Thomas": ["On va manger à quelle heure ?", "Je t'envoie le fichier ce soir."], "Anna": ["Wann fängt die Besprechung an?", "Ich komme gleich, warte kurz."], "Mónica": ["¿A qué hora vamos a comer?", "Déjalo ahí, luego lo recojo."],
         "Kyoko": ["会議は何時からですか。", "ちょっと待ってください。"], "Yuna": ["점심 먹었어요?", "잠깐만 기다려 주세요."], "Tingting": ["你吃饭了吗?", "等一下,我马上来。"]}
def lines():
    J = [("another", "Linh", t) for t in VI2] + [("another, others", v, t) for v, X in OTHER.items() for t in X] + [("English by a Vietnamese voice", "Linh", t) for t in EN + ACC]
    for v in ("Samantha", "Daniel", "Karen", "Moira", "Rishi", "Tessa"): J += [("English", v, t) for t in ACC]
    J += [("a call", v, t) for v, t in zip(("Samantha", "Daniel", "Karen", "Moira", "Rishi", "Tessa"), CALL)] + [("a call by a Vietnamese voice", "Linh", t) for t in CALL] + [("a call, then another language", "Linh", t) for t in CALLVI]
    return [(k, kind, v, t) for k, (kind, v, t) in enumerate(J)]
def clip(k, v, t):
    f = f"tongue/b{k}.wav"
    if not os.path.exists(f): subprocess.run(["say", "-v", v, "--file-format=WAVE", "--data-format=LEI16@16000", "-o", f, t], check=True)
    w = wave.open(f); x = array.array("h", w.readframes(w.getnframes())); loud = math.sqrt(sum(q * q for q in x) / max(1, len(x))); r = random.Random(k); a = loud / 10 ** .6
    x = array.array("h", [0] * 4800) + x + array.array("h", [0] * 4800); return array.array("h", (max(-32768, min(32767, int(q + r.gauss(0, a)))) for q in x)).tobytes()
def read(job):
    while os.path.exists(os.environ.get("PEOPLE") or "/nonexistent"): time.sleep(5)  # somebody is at the lamp
    (k, kind, v, t), who, pcm = job; KF = os.environ["RELAY_ENV"]; row = dict(k=k, kind=kind, voice=v, said=t, who=who)
    Q = [(a, x) for a, x in arm.QUERY if a not in ("language", "keyterm")] + [("language", "vi" if who == "nova-vi" else "en"), ("keyterm", "Lamp"), ("keyterm", "Hey Lamp")]
    b = arm.read_key(KF, "LAMP_SENSOR_RELAY_BASE").rstrip("/").replace("https://", "wss://", 1); H = {"Authorization": "Token " + arm.read_key(KF, "LAMP_SENSOR_RELAY_KEY")}
    try: s = arm.Socket(b + P[who] + "?" + urllib.parse.urlencode(Q, quote_via=urllib.parse.quote), H)
    except Exception as e: return dict(row, error=type(e).__name__)
    s.sock.setsockopt(6, 1, 1); fin = []; done = threading.Event(); end = [0]
    def rd():
        while True:
            try: m = s.receive()
            except (ConnectionError, OSError): return
            if m is None: return
            r = json.loads(m)
            if r.get("type") != "Results": continue
            if r.get("is_final"): fin.append(r["channel"]["alternatives"][0])
            if end[0] and r.get("from_finalize"): done.set()
    threading.Thread(target=rd, daemon=True).start(); t0 = time.monotonic()
    for i in range(len(pcm) // 320): time.sleep(max(0, t0 + i * .01 - time.monotonic())); s.send(pcm[i * 320:i * 320 + 320], 2)
    end[0] = 1; s.send(b'{"type":"Finalize"}', 1); done.wait(3); time.sleep(.1); s.close()
    return dict(row, answered=bool(fin), got=" ".join(a.get("transcript") or "" for a in fin).strip(), sure=[a.get("confidence") for a in fin if a.get("transcript")], words=[round(w["confidence"], 3) for a in fin for w in a.get("words") or [] if w.get("confidence") is not None], ms=len(pcm) // 32 - 600)
if __name__ == "__main__":
    L = lines(); who = sys.argv[2:] or ["nova", "parakeet"]; print(len(L), "lines", collections.Counter(k for _, k, _, _ in L))
    C = {l[0]: clip(l[0], *l[2:]) for l in L}; J = [(l, w, C[l[0]]) for l in L for w in who]; random.Random(9).shuffle(J); bad = 0
    with cf.ThreadPoolExecutor(2) as pool, open(sys.argv[1], "w") as o:
        for r in pool.map(read, J): o.write(json.dumps(r, ensure_ascii=False) + "\n"); o.flush()
