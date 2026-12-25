"""Runs another test here with only the model changed: the thinking's Qwen (RELAY_ROUTE=qwen/v1), no thinking, in the talk's place (the PM's 8061428111, 4). TEST=b29.py. Written on 25 Dec at 15:57, before any run."""
import os, runpy, sys
import pick16 as K
was = K.stream
def stream(body, *a, **k):
    body = {**body, "model": "qwen/qwen4-35b-a3b", "reasoning_effort": "none"}; body.pop("thinking", None); return was(body, *a, **k)
K.stream = stream; sys.argv = [os.environ["TEST"]]; runpy.run_path(os.environ["TEST"], run_name="__main__")
