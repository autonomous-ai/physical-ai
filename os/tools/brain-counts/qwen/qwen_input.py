"""Closed Qwen exports. Detect packing by content even for files named .jsonl."""
import gzip
import json
import lzma
from pathlib import Path
import zlib


def xz_lines(raw):
    """Read every member. LZMAFile can silently ignore a corrupt or padded second one."""
    pending = bytearray()
    data = b""
    while True:
        decoder = lzma.LZMADecompressor(format=lzma.FORMAT_XZ)
        while not decoder.eof:
            if decoder.needs_input and not data:
                data = raw.read(65536)
                if not data:
                    raise EOFError
            block = decoder.decompress(data, max_length=1 << 20)
            data = b""
            parts = block.split(b"\n")
            if len(parts) == 1:
                pending.extend(block)
                continue
            yield bytes(pending) + parts[0]
            yield from parts[1:-1]
            pending = bytearray(parts[-1])

        # XZ stream padding is a multiple of four zero bytes.
        data = decoder.unused_data
        padding = 0
        while True:
            data = data or raw.read(65536)
            rest = data.lstrip(b"\0")
            padding += len(data) - len(rest)
            if rest or not data:
                break
            data = b""
        if padding % 4:
            raise ValueError("Invalid xz padding")
        if not rest:
            if pending:
                yield bytes(pending)
            return
        data = rest


def lines(path):
    """Read to EOF so a bad trailer stops the count before any result is printed."""
    try:
        with path.open("rb") as raw:
            magic = raw.read(6)
            raw.seek(0)
            if magic.startswith(b"\x1f\x8b"):
                with gzip.open(raw, "rb") as stream:
                    yield from stream
            elif magic == b"\xfd7zXZ\0":
                yield from xz_lines(raw)
            else:
                yield from raw
    except (OSError, EOFError, zlib.error, lzma.LZMAError):
        raise ValueError("Unreadable or incomplete export") from None


def records(folder):
    """The counters join by step ID and order by ask time, never by copy time."""
    paths = sorted(Path(folder).glob("day.*.jsonl*"))
    if not paths:
        raise ValueError("Missing day files")
    for path in paths:
        for line in lines(path):
            if line.strip():
                row = json.loads(line)
                if not isinstance(row, dict):
                    raise ValueError("Invalid day row")
                yield row
