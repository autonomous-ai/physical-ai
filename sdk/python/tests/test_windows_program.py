"""The simulator must stop descendants even when their parent has already exited."""

import os
import socket
import sys
import time

import pytest


@pytest.mark.skipif(os.name != "nt", reason="Windows job objects")
@pytest.mark.parametrize("exit_first", [False, True])
def test_program_tree(tmp_path, exit_first):
    from pai._windows_program import WindowsProgram
    from pai.testing import _end_group

    child = """
import pathlib, socket, time
s = socket.socket()
s.bind(('127.0.0.1', 0))
s.listen()
pathlib.Path('port').write_text(str(s.getsockname()[1]))
time.sleep(60)
"""
    boot = f"""
import subprocess, sys, time
assert sys.stdin.read() == ''
subprocess.Popen([sys.executable, '-I', '-S', '-c', {child!r}])
if not {exit_first}:
    time.sleep(60)
"""
    process = WindowsProgram([sys.executable, "-I", "-S", "-u", "-c", boot],
                             cwd=tmp_path, env=os.environ.copy())
    try:
        if exit_first:
            assert process.wait(timeout=15) == 0
        ready = tmp_path / "port"
        deadline = time.monotonic() + 15
        while not ready.exists() or not ready.stat().st_size:
            assert time.monotonic() < deadline, "child failed to start"
            time.sleep(0.02)
        endpoint = ("127.0.0.1", int(ready.read_text()))
        with socket.socket() as probe:
            with pytest.raises(OSError):
                probe.bind(endpoint)
            assert _end_group(process)
            assert process.wait(timeout=5) is not None
            probe.bind(endpoint)
    finally:
        assert _end_group(process)
        process.stdout.close()
        process.stderr.close()
