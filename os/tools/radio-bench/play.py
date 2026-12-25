#!/usr/bin/env python3
"""Plays one 16 kHz mono WAV into a virtual lamp's microphone, in real time, and says when the lamp spoke.

    play.py RUN_DIR SOUND.wav [--after 6] [--ends SECONDS]

The lamp must run with `--page-audio` (its socket is RUN_DIR/page-audio.sock, framing in crates/sim/src/page_audio.rs).
Nothing is played on this computer. Prints one JSON line: when the lamp's sound began, counted from the sound's first
sample and, with --ends, from the end of the question. The words are on the lamp's own bus, not here."""
import argparse, array, json, os, socket, struct, threading, time, wave

BLOCK = 640  # 20 ms of 16 kHz S16LE


def frames(sock, said, began):
    rest = b""
    while True:
        try:
            got = sock.recv(65536)
        except OSError:
            return
        if not got:
            return
        rest += got
        while len(rest) >= 5:
            kind, size = struct.unpack("<BI", rest[:5])
            if len(rest) < 5 + size:
                break
            payload, rest = rest[5:5 + size], rest[5 + size:]
            if kind == 2 and max(map(abs, array.array("h", payload[: size // 2 * 2])), default=0) > 200:
                said.append(time.monotonic() - began[0])


def main():
    ask = argparse.ArgumentParser(description=__doc__)
    ask.add_argument("run"), ask.add_argument("sound")
    ask.add_argument("--after", type=float, default=6)
    ask.add_argument("--ends", type=float)
    args = ask.parse_args()
    with wave.open(args.sound) as sound:
        assert (sound.getframerate(), sound.getnchannels(), sound.getsampwidth()) == (16000, 1, 2), "16 kHz mono S16"
        pcm = sound.readframes(sound.getnframes())
    pcm += bytes(int(args.after * 50) * BLOCK)
    sock = socket.socket(socket.AF_UNIX)
    sock.connect(os.path.join(args.run, "page-audio.sock"))
    said, began = [], [time.monotonic()]
    threading.Thread(target=frames, args=(sock, said, began), daemon=True).start()
    for index in range(0, len(pcm), BLOCK):
        due = began[0] + index / BLOCK * 0.02
        time.sleep(max(0, due - time.monotonic()))
        block = pcm[index:index + BLOCK]
        sock.sendall(struct.pack("<BI", 1, len(block)) + block)
    sock.close()
    first = next((at for at in said if args.ends is None or at > args.ends), None)
    print(json.dumps({"sound": os.path.basename(args.sound), "spoke": first is not None,
                      "first_sound_s": first and round(first, 2),
                      "after_the_question_s": first and args.ends and round(first - args.ends, 2),
                      "spoke_before_its_end": bool(args.ends and any(at <= args.ends for at in said))}))


if __name__ == "__main__":
    main()
