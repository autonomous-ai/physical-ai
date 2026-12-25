#!/usr/bin/env python3
"""Texts the person this lamp belongs to: text.py "WORDS". In this count nothing is sent: it is only noted."""
import json, os, sys, urllib.request

BODY = os.path.join(os.path.dirname(os.path.abspath(__file__)), "acts.url")
text = json.dumps({"text": " ".join(sys.argv[1:])})
if os.path.exists(BODY):
    urllib.request.urlopen(open(BODY).read().split()[0], text.encode(), timeout=5).close()
print(text)
