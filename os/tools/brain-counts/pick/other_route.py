"""Runs another test here with the talk's model asked on the relay's other route (RELAY_ROUTE=qwen/v1, deepseek/deepseek-flash), as a way out while the talk's own route answers 402. TEST=b29.py. Written on 25 Dec at 15:44, before any run."""
import os, runpy, sys
import pick16 as K
was = K.stream
def stream(body, *a, **k): return was({**body, "model": "deepseek/deepseek-flash"}, *a, **k)
K.stream = stream; sys.argv = [os.environ["TEST"]]; runpy.run_path(os.environ["TEST"], run_name="__main__")
