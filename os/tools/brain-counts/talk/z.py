#!/usr/bin/env python3
"""Runs a reader over runs whose .jsonl files are packed: a file that isn't there is read from its .gz.
   python3 -B ~/lamp-tools/readers/z.py READER.py ARGS…   (from ~/lamp-camera, like the reader itself)"""
import builtins, gzip, io, os, pathlib, runpy, sys
_open, _exists, _isfile = builtins.open, os.path.exists, os.path.isfile
def _packed(p):
    try: q = os.fspath(p)
    except TypeError: return None
    return q + '.gz' if isinstance(q, str) and not _exists(q) and _exists(q + '.gz') else None
def op(p, mode='r', *a, **k):
    z = _packed(p) if not set(mode) & set('wax+') else None
    if not z: return _open(p, mode, *a, **k)
    if 'b' in mode: return gzip.open(z, 'rb')
    return gzip.open(z, 'rt', encoding=k.get('encoding') or 'utf-8', errors=k.get('errors'))
builtins.open = io.open = op
os.path.exists = lambda p: _exists(p) or bool(_packed(p))
os.path.isfile = lambda p: _isfile(p) or bool(_packed(p))
_pe, _pf = pathlib.Path.exists, pathlib.Path.is_file
pathlib.Path.exists = lambda s, **k: _pe(s, **k) or bool(_packed(s))
pathlib.Path.is_file = lambda s, **k: _pf(s, **k) or bool(_packed(s))
sys.argv = sys.argv[1:]
sys.path.insert(0, os.path.dirname(os.path.abspath(sys.argv[0])))
runpy.run_path(sys.argv[0], run_name='__main__')
