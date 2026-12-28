"""Record lines.tsv once with the lamp's ElevenLabs request. No model or network for --test.

Use the same BASE (through /v1), VOICE, KEY and MODEL as voice_ways/ways.py.
Set OUT to a fresh private folder. Keep it for a restart. No parallel runs.
First audio is the first sample received, including connection setup.
"""
import json
import os
from pathlib import Path
import sys
from time import monotonic_ns
from urllib import error, request
import wave


class NoRedirect(request.HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


def lines():
    rows = [s.split("\t") for s in Path(__file__).with_name("lines.tsv").read_text().splitlines()]
    assert [i for i, _, _ in rows] == [f"{i:02}" for i in range(1, 81)]
    assert len({text for _, _, text in rows}) == len(rows)
    return rows


def record(out, model, send):
    out.mkdir(parents=True, exist_ok=True, mode=0o700)
    for i, kind, text in lines():
        dest = out / f"{i}.wav"
        token = out / f"{i}.started"
        if dest.exists():
            continue
        # A lost reply must not spend a second call or silently replace a bad clip.
        token.touch(exist_ok=False)
        start = monotonic_ns()
        with send(text) as data:
            first = data.read(2)
            delay = (monotonic_ns() - start) // 1_000_000
            pcm = first + data.read()
        if not pcm or len(pcm) % 2:
            raise ValueError("no complete PCM")
        with wave.open(str(token), "wb") as w:
            w.setparams((1, 2, 24000, 0, "NONE", "NONE"))
            w.writeframes(pcm)
        token.rename(dest)
        row = f"{i}\t{kind}\t{model}\t{delay}\t{len(pcm)//2}"
        with (out / "first-ms.tsv").open("a") as log:
            print(row, file=log)
        print(row, flush=True)


def main():
    if sys.argv[1:] == ["--test"]:
        from io import BytesIO
        from tempfile import TemporaryDirectory
        with TemporaryDirectory() as folder:
            out = Path(folder)
            record(out, "fixture", lambda _: BytesIO(bytes(4800)))
            record(out, "fixture", lambda _: sys.exit("duplicate"))
            assert len(list(out.glob("*.wav"))) == 80
            with wave.open(str(out / "80.wav")) as w:
                assert w.getnframes() == 2400 and w.getframerate() == 24000
        return
    env = os.environ
    needed = ["OUT", "BASE", "VOICE", "KEY"]
    if not all(env.get(k) for k in needed):
        sys.exit("Runner needs OUT, BASE, VOICE and KEY. No requests sent.")
    model = env.get("MODEL", "eleven_v4_turbo")
    base = env["BASE"].rstrip("/")
    if not base.startswith("https://"):
        sys.exit("Use the approved HTTPS speech endpoint.")
    url = f"{base}/text-to-speech/{env['VOICE']}/stream?output_format=pcm_24000"
    op = request.build_opener(NoRedirect)
    def send(text):
        body = json.dumps({"text": text, "model_id": model, "voice_settings": {"speed": 1.0}}).encode()
        headers = {"Content-Type": "application/json", "xi-api-key": env["KEY"],
                   "User-Agent": "brain-counts/1.0"}
        response = op.open(request.Request(url, body, headers), timeout=40)
        if response.headers.get_content_type() not in ("application/octet-stream", "audio/pcm", "audio/x-pcm"):
            response.close()
            raise ValueError("unexpected response format")
        return response

    try:
        record(Path(env["OUT"]), model, send)
    except error.HTTPError as exc:
        sys.exit(f"Stopped on HTTP {exc.code}. Keep the clips already made.")
    except Exception as exc:
        sys.exit(f"Stopped on {type(exc).__name__}. Keep the clips already made.")


if __name__ == "__main__":
    main()
