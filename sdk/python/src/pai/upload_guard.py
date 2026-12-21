"""Shared with pai's upload commands. Never include matching content in diagnostics."""

import math
import re
from collections import Counter

_TOKEN = re.compile(
    rb"sk[-_][A-Za-z0-9_-]{16,}|(?:AKIA|ASIA)[A-Z0-9]{16}|AIza[\w-]{35}"
    rb"|gh[pousr]_[A-Za-z0-9]{30,}|github_pat_[\w]{40,}|ya29\.[\w.-]{24,}"
    rb"|-----BEGIN (?:[A-Z0-9]+ )*PRIVATE KEY-----"
    rb"|(?i:xi-api-key)[\"']?\s*[:=,]\s*[\"']?[\w+/=-]{12,}"
)
_ASSIGNMENT = re.compile(
    rb"(?i:key|token|secret)[\"']?\s*[:=]\s*[\"']?([\w+/.=-]{20,256})"
)


def _likely_secret(value):
    counts = Counter(value)
    return sum(n * math.log2(len(value) / n) for n in counts.values()) >= 3.5 * len(value)


def credential_error(path, data):
    """Return the first suspicious location, or None. Scan bytes, including binary assets."""
    token = _TOKEN.search(data)
    pos = token.start() if token else len(data)
    for match in _ASSIGNMENT.finditer(data, 0, pos):
        if _likely_secret(match[1]):
            pos = match.start()
            break
    if pos == len(data):
        return None
    line = data.count(b"\n", 0, pos) + 1
    name = path.encode("utf-8", "replace")
    safe = "***" if _TOKEN.search(name) or _ASSIGNMENT.search(name) else path
    return f"{safe}:{line}: possible credential (***), read it from an environment variable instead."
