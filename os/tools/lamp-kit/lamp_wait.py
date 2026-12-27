#!/usr/bin/env python3
"""How long pai-memory takes to find lines, beside the lamp's own memory and never in it.

    python3 lamp_wait.py /opt/pai/memory/current/pai-memory memory-days.sqlite3 /opt/pai/memory/models/semantic

The store is a made-up month (8,007 lines, their vectors in it). It is copied to a new folder in /tmp, a second pai-memory is started on
the copy with a socket of its own and no bus, 60 questions are asked in each of three ways, and all of it is removed. The lamp's
own store, socket and unit are not touched. Prints times only. A program of today's gives 50 lines at most, however many are asked."""
import json, os, shutil, socket, subprocess, sys, tempfile, time

ASKED = ("when does the tram leave", "who is allergic to nuts", "what did we decide about the kitchen", "where are the spare keys",
         "which day is the concert", "what is my sister's name", "how much was the fine", "what should I bring on friday", "who called about the poster",
         "what time is the dentist", "did we order the paint", "what is the plan for sunday")
program, store, model, lines = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4]) if len(sys.argv) > 4 else 50
folder = tempfile.mkdtemp(prefix="pm-wait-")
try:
    os.mkdir(kept := os.path.join(folder, "kept"), 0o700)
    shutil.copy(store, kept)
    door = os.path.join(folder, "s")
    mine = {"PATH": os.environ["PATH"], "PAI_MEMORY_SEMANTIC": "on", "PAI_MEMORY_SEMANTIC_MODEL": model, **({"PAI_MEMORY_BENCH_WIDE": "on"} if lines > 50 else {}),
            "PAI_MEMORY_SEMANTIC_MODEL_SHA256": "6fd5d72fe4589f189f8ebc006442dbb529bb7ce38f8082112682524616046452",
            "PAI_MEMORY_SEMANTIC_TOKENIZER_SHA256": "be50c3628f2bf5bb5e3a7f17b1f74611b2561a3a27eeab05e5aa30f411572037"}
    run = subprocess.Popen([program, "--dir", kept, "--socket", door, "--keep-days", "4000", "--utc-offset-minutes", "420", "--memory-days"],
                           env=mine, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    begun = time.time()
    while time.time() - begun < 90 and run.poll() is None:
        try:
            line = socket.socket(socket.AF_UNIX)
            line.connect(door)
            break
        except OSError:
            time.sleep(0.1)
    else:
        sys.exit("it did not start")
    read = line.makefile("r")
    print("started after s", round(time.time() - begun, 1))

    def ask(**asked):
        a = time.time()
        line.sendall(json.dumps(asked).encode() + b"\n")
        answer = json.loads(read.readline())
        if not answer.get("ok"):
            sys.exit(f"refused: {answer.get('error')}")
        return (time.time() - a) * 1000, len(answer.get("entries", []))
    for name, fused, after in (("words alone", False, False), ("words and meaning", True, False), ("the same, a line kept just before", True, True)):
        took = []
        for i in range(60):
            words = f"{ASKED[i % 12]} {i // 12 or ''}".strip()
            if after:
                ask(op="append", person="p-0123456789abcdef", at_unix_ms=1893456000000 + i, heard=f"tobias: {words}, I wonder")
            took.append(ask(op="search", person="p-0123456789abcdef", query=words, recall_v2=True, stem=True, fused=fused, limit=lines, max_bytes=65536))
        ms = sorted(t for t, _ in took)
        print(f"{name}: first {took[0][0]:.0f} ms, median {ms[30]:.0f}, 54 of 60 within {ms[53]:.0f}, most {ms[-1]:.0f}, over 350 ms {sum(t > 350 for t in ms)} of 60, lines {sorted(n for _, n in took)[30]}")
    print("load", os.getloadavg())
finally:
    if "run" in globals():
        run.kill()
        run.wait()
    shutil.rmtree(folder)
