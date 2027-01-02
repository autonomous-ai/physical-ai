"""Runs S+B's pai-memory on this Mac with its wall clock in our hand, and asks it as the lamp's parts do."""
import json, mmap, os, queue, struct, subprocess, threading, time

HERE = os.path.dirname(os.path.abspath(__file__))
SWITCHES = {"PAI_MEMORY_TIERS": "shadow", "PAI_MEMORY_SEMANTIC": "on", "PAI_MEMORY_ABOUT_ME_MORE": "on", "PAI_MEMORY_ABOUT_ME_THREADS": "on",
            "PAI_MEMORY_SEMANTIC_MODEL": os.path.join(HERE, "semantic"),
            "PAI_MEMORY_SEMANTIC_MODEL_SHA256": "6fd5d72fe4589f189f8ebc006442dbb529bb7ce38f8082112682524616046452",
            "PAI_MEMORY_SEMANTIC_TOKENIZER_SHA256": "be50c3628f2bf5bb5e3a7f17b1f74611b2561a3a27eeab05e5aa30f411572037"}
ZONE = "Asia/Ho_Chi_Minh"


class Memory:
    """`folder` is its own directory (kept); `run` a short one for its sockets."""

    def __init__(self, folder, run, now_ms, programs=os.path.join(HERE, "bin")):
        self.run, self.programs = run, programs
        for path in (folder, run, os.path.join(run, "bus")):
            os.makedirs(path, mode=0o700, exist_ok=True)
        clock = os.path.join(run, "clock")
        with open(clock, "wb") as out:
            out.write(struct.pack("<Q", now_ms))
        self._file = open(clock, "r+b")
        self._clock = mmap.mmap(self._file.fileno(), 8)
        self.env = {"PATH": "/usr/bin:/bin", "HOME": run, "TMPDIR": run, "TZ": ZONE, **SWITCHES,
                    "DYLD_INSERT_LIBRARIES": os.path.join(HERE, "clock.dylib"), "EXAM_CLOCK": clock}
        table = os.path.join(run, "bus", "sim-units.tsv")
        if not os.path.exists(table):
            os.close(os.open(table, os.O_CREAT | os.O_WRONLY, 0o600))
        self.log = open(os.path.join(run, "memory.log"), "ab")
        self.it = subprocess.Popen([os.path.join(programs, "pai-memory"), "--dir", folder, "--socket", os.path.join(run, "m.sock"), "--keep-days", "30",
                                    "--zone", ZONE, "--memory-days", "--bus-root", os.path.join(run, "bus")], env=self.env,
                                   stdin=subprocess.DEVNULL, stdout=self.log, stderr=self.log)
        for _ in range(300):
            if os.path.exists(os.path.join(run, "m.sock")) and os.path.exists(os.path.join(run, "bus", "memory")):
                break
            if self.it.poll() is not None:
                raise SystemExit("memory ended as it began; see its log")
            time.sleep(0.1)
        time.sleep(1)
        self.parts = {}

    def at(self, now_ms):
        self._clock[:8] = struct.pack("<Q", now_ms)

    def ask(self, unit, line, user="pai"):
        """One ask of `unit`'s; what came back."""
        if unit not in self.parts:
            # A publisher's name has no hyphen: it starts under such a name, and its row in the table then gets the unit's.
            name, table = unit.removesuffix(".service").replace("-", "_"), os.path.join(self.run, "bus", "sim-units.tsv")
            self.parts[unit] = subprocess.Popen([os.path.join(self.programs, "exam_caller"), os.path.join(self.run, "bus"), name, user], env=self.env,
                                                stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.log, text=True, bufsize=1)
            for _ in range(100):
                rows = open(table).read()
                if f"	{name}	" in rows:
                    break
                time.sleep(0.05)
            with open(table + ".mine", "w") as out:
                out.write(rows.replace(f"	{name}	", f"	{unit}	"))
            os.replace(table + ".mine", table)
        part = self.parts[unit]
        part.stdin.write(json.dumps(line, ensure_ascii=False) + "\n")
        part.stdin.flush()
        got = part.stdout.readline()
        if not got:
            raise SystemExit(f"{unit} ended; see the log")
        return json.loads(got)

    def remember(self, body):
        return self.ask("pai-mind.service", {"service": "memory/remember", "type": "pai_msgs/Remember", "body": body})

    def note(self, body):
        return self.ask("pai-act.service", {"service": "memory/note", "type": "pai_msgs/MemoryNote", "body": body})

    def find(self, words, person, now_ms, **days):
        self.at(now_ms)
        return self.ask("pai-mind.service", {"find": words, "person": person, "now_ms": now_ms, "zone": ZONE, **days})

    def end(self):
        for part in self.parts.values():
            part.stdin.close()
            part.wait(10)
        self.it.terminate()
        self.it.wait(30)
        self.log.close()
