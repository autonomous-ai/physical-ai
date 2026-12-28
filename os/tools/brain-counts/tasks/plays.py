#!/usr/bin/env python3
"""The real `pai-tasks`, a hundred jobs a person asked for: each begins once, and what came of it is told once.

    python3 -B os/tools/brain-counts/tasks/plays.py PAI_TASKS [--each 25] [--at-once 4]

No scene plays the real program: the virtual lamp stands in for it. Here it runs whole, on a store and a bus of its own,
beside a scripted Harness (`harness`) that starts nothing. No model, no lamp, no word of a person's.

Eight kinds: `one` job; `two` at once, each with its own answer; `refused`, which its agent never took; `uncertain`, whose launch could not be confirmed; `twice`, the same
yes given two times; `anew`, `pai-tasks` killed and started again while the agent works; `cut`, the
same while the job is being handed to it; `long`, whose answer is a list of eighty things. A job is right when
- Harness was asked to start it once, no more;
- `tasks/progress` said it began, and then how it ended, with the agent's own answer;
- `tasks/read` has that answer whole, however long, also once it was told;
- that word is owed to whoever asked (`untold`), and no longer once it was told (`tasks/work_told`).
Each wrong one says why. The times are printed, and judge nothing."""
import argparse, concurrent.futures, json, os, shutil, signal, socket, statistics, subprocess, sys, tempfile, time

HERE = os.path.dirname(os.path.abspath(__file__))
MACHINE = "0123456789abcdef0123456789abcdef"
KINDS = ("one", "two", "refused", "uncertain", "twice", "anew", "cut", "long")
# How long a play waits for what must come. Its watch looks at each job every half minute at the latest.
PATIENCE = 45


class Lamp:
    def __init__(self, program, *, answer_ended=False):
        self.answer_ended = answer_ended
        self.program, self.runs = program, 0
        self.dir = tempfile.mkdtemp(prefix="tc", dir="/tmp")
        for name in ("home", "bus", "state"):
            os.mkdir(os.path.join(self.dir, name), 0o700)
        shutil.copy(os.path.join(HERE, "harness"), self.path("home", "harness"))
        os.chmod(self.path("home", "harness"), 0o755)
        targets = {"desk": {"machine_id": MACHINE, "project": "~/p", "engine": "codex"}}
        with open(self.path("targets.json"), "w") as file:
            json.dump({"version": 1, "targets": targets}, file)
        os.chmod(self.path("targets.json"), 0o600)
        self.start()

    def path(self, *names):
        return os.path.join(self.dir, *names)

    def start(self):
        voice = self.path("state", "voice")
        if os.path.exists(voice):
            os.remove(voice)
        self.log = open(self.path("log"), "a")
        self.process = subprocess.Popen(
            [self.program, "serve", "--enable", "--folder-missing", *(["--answer-ended", "--reply-named"] if self.answer_ended else []), "--watch", "--progress", "--close-told", "--boot-id", "count",
             "--dir", self.path("state", "store"), "--socket", self.path("state", "ask"), "--voice-socket", voice,
             "--bus-root", self.path("bus"), "--targets", self.path("targets.json"),
             "--harness", self.path("home", "harness")],
            env={"HOME": self.path("home"), "PATH": "/usr/bin:/bin:/usr/local/bin"}, stdout=self.log, stderr=self.log)
        self.wait(self.listens, "it never began")

    def listens(self):
        try:
            return self.ask({"op": "status"}).get("ok")
        except (FileNotFoundError, ConnectionRefusedError):
            return False

    def end(self, how=signal.SIGTERM):
        self.process.send_signal(how)
        self.process.wait()
        self.log.close()

    def wait(self, what, why):
        until = time.monotonic() + PATIENCE
        while time.monotonic() < until:
            if (found := what()):
                return found
            time.sleep(0.02)
        raise Wrong(why)

    def ask(self, request):
        with socket.socket(socket.AF_UNIX) as line:
            line.settimeout(10)
            line.connect(self.path("state", "voice"))
            line.sendall((json.dumps(request) + "\n").encode())
            with line.makefile("rb") as answer:
                return json.loads(answer.readline())

    def guard(self):
        status, self.runs = self.ask({"op": "status"}), self.runs + 1
        self.session = status["summary"]["session_id"]
        return {"store_id": status["store_id"], "revision": status["revision"], "request_id": "count-%d" % self.runs}

    def prepared(self, number, words):
        job = self.ask({"op": "prepare", "guard": self.guard(), "text": "JOB%d %s" % (number, words), "target": "desk"})
        if not job.get("ok"):
            raise Wrong("not prepared: %s" % job.get("error"))
        return job

    def yes(self, number, job, request=None):
        request = request or {"op": "confirm", "guard": self.guard(), "id": job["id"], "session_id": self.session,
                              "prepared_digest": job["prepared_digest"], "cause": "line-%d" % number}
        return request, self.ask(request)

    def progress(self):
        try:
            with open(self.path("bus", "tasks", "progress", "latest"), "rb") as file:
                kept = file.read()
        except FileNotFoundError:
            return {}
        return json.loads(kept[kept.index(b"\n") + 1:]) if kept else {}

    def work(self, job, status):
        return next((work for work in self.progress().get("tasks", ())
                     if work["id"] == job["id"] and work["status"] == status), None)

    def started(self, number):
        try:
            with open(self.path("home", "calls.jsonl")) as file:
                calls = [json.loads(line) for line in file if line.endswith("\n")]
        except FileNotFoundError:
            return []
        return [call for call in calls if call["args"][0] == "new" and any(
            ("JOB%d " % number) in word for word in call["args"])]


class Wrong(Exception):
    pass


def followed(lamp, number, job, asked, works, long=False):
    """A job's end is said with its own answer, owed, told, and then no longer owed. The seconds: begun, ended."""
    lamp.wait(lambda: lamp.work(job, "started") or lamp.work(job, "done"), "it never said the job began")
    begun = time.monotonic() - asked
    done = lamp.wait(lambda: lamp.work(job, "done"), "its end was never said")
    over = time.time() - lamp.started(number)[0]["at"] - works
    answer = "Done with JOB%d." % number
    if long:
        answer = "\n".join("%d. Thing %d of JOB%d." % (n, n, number) for n in range(1, 81))
    if done.get("note") != (answer if not long else answer[:299] + "…"):
        raise Wrong("told another answer: %s" % done.get("note"))
    whole = {"op": "read", "store_id": lamp.progress()["store_id"], "id": job["id"]}
    for when in ("before", "after"):
        if (read := lamp.ask(whole)).get("note") != answer:
            raise Wrong("%s it was told, not the whole answer: %s" % (when, read))
        if when == "before":
            told(lamp, job, done)
    if (times := len(lamp.started(number))) != 1:
        raise Wrong("started %d times" % times)
    return begun, over


def told(lamp, job, work):
    if work.get("untold") is None:
        raise Wrong("its end is owed to nobody")
    answer = lamp.ask({"op": "work_told", "store_id": lamp.progress()["store_id"], "id": job["id"], "word": work["untold"]})
    if not answer.get("told"):
        raise Wrong("the telling was not taken: %s" % answer.get("error"))
    lamp.wait(lambda: not any(one["id"] == job["id"] and "untold" in one for one in lamp.progress()["tasks"]),
              "still owed once it was told")


def play(program, kind, seed):
    """[(why it is wrong, or None, its times)] for each job of the play."""
    lamp, works = Lamp(program), 0.5 + (seed % 5) * 0.5
    try:
        if kind in ("refused", "uncertain"):
            job = lamp.prepared(1, kind.upper())
            asked = time.monotonic()
            lamp.yes(1, job)
            status = "failed" if kind == "refused" else "unsure"
            work = lamp.wait(lambda: lamp.work(job, status), f"never reported {status}")
            if kind == "refused" and not work.get("why") and not work.get("note"):
                raise Wrong("failed, and no reason")
            told(lamp, job, work)
            if (times := len(lamp.started(1))) != 1:
                raise Wrong("started %d times" % times)
            return [(None, (time.monotonic() - asked, None))]
        count = 2 if kind == "two" else 1
        jobs = [(number, lamp.prepared(number, "WORKS%s%s" % (works, {"cut": " SLOWLY", "long": " LONG"}.get(kind, "")))) for number in range(1, count + 1)]
        asked = time.monotonic()
        for number, job in jobs:
            request, answer = lamp.yes(number, job)
            if not answer.get("ok"):
                raise Wrong("the yes was not taken: %s" % answer.get("error"))
            if kind == "twice":
                lamp.yes(number, job, request)
        if kind == "cut":
            lamp.wait(lambda: lamp.started(1), "never handed over")
        if kind == "anew":
            taken = lambda: lamp.ask({"op": "get_task", "id": 1})["task"]["dispatch"]["state"] == "accepted"
            lamp.wait(taken, "its agent never took it")
            time.sleep(works * (seed % 4) / 4)
        if kind in ("anew", "cut"):
            lamp.end(signal.SIGKILL)
            lamp.start()
        results = []
        for number, job in jobs:
            try:
                results.append((None, followed(lamp, number, job, asked, works, kind == "long")))
            except Wrong as why:
                results.append((str(why), None))
        return results
    except Wrong as why:
        return [(str(why), None)]
    finally:
        lamp.end()
        if "--keep" in sys.argv:
            print(lamp.dir)
        else:
            shutil.rmtree(lamp.dir)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("program")
    parser.add_argument("--each", type=int, default=25)
    parser.add_argument("--at-once", type=int, default=4)
    parser.add_argument("--kinds", default=",".join(KINDS))
    parser.add_argument("--keep", action="store_true")
    args = parser.parse_args()
    plays = [(kind, seed) for kind in args.kinds.split(",") for seed in range(args.each if kind != "two" else (args.each + 1) // 2)]
    right, wrong, ends = {}, [], []
    with concurrent.futures.ThreadPoolExecutor(args.at_once) as pool:
        for (kind, seed), jobs in zip(plays, pool.map(lambda one: play(args.program, *one), plays)):
            for why, times in jobs:
                good, all_of = right.get(kind, (0, 0))
                right[kind] = (good + (why is None), all_of + 1)
                if why:
                    wrong.append("%s, seed %d: %s" % (kind, seed, why))
                elif times[1] is not None:
                    ends.append(times[1])
    print("\n".join(wrong))
    if ends:
        print("its end said after the agent's: %.2f s in the middle, %.2f s at most" % (statistics.median(ends), max(ends)))
    good, all_of = (sum(column) for column in zip(*right.values()))
    print("ROW | pai-tasks | %d of %d | program %d, lamp 0 | kinds: %s" % (
        good, all_of, all_of, ", ".join("%s %d/%d" % (kind, *right[kind]) for kind in right)))
    sys.exit(bool(wrong))


if __name__ == "__main__":
    main()
