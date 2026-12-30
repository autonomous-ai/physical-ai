// Every released topic and service still says what it is (`.info`), in the package as npm packs it:
// Rebrand, 29 Dec: that of a topic no longer sent was undefined, which names.d.ts says it never is.
import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const RELEASED = JSON.parse(readFileSync(new URL("../../reference/released.json", import.meta.url), "utf8"));
const attribute = (name) => name.toLowerCase().replace(/[^a-z0-9]+/g, "_").replace(/^_+|_+$/g, "");

test("every released name of the packed package has its info, and none is back in the catalog", async () => {
  const folder = mkdtempSync(join(tmpdir(), "pai-packed-"));
  try {
    // Without prepack: it writes src/pai_library.json, which another test reads at the same time.
    const here = fileURLToPath(new URL("..", import.meta.url));
    const [{ filename }] = JSON.parse(execFileSync("npm", ["pack", "--ignore-scripts", "--json", "--pack-destination", folder], { cwd: here, encoding: "utf8" }));
    execFileSync("tar", ["-xzf", join(folder, filename), "-C", folder]);
    const { api, catalog } = await import(pathToFileURL(join(folder, "package", "src", "index.js")));
    for (const kind of ["topics", "services"]) {
      const shape = Object.keys(Object.values(catalog[kind])[0]).filter((key) => key !== "refused");
      const names = RELEASED[kind];
      const silent = names.filter((name) => !api[kind][attribute(name)].info);
      assert.deepEqual(silent, [], `${silent.length} of ${names.length} ${kind} have no info`);
      for (const name of names) {
        const { info } = api[kind][attribute(name)];
        assert.ok((info.summary || name in catalog[kind]) && shape.every((key) => key in info), `${name}: ${JSON.stringify(info)}`);
      }
    }
    assert.match(api.topics.voice_activity.info.summary, /^No longer sent: read voice\/state/);
    assert.ok(!("voice/activity" in catalog.topics));
    assert.equal(api.topics.voice_activity.info.kind, "unknown");
    for (const [name, type] of [["mood_state", "pai_msgs/MoodState"], ["humans_seems", "pai_msgs/HumanSeems"]]) {
      assert.deepEqual([api.topics[name].info.kind, api.topics[name].info.type], ["latest", type]);
    }
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});
