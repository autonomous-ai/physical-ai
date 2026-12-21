"""Run against the installed creator wheel with the staged FILAMENT example."""
from contextlib import closing
import json
import shutil

import pytest
from pai import environments, sim_scenes, testing


@pytest.mark.parametrize("physics,music", [(False,False),(True,False),(False,True),(True,True)])
def test_independent_folder_switches(tmp_path, physics, music, club_folder):
    source = club_folder
    name = "second-set"
    folder = tmp_path/name
    folder.mkdir()
    def write(filename, obj):
        (folder/filename).write_text(json.dumps(obj), encoding="utf-8")
    info = dict(name=name, remix_of="dj-club")
    if physics:
        info["physics"] = "mujoco"
        shutil.copyfile(source/"physics.json", folder/"physics.json")
    if music:
        info["music"] = "club"
    write("environment.json", info)
    # Copied scene data and attribution must not override the new folder.
    write("scene.json", dict(environments.read(source/"scene.json"), name=name, music="club", physics={}))
    write("challenge.json", dict(environments.read(source/"challenge.json"), room=name))
    scene, moment, facts, _ = environments.practice(folder, name, 0)
    assert ("physics" in scene) == physics
    assert ("music" in scene) == music
    with closing(testing.lamp_bridge(record=False)) as bridge:
        testing.FakeBody(bridge)
        testing.FakeRing(bridge)
        testing.seed_catalog(bridge)
        player = sim_scenes.Player(bridge, lambda _: None, lambda: 0.)
        player.scene(scene)
        bridge.emit("sim/facts", facts, keep=True)
        assert (player.physics is not None) == physics
        player.local_practice = True
        player.play(dict(moment=moment["name"]))
        assert (player.deck is not None) == music
        player.local_practice = False
        player.play(dict(moment=moment["name"]))
        assert player.deck is None


def test_fixed_scenery_only(club_folder):
    from pai.dj_physics import Club

    world = environments.read(club_folder / "physics.json")
    world["loose"] = []
    with closing(testing.lamp_bridge(record=False)) as bridge:
        testing.FakeBody(bridge)
        bridge.add_topic("world/poses", kind="latest")
        club = Club(bridge, world)
        club.reset(starting=True)
        assert club.model.nu == 5
        assert bridge.kept["world/poses"]["objects"] == []
        for invalid in (None, {}, "cup", [None] * 13):
            with pytest.raises(ValueError, match="physics.json"):
                Club(bridge, dict(world, loose=invalid))
