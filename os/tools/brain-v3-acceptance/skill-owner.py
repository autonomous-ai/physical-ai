"""Install and remove only the test's skills on one disposable virtual lamp."""
import json
import os
from pathlib import Path
import subprocess
import sys
import time


def manage(program, folder, case):
    env = dict(os.environ, PAI_BUS_ROOT=str(folder/"bus"), LAMPOS_CONTAINER="1")
    root = folder/"skills"
    tools = folder/"skills-tools"/"tools.json"
    name = case["skill"]

    def cli(verb, *args):
        command = [program, verb, "--dir", root]
        if verb != "say-folder":
            command.extend(["--state-dir", folder/"skills-state"])
        proc = subprocess.run([*command, *args], capture_output=True, text=True, env=env, timeout=10)
        print(verb, proc.returncode, proc.stdout.strip(), proc.stderr.strip(), flush=True)
        proc.check_returncode()

    def install(skill, colour):
        source = folder/"source"/skill
        source.mkdir(parents=True)
        (source/"SKILL.md").write_text(f"---\nname: {skill}\ndescription: Show the {skill.replace('-', ' ')} signal when requested.\n---\n")
        (source/"skill.toml").write_text(f'''kind = "installable"
version = "1.0.0"
tool = "{skill.replace('-', '_')}"
[permissions]
light = true
[[do]]
light = {{ colour = "{colour}", level = 4, for = "3s" }}
''')
        cli("install", source)

    def wait_for(label, test):
        until = time.monotonic() + 12
        while not test():
            if time.monotonic() >= until:
                raise RuntimeError(f"{label} did not happen")
            time.sleep(.1)
        print(label, flush=True)

    def active(skill):
        return tools.is_file() and skill in json.loads(tools.read_text()).get("skills", {}).values()

    wait_for("catalog ready", tools.is_file)
    install(name, case["colour"])
    wait_for("added", lambda: active(name))
    if case["part"] == "broken":
        install("desk-beacon", "green")
        wait_for("beacon added", lambda: active("desk-beacon"))
    if case["part"] == "remove":
        # The next request is after a successful tool result, never a blind delay.
        log = folder/"brain"/"model.asked.jsonl"
        while not (log.is_file() and '"role":"tool"' in log.read_text().replace(" ", "")):
            time.sleep(.1)
        cli("remove", name)
        wait_for("removed", lambda: not active(name))
        assert not (root/name).exists()
    if case["part"] == "broken":
        # An installed folder goes bad. The CLI would reject this on a new install.
        path = root/name/"skill.toml"
        path.write_text(path.read_text() + case["damage"])
        cli("say-folder")
        wait_for("bad skill withdrawn", lambda: not active(name))
        assert active("desk-beacon")
    (folder/"owner.json").write_text(json.dumps({"done":case["part"]}))
    while True:
        time.sleep(1)


if __name__ == "__main__":
    lamp = Path(sys.argv[1])
    manage(Path(sys.argv[2]).with_name("pai-skills"), lamp, json.loads((lamp/"cases.json").read_text())["cases"][0])
