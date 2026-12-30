#!/usr/bin/env python3
"""A reader for `first_words.py --reader`, on this Mac and nowhere else: it speaks the lamp's live form on a port of this machine alone and has the sound read by a command here.

    python3 -B -I reader_here.py --port 8765 -- COMMAND … {}      {} stands for the sound's file (WAV, 16 kHz, one channel); what the command prints on stdout are the words
    python3 -B -I reader_here.py --test

Nobody on another machine reaches it (127.0.0.1), and nothing is sent on. The sound lies in a folder for this login alone for as long as the command runs, and is deleted then. It prints for each piece how long it was and how many words came back, never a word.
A command that ends with an error, or takes over 60 s, is no "nothing was said": it's answered with what is no answer, and `first_words.py` stops there. A socket merely closed it would take for no words, and count them as lost.
**It isn't the lamp's own reader.** So it says whether words are there to be read, by one and the same reader for both cuts, and not that the lamp's would have had them."""
import argparse, base64, hashlib, json, os, re, socket, struct, subprocess, sys, tempfile, threading, wave

RATE = 16_000


def frames(back):
    while len(head := back.read(2)) == 2:
        op, masked, size = head[0] & 15, head[1] >> 7, head[1] & 127
        if size > 125:
            size = struct.unpack("!H" if size == 126 else "!Q", back.read(2 if size == 126 else 8))[0]
        key = back.read(4) if masked else b"\0\0\0\0"
        data = back.read(size)
        yield op, bytes(one ^ key[n % 4] for n, one in enumerate(data)) if any(key) else data


def frame(op, data):
    size = bytes([len(data)]) if len(data) < 126 else b"\x7e" + struct.pack("!H", len(data))
    return bytes([0x80 | op]) + size + data


def words_of(command, pcm):
    with tempfile.TemporaryDirectory() as folder:
        path = os.path.join(folder, "piece.wav")
        with wave.open(path, "wb") as file:
            file.setnchannels(1), file.setsampwidth(2), file.setframerate(RATE), file.writeframes(pcm)
        done = subprocess.run([part.replace("{}", path) for part in command], capture_output=True, text=True, timeout=60, cwd=folder, stdin=subprocess.DEVNULL)
        if done.returncode:
            raise RuntimeError(f"the reader ended with {done.returncode}")
        return " ".join(done.stdout.split())


def answer(line, command, out=print):
    with line, line.makefile("rb") as back:
        head = b""
        while (row := back.readline()) not in (b"\r\n", b""):
            head += row
        key = re.search(rb"(?im)^sec-websocket-key:\s*(\S+)", head)
        if not key:
            return
        accept = base64.b64encode(hashlib.sha1(key[1] + b"258EAFA5-E914-47DA-95CA-C5AB0DC85B11").digest())
        line.sendall(b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: " + accept + b"\r\n\r\n")
        pcm = bytearray()
        for op, data in frames(back):
            if op == 2:
                pcm += data
            elif op == 8:
                return
            elif op == 1 and json.loads(data).get("type") == "CloseStream":
                break
        try:
            said = words_of(command, bytes(pcm))
        except (RuntimeError, subprocess.TimeoutExpired, OSError) as error:
            # Without the words: what the command had to say could hold some.
            out(f"{len(pcm) / 2 / RATE:.1f} s: NOT READ, {type(error).__name__}")
            line.sendall(frame(1, b"NOT READ"))
            return
        out(f"{len(pcm) / 2 / RATE:.1f} s: {len(said.split())} words")
        line.sendall(frame(1, json.dumps({"type": "Results", "is_final": True, "channel": {"alternatives": [{"transcript": said}]}}).encode()) + frame(8, b"\x03\xe8"))


def serve(port, command, out=print):
    door = socket.create_server(("127.0.0.1", port))
    return door, threading.Thread(target=lambda: [answer(door.accept()[0], command, out) for _ in iter(int, 1)], daemon=True)


def test():
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    import first_words
    said = []
    # The "reader" says how long the file is that it was given, and that nobody else may look at it.
    code = "import os,sys,wave; w=wave.open(sys.argv[1]); print('secret', w.getnframes(), w.getframerate(), oct(os.stat(os.path.dirname(sys.argv[1])).st_mode)[-3:])"
    for command, words in (([sys.executable, "-c", code, "{}"], "secret 40000 16000 700"), ([sys.executable, "-c", "raise SystemExit(3)", "{}"], None), ([sys.executable, "-c", "pass", "{}"], "")):
        door, runs = serve(0, command, said.append)
        runs.start()
        try:
            got = first_words.read(f"127.0.0.1:{door.getsockname()[1]}", b"\1\0" * 40_000)
        except ValueError:
            got = None
        # A reader that failed is no empty reading.
        assert got == words, (got, words)
    assert said == ["2.5 s: 4 words", "2.5 s: NOT READ, RuntimeError", "2.5 s: 0 words"], said
    print("all as it should be")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--port", type=int, default=8765), asks.add_argument("--test", action="store_true"), asks.add_argument("command", nargs="*")
    given = asks.parse_args()
    if given.test:
        return test()
    if not any("{}" in part for part in given.command):
        asks.error("behind --, the command that reads a file, with {} where its name goes")
    door, runs = serve(given.port, given.command, lambda text: print(text, flush=True))
    print(f"listening on 127.0.0.1:{given.port}, for this machine alone", flush=True)
    runs.start()
    runs.join()


if __name__ == "__main__":
    main()
