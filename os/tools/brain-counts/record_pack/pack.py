"""What it costs the lamp to pack the day's record as it is written, and to answer one question out of a packed hour (contract 0.124).

    sudo nice -n 19 python3 -I pack.py FILE...        plain files of the record (`Record/day.<hour>.jsonl`), or copies of them

Each file is packed twice: `as it was` row by row, and with `what happened once`, each thing in a world's `happened.entries` a part of its
own that is written once in the file, as `pai_ipc::day_record::world` does it.

It reads them, writes nothing anywhere, and prints sizes and times alone: no word, no id, no name. `pai-memory` packs in Rust, by the same
method and at the same level: the seconds are of the same order, the sizes near enough the same."""
import hashlib
import json
import sys
import time
import zlib


def once(rows):
    """The rows with each thing that happened as a part."""
    had = set()
    for row in rows:
        try:
            told = json.loads(row)
            entries = told["words"]["world"]["happened"]["entries"]
        except (ValueError, KeyError, TypeError):
            yield row
            continue
        parts = []
        for k, entry in enumerate(entries):
            text = json.dumps(entry, separators=(",", ":"), ensure_ascii=False)
            name = hashlib.sha256(text.encode()).hexdigest()[:16]
            entries[k] = {"part": name}
            if name not in had:
                had.add(name)
                parts.append({"what": "part", "by": told.get("by"), "is": name, "text": text})
        yield "".join(json.dumps(one, separators=(",", ":"), ensure_ascii=False) + "\n" for one in (*parts, told)).encode()


def main(paths):
    for n, path in enumerate(paths, 1):
        with open(path, "rb") as file:
            rows = file.readlines()
        pack(f"file {n}, as it was", rows)
        pack(f"file {n}, what happened once", list(once(rows)))


def pack(n, rows):
    plain = sum(map(len, rows))
    packs, out, longest, began = zlib.compressobj(6, wbits=31), [], 0, time.process_time()
    for row in rows:
        at = time.perf_counter()
        out.append(packs.compress(row) + packs.flush(zlib.Z_SYNC_FLUSH))
        longest = max(longest, time.perf_counter() - at)
    took, packed = time.process_time() - began, b"".join(out)
    print(f"{n}: {len(rows)} rows, {plain / 1e6:.1f} MB plain, {len(packed) / 1e6:.2f} MB packed as written (1/{plain / max(len(packed), 1):.0f}), "
          f"{took:.2f} s of one processor for all of it, {1000 * longest:.1f} ms for the slowest row")
    # One question: every row of the id in the middle, and of what it came from.
    wanted = next((json.loads(row.splitlines()[-1]).get("id") for row in rows[len(rows) // 2:] if b'"id"' in row), None)
    began = time.perf_counter()
    text = zlib.decompressobj(wbits=31).decompress(packed)
    opened = time.perf_counter() - began
    found = sum(json.dumps(wanted).encode() in row for row in text.split(b"\n"))
    print(f"{n}: one question out of it: {opened:.2f} s to unpack, {time.perf_counter() - began:.2f} s with its {found} rows found")


if __name__ == "__main__":
    main(sys.argv[1:]) if sys.argv[1:] else sys.exit(__doc__)
