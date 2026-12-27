"""Local fixture for the stream's image input, scoped to one synthetic Mac lamp."""

import json
import os
import shlex
import threading
import time
from base64 import b64encode
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


def desk_model(root, bin_dir, record):
    # Only the actual JPEG in the current request selects the reply. The
    # model has no scene timing cue and can't discover arbitrary objects.
    class Model(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_POST(self):
            body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
            parts = body["messages"][-1]["content"]
            images = (
                [
                    part["image_url"]["url"].split(",")[-1]
                    for part in parts
                    if part["type"] == "image_url"
                ]
                if isinstance(parts, list)
                else []
            )
            image = images[-1] if images else ""
            prompt = body["messages"][0]["content"]
            answer = record
            matched = "no frame"
            if image:
                matched = "unknown"
                for label in ["before", "after"]:
                    if (
                        image
                        == b64encode((root / (label + ".jpg")).read_bytes()).decode()
                    ):
                        matched = label
                        break
                with (root / "camera.log").open("a") as f:
                    print(
                        (root / "scene-clock").read_text().split()[0], matched, file=f
                    )
                if matched != "unknown":
                    caption = (
                        "a notebook on a desk"
                        if matched == "before"
                        else "a red box beside the notebook on the desk"
                    )
                    if "\nseen:" in prompt:
                        # The day log requests a caption separately from the stream.
                        answer = "seen: " + caption
                        if len(images) == 2:
                            changed = "yes" if images[0] != images[1] else "no"
                            answer = "changed: " + changed + "\n" + answer
                    else:
                        answer = record.replace("seeing: nothing", "seeing: " + caption)
                        if matched == "after":
                            answer = answer.replace(
                                "awareness: nothing new",
                                "awareness: a red box is on the desk",
                            )
            if prompt.startswith("Answer with one word"):
                answer = "ok"

            def event(delta, reason=None):
                data = {
                    "id": "desk",
                    "object": "chat.completion.chunk",
                    "model": "lamp-stream",
                    "created": 0,
                    "choices": [{"index": 0, "delta": delta, "finish_reason": reason}],
                }
                return "data: " + json.dumps(data) + "\n\n"

            time.sleep(0.2)
            data = (
                event({"role": "assistant", "content": answer})
                + event({}, "stop")
                + "data: [DONE]\n\n"
            ).encode()
            self.send_response(200)
            self.send_header("Content-Type", "text/event-stream")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

    server = ThreadingHTTPServer(("127.0.0.1", 0), Model)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    origin = "http://127.0.0.1:" + str(server.server_port)
    # Retain the simulator's choice of process, bus, permissions and clock.
    # Pass the fixture model options to the stock thought executable.
    out = root / "bin"
    out.mkdir()
    for path in bin_dir.glob("pai-*"):
        if path.name != "pai-thought" and path.is_file() and os.access(path, os.X_OK):
            (out / path.name).symlink_to(path)
    (root / "fixture.token").write_text("fixture-only")
    (root / "fixture.models").write_text(
        "pai-thought lamp-stream " + origin + "/api/v1/ai/v1/qwen/v1\n"
    )
    (root / "fixture.json").write_text(
        json.dumps(
            {
                "llm_base_url": origin + "/v1",
                "llm_credential_file": str(root / "fixture.token"),
                "llm_model": "lamp-stream",
            }
        )
    )
    wrapper = out / "pai-thought"
    wrapper.write_text(
        """#!/bin/bash
args=()
while [ "$#" -gt 0 ]; do
    case "$1" in
        --second-config|--models) shift 2 ;;
        *) args+=("$1"); shift ;;
    esac
done
exec """
        + shlex.join(
            [
                str(bin_dir / "pai-thought"),
                "--second-config",
                str(root / "fixture.json"),
                "--models",
                str(root / "fixture.models"),
            ]
        )
        + """ "${args[@]}"
"""
    )
    wrapper.chmod(0o700)
    return server, out
