"""What it costs the lamp to pack the day's record as it is written, and to answer one question out of a packed hour (contract 0.124).

    sudo nice -n 19 python3 -I pack.py FILE...        plain files of the record (`Record/day.<hour>.jsonl`), or copies of them

It reads them, writes nothing anywhere, and prints sizes and times alone: no word, no id, no name. `pai-memory` packs in Rust, by the same
method and at the same level: the seconds are of the same order, the sizes near enough the same."""
import json
import sys
import time
import zlib


def main(paths):
    for n, path in enumerate(paths, 1):
        with open(path, "rb") as file:
            rows = file.readlines()
        plain = sum(map(len, rows))
        packs, out, longest, began = zlib.compressobj(6, wbits=31), [], 0, time.process_time()
        for row in rows:
            at = time.perf_counter()
            out.append(packs.compress(row) + packs.flush(zlib.Z_SYNC_FLUSH))
            longest = max(longest, time.perf_counter() - at)
        took, packed = time.process_time() - began, b"".join(out)
        print(f"file {n}: {len(rows)} rows, {plain / 1e6:.1f} MB plain, {len(packed) / 1e6:.2f} MB packed as written (1/{plain / max(len(packed), 1):.0f}), "
              f"{took:.2f} s of one processor for all of it, {1000 * longest:.1f} ms for the slowest row")
        # One question: every row of the id in the middle, and of what it came from.
        wanted = next((json.loads(row).get("id") for row in rows[len(rows) // 2:] if b'"id"' in row), None)
        began = time.perf_counter()
        text = zlib.decompressobj(wbits=31).decompress(packed)
        opened = time.perf_counter() - began
        found = sum(json.dumps(wanted).encode() in row for row in text.split(b"\n"))
        print(f"file {n}: one question out of it: {opened:.2f} s to unpack, {time.perf_counter() - began:.2f} s with its {found} rows found")


if __name__ == "__main__":
    main(sys.argv[1:]) if sys.argv[1:] else sys.exit(__doc__)
