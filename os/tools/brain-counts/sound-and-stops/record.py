"""What the counts here share: reading a list's folder, or the sorted day, as the lamp wrote it. No words are printed by any of them."""
import base64, glob, gzip, json, os


def op(path):
    return gzip.open(path, "rt", errors="replace") if path.endswith("gz") else open(path, errors="replace")


def rd(folder, name):
    """(header, message) of one topic: from a list's `lamp/`, or from the day's `topics/<day>/`."""
    paths = [p for g in ("/lamp/", "/topics/*/", "/") for p in glob.glob(folder + g + name + ".jsonl*")]
    for path in paths[:1]:
        for line in op(path):
            try:
                x = json.loads(line)
                b = json.loads(base64.b64decode(x["payload_b64"])) if "payload_b64" in x else x.get("b") or x.get("payload")
                head = x.get("header") or x.get("h") or x
                if b is not None and "at_us" in head:
                    yield head, b
            except (ValueError, KeyError, AttributeError):
                pass


def rows(folder, name):
    """The lines of `bus` or `cases` in a list's folder."""
    path = f"{folder}/{name}.jsonl"
    path = path if os.path.exists(path) else path + ".gz"
    if not os.path.exists(path):
        return
    for line in op(path):
        try:
            yield json.loads(line)
        except ValueError:
            pass
