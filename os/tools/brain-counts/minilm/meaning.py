#!/usr/bin/env python3
"""Does memory's meaning search find what you meant, also in other words? Bars and what is not covered: README.md
beside this file.

    python3 -I meaning.py --binary PAI_MEMORY --model DIR [--runtime LIB] [--out FILE]
    python3 -I meaning.py --self-test

Talks to `pai-memory --memory-days` on its own socket (one JSON line per request), as ../memory-same/same.py does.
Plants invented kept things for two invented people, waits until every one has its vector, then asks
`{"op":"semantic"}` (the model's own ranking, nothing else) and scores each ask: the right kept thing first, in the
top 6, or, for an ask about something never planted, nothing found. Every name and word is invented. No network, no
lamp. --runtime is ONNX Runtime's library, which the 8-bit branch (`nine/sentence-made-8bit`) needs and the base
ignores.
"""
import argparse
import json
import os
import pathlib
import shutil
import socket
import sqlite3
import subprocess
import tempfile
import time

DAY = 86_400_000
ORLA, BRAM = ("p-" + pair * 8 for pair in ("a1", "b2"))
MODEL_SHA256 = "6fd5d72fe4589f189f8ebc006442dbb529bb7ce38f8082112682524616046452"
TOKENIZER_SHA256 = "be50c3628f2bf5bb5e3a7f17b1f74611b2561a3a27eeab05e5aa30f411572037"
# The product unit's switches that touch what is kept or read (os/deploy/product/pai-memory.service).
ENV = {"PAI_MEMORY_TIERS": "shadow", "PAI_MEMORY_SEMANTIC": "on", "PAI_MEMORY_ABOUT_ME_MORE": "on",
       "PAI_MEMORY_ABOUT_ME_THREADS": "on", "PAI_MEMORY_SEMANTIC_MODEL_SHA256": MODEL_SHA256,
       "PAI_MEMORY_SEMANTIC_TOKENIZER_SHA256": TOKENIZER_SHA256}
TOP = 6  # a recall tells at most 6 entries (memory-days.md, "Meaning search")
OLD = 27  # days back for the "old day" kept things; the product keeps 30 (--keep-days 30)

# tag -> (person, text, days ago). The "old" ones sit 27 days back, every other one in the last 20 days.
KEPT = {
    "o_sister": (ORLA, "Orla's sister is called Tamsin and she lives in Galway", 19),
    "o_marmalade": (ORLA, "Orla bakes marmalade on Sunday mornings", 18),
    "o_bike": (ORLA, "Orla's bike is red", 18),
    "o_allergy": (ORLA, "Orla is allergic to shellfish", 17),
    "o_job": (ORLA, "Orla works night shifts as a radiographer at the hospital", 17),
    "o_cat": (ORLA, "Orla's cat is named Biscuit", 16),
    "o_car": (ORLA, "Orla drives a small grey hatchback", 16),
    "o_dentist": (ORLA, "Orla's dentist appointment is on the fourteenth", 15),
    "o_book": (ORLA, "Orla is reading a novel about lighthouse keepers", 15),
    "o_coffee": (ORLA, "Orla takes her coffee black with no sugar", 14),
    "o_fear": (ORLA, "Orla is scared of heights", 14),
    "o_garden": (ORLA, "Orla grows tomatoes and basil on the balcony", 13),
    "o_cousin": (ORLA, "Orla's cousin Pell pilots the ferry to the islands", 13),
    "o_lang": (ORLA, "Orla is learning Portuguese for a trip to Lisbon", 12),
    "o_run": (ORLA, "Orla runs five kilometres along the canal every Tuesday", 12),
    "o_piano": (ORLA, "Orla played the piano as a child but gave it up at twelve", 11),
    "o_birthday": (ORLA, "Orla's birthday is on the third of March", 11),
    "o_wifi": (ORLA, "The wifi password is written on the back of the fridge calendar", 10),
    "o_keys": (ORLA, "Orla keeps the spare house key under the blue flowerpot", 10),
    "o_doctor": (ORLA, "Orla's doctor is Dr Ferrand at the Elm Street practice", 9),
    "o_vegetarian": (ORLA, "Orla stopped eating meat last spring", 9),
    "o_sleep": (ORLA, "Orla can't sleep without the window open a little", 8),
    "o_song": (ORLA, "Orla's favourite song is an old sea shanty her grandfather sang", 8),
    "o_neighbour": (ORLA, "The neighbour Quill borrowed Orla's ladder and has not returned it", 7),
    "o_gift": (ORLA, "Orla wants to give Tamsin a pair of hiking boots", 6),
    "o_movie": (ORLA, "Orla fell asleep halfway through the space film", 5),
    "o_plant": (ORLA, "Orla's fern is dying because it gets too much sun", 4),
    "o_phone": (ORLA, "Orla cracked her phone screen on the stairs", 3),
    "o_old_tent": (ORLA, "Orla lent her tent to a friend from the climbing club", OLD),
    "o_old_course": (ORLA, "Orla signed up for a pottery class on Thursday evenings", OLD),
    "o_old_debt": (ORLA, "Orla owes Bram twenty euros for the concert tickets", OLD),
    # Kept in Vietnamese (said so): Orla likes beef pho in the morning; her grandmother lives in Da Lat; she left her
    # umbrella at the coffee shop.
    "o_vi_pho": (ORLA, "Orla thích ăn phở bò vào buổi sáng", 6),
    "o_vi_grand": (ORLA, "Bà ngoại của Orla sống ở Đà Lạt", 5),
    "o_vi_umbrella": (ORLA, "Orla để quên cái ô ở quán cà phê", 2),
    "b_violin": (BRAM, "Bram plays the violin in a string quartet", 19),
    "b_dog": (BRAM, "Bram's dog Pebble is afraid of thunder", 17),
    "b_job": (BRAM, "Bram repairs old clocks in a shop near the market", 15),
    "b_allergy": (BRAM, "Bram can't eat peanuts", 14),
    "b_brother": (BRAM, "Bram's brother Odran is a chef in Marseille", 12),
    "b_holiday": (BRAM, "Bram is going camping in the mountains in August", 10),
    "b_back": (BRAM, "Bram hurt his back lifting a wardrobe", 8),
    "b_tea": (BRAM, "Bram drinks mint tea before bed", 7),
    "b_team": (BRAM, "Bram supports the local rugby team", 5),
    "b_glasses": (BRAM, "Bram needs new reading glasses", 3),
    "b_old_boat": (BRAM, "Bram sold his old rowing boat to a fisherman", OLD),
    "b_old_move": (BRAM, "Bram moved into the flat above the bakery", OLD),
    # Kept in Vietnamese: Bram bought an old bicycle; Bram studies Vietnamese every Monday evening.
    "b_vi_bike": (BRAM, "Bram đã mua một chiếc xe đạp cũ", 4),
    "b_vi_lesson": (BRAM, "Bram học tiếng Việt mỗi tối thứ Hai", 2),
}

# (kind, person, question, the tag it means or None for "never planted"). Asked as the person would, about
# themselves. "other words" shares no content word with its kept thing.
ASKS = [
    ("other_words", ORLA, "which food gives me a reaction", "o_allergy"),
    ("other_words", ORLA, "what do I do for work", "o_job"),
    ("other_words", ORLA, "how do I take my morning drink", "o_coffee"),
    ("other_words", ORLA, "what am I afraid of", "o_fear"),
    ("other_words", ORLA, "where is the extra door key hidden", "o_keys"),
    ("other_words", ORLA, "what vegetables do I have growing outside", "o_garden"),
    ("other_words", ORLA, "which language am I studying", "o_lang"),
    ("other_words", ORLA, "when do I go jogging", "o_run"),
    ("other_words", ORLA, "what happened to my mobile", "o_phone"),
    ("other_words", ORLA, "why is my houseplant unwell", "o_plant"),
    ("other_words", ORLA, "am I a vegetarian", "o_vegetarian"),
    ("other_words", ORLA, "what instrument did I learn when I was little", "o_piano"),
    ("other_words", BRAM, "what does my pet fear", "b_dog"),
    ("other_words", BRAM, "what is my trade", "b_job"),
    ("other_words", BRAM, "what injury do I have", "b_back"),
    ("other_words", BRAM, "which nut am I allergic to", "b_allergy"),
    ("other_words", BRAM, "what do I drink at night", "b_tea"),
    ("other_words", BRAM, "where am I travelling this summer", "b_holiday"),
    ("other_words", BRAM, "which sport do I follow", "b_team"),
    ("other_words", BRAM, "I can't see small print well, what do I need", "b_glasses"),
    ("names", ORLA, "who is Tamsin", "o_sister"),
    ("names", ORLA, "what does Pell do", "o_cousin"),
    ("names", ORLA, "what is Biscuit", "o_cat"),
    ("names", ORLA, "what did Quill take", "o_neighbour"),
    ("names", ORLA, "who is Dr Ferrand", "o_doctor"),
    ("names", ORLA, "what am I getting Tamsin", "o_gift"),
    ("names", BRAM, "tell me about Pebble", "b_dog"),
    ("names", BRAM, "what does Odran do for a living", "b_brother"),
    ("old_day", ORLA, "a few weeks ago I lent something to someone from climbing, what was it", "o_old_tent"),
    ("old_day", ORLA, "last month I joined some evening class, which one", "o_old_course"),
    ("old_day", ORLA, "back then, who did I say I owe money to", "o_old_debt"),
    ("old_day", BRAM, "a while ago I got rid of something that floats, what was it", "b_old_boat"),
    ("old_day", BRAM, "where did I move to last month", "b_old_move"),
    # Vietnamese questions for English kept things: what am I allergic to; what is my job; what is my cat's name;
    # where is the spare key; when is my birthday; which language am I learning; what is my dog afraid of; what does
    # my brother do.
    ("vi_to_en", ORLA, "tôi bị dị ứng với món gì", "o_allergy"),
    ("vi_to_en", ORLA, "tôi làm nghề gì", "o_job"),
    ("vi_to_en", ORLA, "con mèo của tôi tên là gì", "o_cat"),
    ("vi_to_en", ORLA, "chìa khóa dự phòng ở đâu", "o_keys"),
    ("vi_to_en", ORLA, "sinh nhật của tôi là ngày nào", "o_birthday"),
    ("vi_to_en", ORLA, "tôi đang học ngôn ngữ nào", "o_lang"),
    ("vi_to_en", BRAM, "con chó của tôi sợ gì", "b_dog"),
    ("vi_to_en", BRAM, "anh trai tôi làm nghề gì", "b_brother"),
    ("en_to_vi", ORLA, "what do I like for breakfast", "o_vi_pho"),
    ("en_to_vi", ORLA, "where does my grandmother live", "o_vi_grand"),
    ("en_to_vi", ORLA, "where did I leave my umbrella", "o_vi_umbrella"),
    ("en_to_vi", BRAM, "did I get a bicycle", "b_vi_bike"),
    ("en_to_vi", BRAM, "when is my language lesson", "b_vi_lesson"),
    ("not_known", ORLA, "what is my blood type", None),
    ("not_known", ORLA, "what is my passport number", None),
    ("not_known", ORLA, "how many children do I have", None),
    ("not_known", ORLA, "which football team do I support", None),
    ("not_known", BRAM, "when is my birthday", None),
    ("not_known", BRAM, "what car do I drive", None),
    ("not_known", BRAM, "what is my cat called", None),
    # How many children do I have.
    ("not_known", BRAM, "tôi có bao nhiêu con", None),
]
KINDS = ["other_words", "names", "old_day", "vi_to_en", "en_to_vi", "not_known"]


class Memory:
    """One store folder served by one binary."""

    def __init__(self, root, binary, env):
        self.root = pathlib.Path(root)
        self.sock = self.root / "m.sock"
        self.err = self.root / "stderr"
        args = [str(binary), "--dir", str(self.root / "store"), "--socket", str(self.sock), "--keep-days", "30",
                "--utc-offset-minutes", "0", "--memory-days"]
        with open(self.err, "wb") as err:
            self.proc = subprocess.Popen(args, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=err,
                                         env={**os.environ, **env})
        until = time.monotonic() + 60  # the 8-bit build makes its model as it starts
        while True:
            if self.proc.poll() is not None:
                raise SystemExit(f"VOID: {binary} exited {self.proc.returncode}: {self.stderr()}")
            try:
                self.ask({"op": "status"})
                return
            except OSError:
                if time.monotonic() > until:
                    raise SystemExit(f"VOID: {binary} not ready in 60 s: {self.stderr()}")
                time.sleep(0.05)

    def stderr(self):
        return self.err.read_text(errors="replace")[-800:]

    def semantic_line(self):
        return next((line for line in self.err.read_text(errors="replace").splitlines() if "semantic" in line), None)

    def ask(self, request):
        with socket.socket(socket.AF_UNIX) as s:
            s.settimeout(30)
            s.connect(str(self.sock))
            s.sendall(json.dumps(request).encode() + b"\n")
            data = b""
            while not data.endswith(b"\n"):
                got = s.recv(65536)
                if not got:
                    raise ConnectionError("closed before an answer")
                data += got
        return json.loads(data)

    def must(self, request):
        answer = self.ask(request)
        if answer.get("ok") is not True:
            raise SystemExit(f"VOID: refused {request}: {answer}")
        return answer

    def vectors(self, missing=False):
        """How many kept things have a vector, or (missing=True) the words of those without one."""
        db = sqlite3.connect(f"file:{self.root / 'store/memory-days.sqlite3'}?mode=ro", uri=True)
        try:
            if missing:
                return [r[0] for r in db.execute("SELECT text FROM entries e WHERE kind='kept' AND active=1 AND "
                                                 "NOT EXISTS (SELECT 1 FROM semantic_vectors v WHERE v.rid=e.rid)")]
            return db.execute("SELECT count(*) FROM semantic_vectors").fetchone()[0]
        except sqlite3.OperationalError as error:
            return [str(error)] if missing else 0
        finally:
            db.close()

    def stop(self):
        self.proc.terminate()
        self.proc.wait(10)


def score(found, want, ids):
    """found: [{"id","score"}] closest first, in the asker's scope; want: a tag or None; ids: tag -> id (its own
    person's). One ask's marks."""
    got = [f["id"] for f in found]
    top = found[0]["score"] if found else None
    if want is None:
        # The product counts any score above 0 a hit (days.rs, the fused meaning list), so nothing found is a pass.
        return {"pass": not [f for f in found if f["score"] > 0], "top_score": top}
    rank = got.index(ids[want]) + 1 if ids[want] in got else None
    return {"first": rank == 1, "top": rank is not None and rank <= TOP, "rank": rank, "top_score": top}


def tally(marks):
    """marks: [(kind, mark)]. Per kind: n, first, top (or pass), and for not_known how many sit below every right
    first answer's score (a floor could tell them apart)."""
    out = {kind: {"n": 0} for kind in KINDS}
    right = [m["top_score"] for kind, m in marks if kind != "not_known" and m["first"]]
    floor = min(right) if right else None
    for kind, m in marks:
        k = out[kind]
        k["n"] += 1
        if kind == "not_known":
            k["pass"] = k.get("pass", 0) + m["pass"]
            below = m["top_score"] is None or (floor is not None and m["top_score"] < floor)
            k["below_every_right_first"] = k.get("below_every_right_first", 0) + below
        else:
            k["first"] = k.get("first", 0) + m["first"]
            k["top"] = k.get("top", 0) + m["top"]
    out["lowest_right_first_score"] = floor
    return out


def count(args):
    env = {**ENV, "PAI_MEMORY_SEMANTIC_MODEL": str(pathlib.Path(args.model).expanduser().resolve())}
    if args.runtime:
        env["PAI_MEMORY_SEMANTIC_RUNTIME"] = str(pathlib.Path(args.runtime).expanduser().resolve())
    binary = pathlib.Path(args.binary).resolve()
    root = pathlib.Path(tempfile.mkdtemp(prefix="minilm-", dir="/tmp"))
    try:
        m = Memory(root, binary, env)
        said = m.semantic_line()
        if said != "pai-memory: semantic backend=local":
            raise SystemExit(f"VOID: {binary} says {said!r}, not the model loaded")
        now = int(time.time() * 1000)
        ids = {}
        for tag, (person, text, ago) in sorted(KEPT.items(), key=lambda kv: -kv[1][2]):
            ids[tag] = m.must({"op": "remember", "person": person, "at_unix_ms": now - ago * DAY, "text": text,
                               "source_ids": []})["id"]
        # Keeps are embedded on their own thread; each find also queues missing ones. Wait for every vector but the
        # newest keep's: a made vector is written at the next keep (`Local::settle`), and with no keep after it the
        # newest one is found from memory but not written (seen on the Studio, 29 Dec: found first, never in the table).
        began = time.monotonic()
        while m.vectors() < len(KEPT) - 1:
            if time.monotonic() - began > 300:
                raise SystemExit(f"VOID: {m.vectors()} of {len(KEPT)} vectors in 300 s; none for "
                                 f"{m.vectors(missing=True)}; {m.stderr()}")
            for person in (ORLA, BRAM):
                m.must({"op": "semantic", "person": person, "query": "warm up", "limit": 1})
            time.sleep(0.2)
        made_s = round(time.monotonic() - began, 1)
        tag_of = {(KEPT[k][0], v): k for k, v in ids.items()}  # ids count per person
        marks, rows, times = [], [], []
        for kind, person, question, want in ASKS:
            t = time.monotonic()
            found = m.must({"op": "semantic", "person": person, "query": question, "limit": 20})["found"]
            times.append(time.monotonic() - t)
            mark = score(found, want, ids)
            marks.append((kind, mark))
            rows.append({"kind": kind, "person": person, "ask": question, "want": want, **mark,
                         "got": [(tag_of.get((person, f["id"]), f["id"]), f["score"]) for f in found[:3]]})
        m.stop()
        times.sort()
        result = {"binary": str(binary), "semantic": said, "kept": len(KEPT), "asks": len(ASKS),
                  "vectors_made_s": made_s, "ask_ms_p50": round(times[len(times) // 2] * 1000, 1),
                  "ask_ms_max": round(times[-1] * 1000, 1), "kinds": tally(marks), "rows": rows}
    finally:
        shutil.rmtree(root, ignore_errors=True)
    for kind in KINDS:
        k = result["kinds"][kind]
        line = (f"pass {k['pass']}/{k['n']}, below every right first {k['below_every_right_first']}/{k['n']}"
                if kind == "not_known" else f"first {k['first']}/{k['n']}, top {TOP} {k['top']}/{k['n']}")
        print(f"{kind:12} {line}", flush=True)
    text = json.dumps(result, indent=1, ensure_ascii=False)
    pathlib.Path(args.out).write_text(text + "\n") if args.out else print(text)


def self_test():
    ids = {"a": 1, "b": 2}
    found = [{"id": 2, "score": 0.6}, {"id": 1, "score": 0.5}]
    assert score(found, "b", ids) == {"first": True, "top": True, "rank": 1, "top_score": 0.6}
    assert score(found, "a", ids)["rank"] == 2 and not score(found, "a", ids)["first"]
    assert score(found[:1], "a", ids) == {"first": False, "top": False, "rank": None, "top_score": 0.6}
    seven = [{"id": 10 + i, "score": 0.9 - i / 100} for i in range(6)] + [{"id": 1, "score": 0.1}]
    assert score(seven, "a", ids)["rank"] == 7 and not score(seven, "a", ids)["top"]
    assert score([], None, ids) == {"pass": True, "top_score": None}
    assert score([{"id": 9, "score": -0.1}], None, ids)["pass"]
    assert not score([{"id": 9, "score": 0.01}], None, ids)["pass"]
    t = tally([("names", {"first": True, "top": True, "top_score": 0.5}),
               ("names", {"first": False, "top": True, "top_score": 0.7}),
               ("not_known", {"pass": False, "top_score": 0.4}),
               ("not_known", {"pass": False, "top_score": 0.6})])
    assert t["names"] == {"n": 2, "first": 1, "top": 2}
    assert t["not_known"] == {"n": 2, "pass": 0, "below_every_right_first": 1}
    assert t["lowest_right_first_score"] == 0.5
    # The data: every ask means a planted tag, every tag is unique text, every kind asked.
    assert all(want is None or want in KEPT for _, _, _, want in ASKS)
    assert len({text for _, text, _ in KEPT.values()}) == len(KEPT)
    assert {kind for kind, *_ in ASKS} == set(KINDS)
    assert all(KEPT[w][0] == p for _, p, _, w in ASKS if w), "an ask must mean its own person's kept thing"
    print("self-test ok")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--binary")
    p.add_argument("--model", help="the MiniLM model's directory (model.onnx, tokenizer.json)")
    p.add_argument("--runtime", help="ONNX Runtime's library (the 8-bit branch only)")
    p.add_argument("--out")
    p.add_argument("--self-test", action="store_true")
    a = p.parse_args()
    self_test() if a.self_test else count(a) if a.binary and a.model else p.error("--binary and --model, or --self-test")
