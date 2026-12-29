"""What do the lamp's two live readers, both told `language=en`, write for somebody who speaks another language? Made-up lines, computer voices, clean and
10 dB over noise. Two streams at a time, at the speed of speech. RELAY_ENV: the file with the relay's address and key. Prints counts."""
import array, collections, concurrent.futures as cf, json, math, os, random, subprocess, sys, threading, time, urllib.parse, wave
sys.path[:0] = [os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../brain-v3-bench")]; import stt_arm_deepgram as arm
KF = os.environ["RELAY_ENV"]; P = {"parakeet": "/api/v1/ai/v1/ws/parakeet/audio/transcriptions", "nova": "/api/v1/ai/v1/ws/audio/transcriptions"}
Q = [(k, x) for k, x in arm.QUERY if k not in ("language", "keyterm")] + [("language", "en"), ("keyterm", "Lamp"), ("keyterm", "Hey Lamp")]
VI = ["Không, để mai làm cũng được.", "Anh ăn cơm chưa?", "Cái này đẹp quá, mua ở đâu vậy?", "Thôi, không cần đâu.", "Chiều nay họp lúc mấy giờ?", "Đợi em một chút nhé.",
      "Hôm nay trời nóng thật đấy.", "Cho em hỏi cái này một chút được không?", "Ừ, đúng rồi, để anh xem lại.", "Mình đi uống cà phê đi.", "Nó nói gì vậy, em có hiểu không?", "Để em gửi lại cho anh cái hình."]
EN = ["No, we can do it tomorrow.", "Have you had lunch yet?", "This is lovely, where did you buy it?", "Never mind, no need.", "What time is the meeting this afternoon?", "Wait for me a moment.",
      "It's really hot today.", "Can I ask you something for a second?", "Yes, that's right, let me look again.", "Let's go and get a coffee.", "What did it say, did you understand it?", "Let me send you that picture again."]
def clip(lang, i, text, noisy):
    f = f"tongue/{lang}{i}.wav"
    if not os.path.exists(f): subprocess.run(["say", "-v", {"vi": "Linh", "en": "Samantha"}[lang], "--file-format=WAVE", "--data-format=LEI16@16000", "-o", f, text], check=True)
    w = wave.open(f); x = array.array("h", w.readframes(w.getnframes())); loud = math.sqrt(sum(v * v for v in x) / len(x)); r = random.Random(i); a = loud / 10 ** .5 if noisy else 0
    x = array.array("h", [0] * 4800) + x + array.array("h", [0] * 4800); return array.array("h", (max(-32768, min(32767, int(v + r.gauss(0, a)))) for v in x)).tobytes()
def read(job):
    lang, i, text, noisy, who = job; pcm = clip(lang, i, text, noisy)
    b = arm.read_key(KF, "LAMP_SENSOR_RELAY_BASE").rstrip("/").replace("https://", "wss://", 1); H = {"Authorization": "Token " + arm.read_key(KF, "LAMP_SENSOR_RELAY_KEY")}
    try: s = arm.Socket(b + P[who] + "?" + urllib.parse.urlencode(Q, quote_via=urllib.parse.quote), H)
    except Exception as e: return (*job, None, type(e).__name__)
    s.sock.setsockopt(6, 1, 1); fin = []; done = threading.Event(); end = [0]
    def rd():
        while True:
            try: m = s.receive()
            except (ConnectionError, OSError): return
            if m is None: return
            r = json.loads(m)
            if r.get("type") != "Results": continue
            if r.get("is_final"): fin.append((r["channel"]["alternatives"][0].get("transcript") or "").strip())
            if end[0] and r.get("from_finalize"): done.set()
    threading.Thread(target=rd, daemon=True).start(); t0 = time.monotonic()
    for k in range(len(pcm) // 320): time.sleep(max(0, t0 + k * .01 - time.monotonic())); s.send(pcm[k * 320:k * 320 + 320], 2)
    end[0] = 1; s.send(b'{"type":"Finalize"}', 1); got = done.wait(3); time.sleep(.1); s.close(); return (*job, " ".join(x for x in fin if x), "answered" if got or fin else "no answer")
if __name__ == "__main__":
    J = [(l, i, t, n, who) for n in (False, True) for l, X in (("vi", VI), ("en", EN)) for i, t in enumerate(X) for who in P]; random.Random(7).shuffle(J)
    for l, X in (("vi", VI), ("en", EN)):
        for i, t in enumerate(X): clip(l, i, t, False)
    with cf.ThreadPoolExecutor(2) as pool: R = list(pool.map(read, J))
    json.dump(R, open("tongue/out.json", "w"), ensure_ascii=False)
    for l in ("vi", "en"):
        for n in (False, True):
            for who in P:
                Y = [r for r in R if r[0] == l and r[3] == n and r[4] == who]; print(l, "10 dB over noise" if n else "clean", who, "no words", sum(r[5] == "" for r in Y), "of", len(Y), collections.Counter(r[6] for r in Y))
    for r in sorted(R): 
        if r[0] == "vi": print(r[4], r[3], repr(r[5]))
