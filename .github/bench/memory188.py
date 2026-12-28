"""The 188 made questions through the finished pai-memory, over its socket.

memory188.py BASE_BIN NEW_BIN BASE_MODEL_DIR NEW_MODEL_DIR LIBONNXRUNTIME EVENTS QUESTIONS PARAPHRASE

Every line is made up (the memory benchmark's month and the paraphrase set).
"""
import array, grp, hashlib, json, os, shutil, signal, socket, sqlite3, subprocess, sys, tempfile, time

base_bin, new_bin, base_model, new_model, runtime, events, questions, paraphrase = sys.argv[1:9]
KEPT, MONTH = "p-00000000000000aa", "p-00000000000000bb"


def sha(path):
    return hashlib.sha256(open(path, "rb").read()).hexdigest()


class Memory:
    def __init__(self, binary, model, folder, semantic=True, runtime=runtime):
        self.folder = folder
        began = time.perf_counter()
        env = dict(os.environ, PAI_MEMORY_SEMANTIC="on" if semantic else "off",
                   PAI_MEMORY_SEMANTIC_MODEL=model,
                   PAI_MEMORY_SEMANTIC_MODEL_SHA256=sha(f"{model}/model.onnx"),
                   PAI_MEMORY_SEMANTIC_TOKENIZER_SHA256=sha(f"{model}/tokenizer.json"),
                   PAI_MEMORY_SEMANTIC_RUNTIME=runtime)
        self.path = f"{folder}/memory.sock"
        self.log = open(f"{folder}/log", "a")
        # As the product's unit starts it: with a bus root and the forget socket, the loop that does idle work.
        os.makedirs(f"{folder}/bus", exist_ok=True)
        for left in ("memory.sock", "forget.sock"):
            if os.path.exists(f"{folder}/{left}"):
                os.remove(f"{folder}/{left}")
        self.p = subprocess.Popen([binary, "--dir", f"{folder}/store", "--socket", self.path, "--memory-days",
                                   "--keep-days", "60", "--bus-root", f"{folder}/bus",
                                   "--forget-socket", f"{folder}/forget.sock",
                                   "--forget-group", grp.getgrgid(os.getgid()).gr_name],
                                  env=env, stdout=self.log, stderr=self.log)
        for _ in range(600):
            try:
                self.s = socket.socket(socket.AF_UNIX)
                self.s.connect(self.path)
                break
            except OSError:
                assert self.p.poll() is None, open(f"{folder}/log").read()[-2000:]
                time.sleep(0.05)
        self.f = self.s.makefile("rb")
        self.start_ms = (time.perf_counter() - began) * 1000

    def ask(self, **request):
        line = json.dumps(request).encode() + b"\n"
        try:
            self.s.sendall(line)
            got = self.f.readline()
        except OSError:
            got = b""
        if not got:
            # Memory closes a connection left quiet; a new one, as its callers do.
            self.s = socket.socket(socket.AF_UNIX)
            self.s.connect(self.path)
            self.f = self.s.makefile("rb")
            self.s.sendall(line)
            got = self.f.readline()
        answer = json.loads(got)
        assert answer.get("ok"), (request, answer)
        return answer

    def cpu(self):
        return sum(map(int, open(f"/proc/{self.p.pid}/stat").read().rsplit(")", 1)[1].split()[11:13]))

    def quiet(self):
        """Until the process stops working: its embedding thread is done."""
        last, same = self.cpu(), 0
        while same < 4:
            time.sleep(0.05)
            now = self.cpu()
            last, same = now, same + 1 if now == last else 0

    def held(self):
        status = dict(l.split(":", 1) for l in open(f"/proc/{self.p.pid}/status"))
        return {k: int(status[k].split()[0]) // 1024 for k in ("VmRSS", "VmHWM")}

    def stop(self):
        self.p.send_signal(signal.SIGTERM)
        self.p.wait(30)


def vectors(folder):
    for root, _, files in os.walk(f"{folder}/store"):
        for name in files:
            try:
                db = sqlite3.connect(f"file:{root}/{name}?mode=ro", uri=True, timeout=5)
                return {r: array.array("f", b) for r, b in db.execute("SELECT rid, vector FROM semantic_vectors")}
            except sqlite3.DatabaseError:
                continue
    return {}


def tags(folder):
    for root, _, files in os.walk(f"{folder}/store"):
        for name in files:
            try:
                db = sqlite3.connect(f"file:{root}/{name}?mode=ro", uri=True, timeout=5)
                return dict(db.execute("SELECT model, COUNT(*) FROM semantic_vectors GROUP BY model").fetchall())
            except sqlite3.DatabaseError:
                continue
    return {}


ev = [json.loads(l) for l in open(events)]
order = {e["record_id"]: n for n, e in enumerate(ev)}
said = [(order[e["record_id"]], e["record_id"], e["heard"]) for e in ev
        if e["kind"] == "utterance" and e["heard"].strip() and e["person"] == "owner"]
month = []
for l in open(questions):
    q = json.loads(l)
    if q["evidence_ids"] and q["after_record"] in order:
        upto = order[q["after_record"]]
        right = {t for n, i, t in said if n <= upto and i in set(q["evidence_ids"])}
        if right:
            month.append((upto, q["query"]["heard"], right))
month.sort(key=lambda q: q[0])
p = json.load(open(paraphrase))
kept = [k for k in p["kept"] if k["lang"] == "en"]
other = [q for q in p["questions"] if q["lang"] == "en"]
print(f"{len(other)} questions over {len(kept)} kept lines, {len(month)} over {len(said)} lines of a month")

now = int(time.time() * 1000)
span = ev[-1]
stamp = lambda n: now - (len(ev) - n) * 1000 * 60 * 15


def run(label, binary, model, semantic=True):
    folder = tempfile.mkdtemp()
    m = Memory(binary, model, folder, semantic)
    asking = time.perf_counter()
    m.ask(op="search", person=KEPT, query="ready", fused=True)
    m.start_ms += (time.perf_counter() - asking) * 1000
    start = m.held()
    ids = {}
    for n, k in enumerate(kept):
        ids[m.ask(op="remember", person=KEPT, at_unix_ms=now - 100000 + n, text=k["text"])["id"]] = k["id"]
        if n % 16 == 15:
            m.quiet()
    m.quiet()
    other_hits, other_top = {1: 0, 3: 0, 6: 0}, []
    if semantic:
        for q in other:
            answer = m.ask(op="semantic", person=KEPT, query=q["text"], limit=6)
            found = next(v for v in answer.values() if isinstance(v, list))
            top = [ids[x["id"] if isinstance(x, dict) else x[0]] for x in found]
            other_top.append(top)
            for k in other_hits:
                other_hits[k] += q["kept"] in top[:k]
    hits, tops, took, at = {1: 0, 3: 0, 6: 0}, [], [], 0
    for upto, query, right in month:
        sent = 0
        while at < len(said) and said[at][0] <= upto:
            m.ask(op="append", person=MONTH, at_unix_ms=stamp(said[at][0]), heard=said[at][2], said="Okay.")
            at, sent = at + 1, sent + 1
            if sent % 32 == 0:
                m.quiet()
        if sent:
            m.quiet()
        began = time.perf_counter()
        answer = m.ask(op="search", person=MONTH, query=query, fused=True, limit=20, max_bytes=16384)
        took.append((time.perf_counter() - began) * 1000)
        top = list(dict.fromkeys(e.get("heard") or e.get("text") for e in answer["entries"]))[:6]
        tops.append(top)
        for k in hits:
            hits[k] += bool(right & set(top[:k]))
    m.quiet()
    held = m.held()
    took.sort()
    m.stop()
    print(f"{label}: up and first answer {m.start_ms:.0f} ms; vector model {list(tags(folder))}")
    print(f"{label}: kept by meaning first {other_hits[1]} among3 {other_hits[3]} among6 {other_hits[6]} of {len(other)}; "
          f"month, fused search, first {hits[1]} among3 {hits[3]} among6 {hits[6]} of {len(month)}; "
          f"search p50 {took[len(took) // 2]:.1f} ms p90 {took[len(took) * 9 // 10]:.1f} ms; held at start {start['VmRSS']} MB, "
          f"after the month {held['VmRSS']} MB, peak {held['VmHWM']} MB; vectors {tags(folder)}")
    shutil.rmtree(folder)
    right_first = [bool(t) and q["kept"] == t[0] for q, t in zip(other, other_top)]
    right_first += [bool(r & set(t[:1])) for (_, _, r), t in zip(month, tops)]
    return other_top, tops, right_first


old = run("90 MB, tract (base)", base_bin, base_model)
new = run("8-bit, ONNX Runtime (branch)", new_bin, new_model)
run("words only, meaning off (branch)", new_bin, new_model, semantic=False)
print(f"right first: base {sum(old[2])}, branch {sum(new[2])} of {len(old[2])}; wrong to right "
      f"{sum(n and not o for o, n in zip(old[2], new[2]))}, right to wrong {sum(o and not n for o, n in zip(old[2], new[2]))}")
for name, a, b in (("kept", old[0], new[0]), ("month", old[1], new[1])):
    print(f"{name}: same first line {sum(x[:1] == y[:1] for x, y in zip(a, b))} of {len(a)}; "
          f"same lines among the six {sum(len(set(x) & set(y)) for x, y in zip(a, b))} of {sum(map(len, a))}")


def entries(folder):
    for root, _, files in os.walk(f"{folder}/store"):
        for name in files:
            try:
                db = sqlite3.connect(f"file:{root}/{name}?mode=ro", uri=True, timeout=5)
                db.execute("SELECT 1 FROM semantic_vectors LIMIT 1")
                return hashlib.sha256(repr(db.execute("SELECT * FROM entries ORDER BY rid").fetchall()).encode()).hexdigest()
            except sqlite3.DatabaseError:
                continue
    return None


def recall(m, query):
    began = time.perf_counter()
    answer = m.ask(op="recall", person=MONTH, with_room=True, fused=True, recall_v2=True, stem=True,
                   told_first=True, query=query)
    return answer.get("numbering", False), len(answer["entries"]), (time.perf_counter() - began) * 1000


def fill(binary, model, folder, lines):
    m = Memory(binary, model, folder)
    for n, (at, _, text) in enumerate(lines):
        m.ask(op="append", person=MONTH, at_unix_ms=stamp(at), heard=text, said="Okay.")
        if n % 32 == 31:
            m.quiet()
    m.quiet()
    m.ask(op="search", person=MONTH, query="ready", fused=True)
    m.stop()


def count(folder):
    return sum(tags(folder).values())


print("--- the old stored lines: a store filled by the base, then the branch started on it")
folder = tempfile.mkdtemp()
fill(base_bin, base_model, folder, said)
old_tags, stored, before = tags(folder), entries(folder), vectors(folder)
print(f"base left: {len(said)} lines, vectors {old_tags}")
query = month[-1][1]
for label, asking in (("nobody asks", 0), ("a question every 5 s", 5)):
    copy = tempfile.mkdtemp()
    shutil.rmtree(copy)
    shutil.copytree(folder, copy, ignore=shutil.ignore_patterns("*.sock"))
    m = Memory(new_bin, new_model, copy)
    began, last, asked, waits, flags = time.time(), 0, 0, [], []
    while time.time() - began < 900:
        have = tags(copy)
        if len(have) == 1 and not set(have) & set(old_tags) and count(copy) >= len(before):
            break
        if asking and time.time() - last >= asking:
            flag, n, ms = recall(m, query)
            flags.append(flag)
            waits.append(ms)
            last = time.time()
        time.sleep(0.25)
    done = time.time() - began
    time.sleep(1)
    after_flag = recall(m, query)[0]
    print(f"{label}: start {m.start_ms:.0f} ms; all {count(copy)} numbered anew after {done:.1f} s; "
          f"{len(flags)} recalls during it, {sum(flags)} said still numbering, longest {max(waits or [0]):.0f} ms; "
          f"after it: still numbering = {after_flag}; stored lines byte for byte the same: {entries(copy) == stored}; vectors {tags(copy)}")
    print(f"  held {m.held()}")
    m.stop()
print("--- killed in the middle of a question while numbering, and started again")
copy = tempfile.mkdtemp()
shutil.rmtree(copy)
shutil.copytree(folder, copy, ignore=shutil.ignore_patterns("*.sock"))
m = Memory(new_bin, new_model, copy)
time.sleep(10)
m.s = socket.socket(socket.AF_UNIX)
m.s.connect(m.path)
m.f = m.s.makefile("rb")
m.s.sendall(json.dumps(dict(op="recall", person=MONTH, with_room=True, fused=True, query=query)).encode() + b"\n")
m.p.kill()
m.p.wait(30)
mid = tags(copy)
m = Memory(new_bin, new_model, copy)
began = time.time()
flag = recall(m, query)[0]
while time.time() - began < 900 and not (len(tags(copy)) == 1 and not set(tags(copy)) & set(old_tags) and count(copy) >= len(before)):
    time.sleep(0.5)
print(f"at the kill {mid}; started again: says still numbering = {flag}; all numbered after {time.time() - began:.1f} s more; "
      f"stored lines the same: {entries(copy) == stored}; vectors {tags(copy)}")
after = vectors(copy)
alike = sorted(sum(x * y for x, y in zip(before[r], after[r])) for r in before if r in after)
print(f"one line's old number beside its new one (cosine, {len(alike)}): lowest {alike[0]:.3f}, middle {alike[len(alike) // 2]:.3f}")
m.stop()
print("--- the base started on it again (a roll back)")
m = Memory(base_bin, base_model, copy)
began = time.time()
while time.time() - began < 900 and not (list(tags(copy)) == list(old_tags) and count(copy) >= len(before)):
    time.sleep(0.5)
print(f"vectors {tags(copy)} after {time.time() - began:.1f} s; stored lines the same: {entries(copy) == stored}")
m.stop()
print("--- ONNX Runtime can't be loaded")
empty = tempfile.mkdtemp()
m = Memory(new_bin, new_model, empty, runtime="/nonexistent/libonnxruntime.so")
m.ask(op="remember", person=KEPT, at_unix_ms=now, text=kept[0]["text"])
found = m.ask(op="search", person=KEPT, query=kept[0]["text"].split()[-1], fused=True)
print(f"words only: {len(found['entries'])} found by words; recall says still numbering = {recall(m, 'x')[0]}; journal: "
      + "; ".join(l.strip() for l in open(f"{empty}/log") if "semantic" in l))
m.stop()
