//! The lamp's own small services the kit's programs read, beside a `--kit` lamp as the container's entrypoint starts them
//! (`tools/virtual-lamp/entrypoint.sh`): pai-schedule (timers and reminders), pai-expression (`expression/state`) and
//! pai-controls (`controls/state`). Each is the product's binary with the product unit's switches, if it is beside
//! pai-sim; what this computer cannot give is left out, in `LEFT_OUT`. None of them ends the lamp by ending.
use std::{
    io,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
};

/// pai-schedule.service's switches.
const SCHEDULE: &[(&str, &str)] = &[];
/// pai-expression.service's switches, less `LEFT_OUT`.
#[cfg(test)]
const EXPRESSION: &[(&str, &str)] = &[];
/// pai-actions.service's switches for timers, reminders and short answers, given to the pai-actions beside the kit.
const ACTIONS_SCHEDULE: &[(&str, &str)] = &[("PAI_SCHEDULE_TOOLS", "on")];
/// The units' switches a desktop lamp does not set, as the container does not: unplugging is set on four parts
/// together.
#[cfg(test)]
const LEFT_OUT: &[&str] = &["PAI_UNPLUG"];

/// pai-body takes pai-expression's moves only with this (pai-body.service).
pub const BODY: (&str, &str) = ("PAI_EXPRESSION_BODY", "on");
pub const EXPRESSION_PROGRAM: &str = "pai-expression";
const SCHEDULE_PROGRAM: &str = "pai-schedule";

/// pai-memory's switches, as its product unit sets them and the container's entrypoint runs it.
const MEMORY: &[(&str, &str)] = &[("PAI_MEMORY_TIERS", "shadow")];

/// Whether `--full` was given: memory runs beside the lamp (native-sim.sh fetches it).
pub fn full(args: &[String]) -> bool {
    args.iter().any(|arg| arg == "--full")
}

/// With `--full` and pai-memory beside pai-sim: its socket and its records' folder, in the lamp's `dir` (the voice is told both).
pub fn memory_of(bin: &Path, dir: &Path, args: &[String]) -> Option<(PathBuf, PathBuf)> {
    (full(args) && bin.join("pai-memory").is_file())
        .then(|| (dir.join(crate::MEMORY_SOCKET), dir.join("memory")))
}

/// `--full`'s parts, as the container's entrypoint starts them: pai-memory. The choice, `pai-choice`, isn't one of them: every
/// virtual lamp starts it (`choice`, #11992), and `pai-policy`, the old decision model, is gone (#11999).
pub fn full_parts(bin: &Path, bus_root: &Path, dir: &Path) -> io::Result<(Vec<Part>, Vec<String>)> {
    let name = "pai-memory";
    let program = bin.join(name);
    if !program.is_file() {
        return Ok((
            Vec::new(),
            vec![format!("no {name} beside pai-sim: memory is off")],
        ));
    }
    private(&dir.join("memory"))?;
    let at = |name: &str| dir.join(name).display().to_string();
    let args = words(&[
        "--dir",
        &at("memory"),
        "--socket",
        &at(crate::MEMORY_SOCKET),
        "--keep-days",
        "30",
        "--zone",
        "system",
        "--memory-days",
        "--bus-root",
        &bus_root.display().to_string(),
    ]);
    Ok((
        vec![Part {
            name,
            program,
            args,
            env: MEMORY,
        }],
        Vec::new(),
    ))
}

/// The real pai-world's program name: the world view every lamp runs (`docs/world.md`).
pub const WORLD_VIEW_PROGRAM: &str = "pai-world";

/// The real pai-world on the lamp's bus, as the product unit starts it (`--zone system --bus-root`), when its binary is in
/// `bin`; otherwise the line that says the lamp runs without it. Brain v3's test rig reads its `world/state` (#11791,
/// `docs/brain-v3.md` "The test rig"). It takes no private service and names no caller, so it needs no row in the parts'
/// table (#11782).
pub fn world_view(bin: &Path, bus_root: &Path) -> Result<Part, String> {
    let program = bin.join(WORLD_VIEW_PROGRAM);
    if !program.is_file() {
        return Err(format!(
            "no {WORLD_VIEW_PROGRAM} beside pai-sim: no world/state, the lamp goes on without its world view"
        ));
    }
    Ok(Part {
        name: WORLD_VIEW_PROGRAM,
        program,
        args: words(&[
            "--zone",
            "system",
            "--bus-root",
            &bus_root.display().to_string(),
        ]),
        env: &[],
    })
}

/// The real pai-posture's program name: where the lamp's own body is (`docs/brain-v3.md`).
pub const POSTURE_PROGRAM: &str = "pai-posture";

/// The real pai-posture on the lamp's bus, as the product unit starts it (`--bus-root`), when its binary is in `bin`;
/// otherwise the line that says the lamp runs without it. It reads the real pai-body's `body/joint_states` and
/// `body/limits` and says `body/posture` for the world view. Like the world view it takes no private service and names
/// no caller, so it needs no row in the parts' table.
pub fn posture(bin: &Path, bus_root: &Path) -> Result<Part, String> {
    let program = bin.join(POSTURE_PROGRAM);
    if !program.is_file() {
        return Err(format!(
            "no {POSTURE_PROGRAM} beside pai-sim: no body/posture, the lamp goes on without it"
        ));
    }
    Ok(Part {
        name: POSTURE_PROGRAM,
        program,
        args: words(&["--bus-root", &bus_root.display().to_string()]),
        env: &[],
    })
}

/// The real pai-gate's program name: the hard stops (`docs/brain-v3.md`).
pub const GATE_PROGRAM: &str = "pai-gate";

/// The real pai-gate on the lamp's bus, as the product unit starts it (`--bus-root`, and `--state-dir`: `state`, the
/// lamp's own folder for a person's mute, as `/var/lib/pai-gate` is on a lamp), when its binary is in `bin`;
/// otherwise the line that says the lamp runs without it. It reads `controls/state` and `mood/state` and says
/// `gate/senses` and `gate/hold`. Like the posture it takes no private service and names no caller. A real voice takes
/// `gate/senses` only from it, by the parts' table's row pai-sim writes as it starts it (`units.rs`).
pub fn gate(bin: &Path, bus_root: &Path, state: &Path) -> Result<Part, String> {
    let program = bin.join(GATE_PROGRAM);
    if !program.is_file() {
        return Err(format!(
            "no {GATE_PROGRAM} beside pai-sim: no gate/senses or gate/hold, the lamp goes on without them"
        ));
    }
    Ok(Part {
        name: GATE_PROGRAM,
        program,
        args: words(&[
            "--bus-root",
            &bus_root.display().to_string(),
            "--state-dir",
            &state.display().to_string(),
        ]),
        env: &[],
    })
}

/// The real pai-light's program name: which light the ring shows (`docs/light.md`).
pub const LIGHT_PROGRAM: &str = "pai-light";

/// The real pai-light on the lamp's bus, as the product unit starts it (`--bus-root`), when its binary is in `bin`;
/// otherwise the line that says the lamp runs without it. It reads `light/command` and `light/request` and says
/// `light/show`, which the stand-in ring draws (`ring.rs`). In a scene only its `robot/outcome` is on the scene's clock:
/// every claim on a light is on the host's. It takes no private service and names no caller, so it needs no row in the parts' table.
pub fn light(bin: &Path, bus_root: &Path) -> Result<Part, String> {
    let program = bin.join(LIGHT_PROGRAM);
    if !program.is_file() {
        return Err(format!(
            "no {LIGHT_PROGRAM} beside pai-sim: no light/show, the ring settles its own light"
        ));
    }
    Ok(Part {
        name: LIGHT_PROGRAM,
        program,
        args: words(&["--bus-root", &bus_root.display().to_string()]),
        env: &[],
    })
}

/// A real voice opens its microphones only on the real pai-gate's open (`gate/senses`, pai-voice's `gate_senses`):
/// without the gate beside it the voice would never hear, so `--real-voice` is refused in these words, as a missing
/// pai-controls is.
pub fn gate_for_real_voice(bin: &Path) -> Result<(), String> {
    if bin.join(GATE_PROGRAM).is_file() {
        Ok(())
    } else {
        Err(format!(
            "--real-voice needs {GATE_PROGRAM} in {}: the real voice opens its microphones only on its gate/senses (build it: cargo build --release -p pai-gate)",
            bin.display()
        ))
    }
}

/// The real pai-attention's program name: who the lamp attends to (`docs/attention-focus.md`).
pub const ATTENTION_PROGRAM: &str = "pai-attention";

/// The real pai-attention on the lamp's bus, as the product unit starts it (`--bus-root`), when its binary is in `bin`;
/// otherwise the line that says the lamp runs without it. It reads the eyes' faces, the name heard and the world view, and
/// says `attention/focus` for the world view. It takes no private service and names no caller, so it needs no row in the
/// parts' table.
pub fn attention(bin: &Path, bus_root: &Path) -> Result<Part, String> {
    let program = bin.join(ATTENTION_PROGRAM);
    if !program.is_file() {
        return Err(format!(
            "no {ATTENTION_PROGRAM} beside pai-sim: no attention/focus, the lamp goes on without it"
        ));
    }
    Ok(Part {
        name: ATTENTION_PROGRAM,
        program,
        args: words(&["--bus-root", &bus_root.display().to_string()]),
        env: &[],
    })
}

/// The real pai-choice's program name: which impulse goes, when and by which way (`docs/policy.md`).
pub const CHOICE_PROGRAM: &str = "pai-choice";

/// The real pai-choice on the lamp's bus, as the product unit starts it (`--zone system --bus-root`), when its binary is in
/// `bin`; otherwise the line that says the lamp runs without it. It reads the impulses the skills and the mood raise and the
/// world view, says `policy/decisions`, and asks pai-mind or pai-skills for what it lets through. With no impulse raised it
/// only listens, so it runs on every virtual lamp, as on every lamp.
pub fn choice(bin: &Path, bus_root: &Path) -> Result<Part, String> {
    let program = bin.join(CHOICE_PROGRAM);
    if !program.is_file() {
        return Err(format!(
            "no {CHOICE_PROGRAM} beside pai-sim: no impulse is let through, so the lamp starts nothing by itself"
        ));
    }
    Ok(Part {
        name: CHOICE_PROGRAM,
        program,
        args: words(&[
            "--zone",
            "system",
            "--bus-root",
            &bus_root.display().to_string(),
        ]),
        env: &[],
    })
}

/// The real pai-learn's program name: what happened next (`docs/learn.md`).
pub const LEARN_PROGRAM: &str = "pai-learn";

/// The real pai-learn on the lamp's bus, as the product unit starts it (`--bus-root`), when its binary is in `bin`;
/// otherwise the line that says the lamp runs without it. It reads `robot/outcome`, `hearing/line` and `world/events`
/// and says `learn/notes`. Like the gate it takes no private service and names no caller, so it needs no row in the
/// parts' table.
pub fn learn(bin: &Path, bus_root: &Path) -> Result<Part, String> {
    let program = bin.join(LEARN_PROGRAM);
    if !program.is_file() {
        return Err(format!(
            "no {LEARN_PROGRAM} beside pai-sim: no learn/notes, the lamp goes on without them"
        ));
    }
    Ok(Part {
        name: LEARN_PROGRAM,
        program,
        args: words(&["--bus-root", &bus_root.display().to_string()]),
        env: &[],
    })
}

/// The real pai-act's program name: the shared action layer (`docs/act.md`).
pub const ACT_PROGRAM: &str = "pai-act";

/// The real pai-act on the lamp's bus, as the product unit starts it (`--bus-root`), when its binary is in `bin`;
/// otherwise the line that says the lamp runs without it. It reads `act/request` from the lamp's minds and writes what
/// they ask of the parts (`body/move`, `light/request`, the talker's `mind/moment`, `skills/run`), a turn at a time by
/// rank. The parts take its asks by its unit's name, so its unit has a row in the parts' table (`units.rs`).
pub fn act(bin: &Path, bus_root: &Path) -> Result<Part, String> {
    let program = bin.join(ACT_PROGRAM);
    if !program.is_file() {
        return Err(format!(
            "no {ACT_PROGRAM} beside pai-sim: the minds' act/request reaches no part"
        ));
    }
    Ok(Part {
        name: ACT_PROGRAM,
        program,
        args: words(&["--bus-root", &bus_root.display().to_string()]),
        env: &[],
    })
}

/// One program to start: what it is called, its arguments and its switches.
#[derive(Debug)]
pub struct Part {
    pub name: &'static str,
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: &'static [(&'static str, &'static str)],
}

fn private(folder: &Path) -> io::Result<()> {
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)
}

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|word| (*word).to_owned()).collect()
}

/// The parts whose binaries are in `bin`, their folders made in the lamp's `dir`, and a line for each one that is not.
/// `controls` is false when pai-sim already runs one (`--controls`, a real voice).
pub fn parts(
    bin: &Path,
    bus_root: &Path,
    dir: &Path,
    boot_id: &str,
    controls: bool,
) -> io::Result<(Vec<Part>, Vec<String>)> {
    let bus = bus_root.display().to_string();
    let at = |name: &str| dir.join(name).display().to_string();
    let (mut parts, mut missing) = (Vec::new(), Vec::new());
    let mut add = |name: &'static str,
                   without: &str,
                   args: Vec<String>,
                   env: &'static [(&'static str, &'static str)]| {
        let program = bin.join(name);
        if program.is_file() {
            parts.push(Part {
                name,
                program,
                args,
                env,
            });
        } else {
            missing.push(format!("no {name} beside pai-sim: {without} off"));
        }
    };

    private(&dir.join("schedule/store"))?;
    let mut schedule = words(&[
        "serve",
        "--enable",
        "--dir",
        &at("schedule/store"),
        "--socket",
        &at(crate::SCHEDULE_SOCKET),
        "--zone",
        "system",
        "--bus-root",
        &bus,
        "--kernel-clock",
        "--boot-id",
        boot_id,
    ]);
    // Only Linux's kernel says whether the clock is set (`pai_ipc::clock_synced`); elsewhere the developer's clock is taken.
    if !cfg!(target_os = "linux") {
        schedule.push("--trust-clock".to_owned());
    }
    // On a scene's clock its topics follow the scene, as pai-skills' do, by the same pair (`--clock-file`,
    // `--clock-boot-id`): every reader of `schedule/due` runs on that clock and passes over a value stamped on
    // another boot, so a due reminder raised nothing. Its store, due times and `schedule/call` stay on the host's.
    crate::brain::skills_on_scene_clock(&mut schedule, crate::brain::scene_clock(dir).as_deref());
    add(
        SCHEDULE_PROGRAM,
        "timers and reminders are",
        schedule,
        SCHEDULE,
    );

    // pai-expression is started by pai-sim itself (`kit::expression`): the pai-sim that runs the kit, not these parts.

    if controls {
        match crate::controls::launch(bin, bus_root, boot_id) {
            Ok(launch) => parts.push(Part {
                name: crate::controls::PROGRAM,
                program: launch.program,
                args: launch.args,
                env: &[crate::controls::ROUTE],
            }),
            Err(_) => missing.push(format!(
                "no {} beside pai-sim: controls/state is off",
                crate::controls::PROGRAM
            )),
        }
    }
    Ok((parts, missing))
}

/// What pai-actions beside the kit is also given when pai-schedule runs there: the unit's switches and the socket.
pub fn actions_environment(bin: &Path, dir: &Path) -> Vec<(String, String)> {
    if !bin.join(SCHEDULE_PROGRAM).is_file() {
        return Vec::new();
    }
    let mut env: Vec<(String, String)> = ACTIONS_SCHEDULE
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect();
    env.push((
        "PAI_SCHEDULE_SOCKET".to_owned(),
        dir.join(crate::SCHEDULE_SOCKET).display().to_string(),
    ));
    env
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = crate::test_root().join(format!("lsm-parts-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// The `Environment=NAME=value` lines of a unit.
    fn switches(unit: &str) -> Vec<(&str, &str)> {
        unit.lines()
            .filter_map(|line| line.strip_prefix("Environment=")?.split_once('='))
            .collect()
    }

    #[test]
    fn each_part_has_its_units_switches_and_the_rest_are_named_as_left_out() {
        for (unit, given) in [
            (
                include_str!("../../../deploy/product/pai-schedule.service"),
                SCHEDULE,
            ),
            (
                include_str!("../../../deploy/product/pai-expression.service"),
                EXPRESSION,
            ),
        ] {
            let unit = switches(unit);
            for switch in given {
                assert!(unit.contains(switch), "{switch:?} differs from the unit");
            }
            for (name, _) in unit {
                assert!(
                    given.iter().any(|(given, _)| *given == name) || LEFT_OUT.contains(&name),
                    "{name} is a new switch of a unit: give it to the part or name it in LEFT_OUT"
                );
            }
        }
        let actions = switches(include_str!("../../../deploy/product/pai-actions.service"));
        for switch in ACTIONS_SCHEDULE {
            assert!(actions.contains(switch), "{switch:?} differs from the unit");
        }
        let body = switches(include_str!("../../../deploy/product/pai-body.service"));
        assert!(body.contains(&BODY));
    }

    #[test]
    fn only_the_parts_beside_lamp_sim_start_and_the_others_are_said() {
        let dir = folder("few");
        let (none, missing) = parts(&dir, &dir.join("bus"), &dir, "boot", true).unwrap();
        assert!(none.is_empty());
        assert_eq!(missing.len(), 2, "{missing:?}");
        assert!(actions_environment(&dir, &dir).is_empty());

        for name in ["pai-schedule", "pai-controls"] {
            std::fs::write(dir.join(name), "#!/bin/sh\n").unwrap();
        }
        let (all, missing) = parts(&dir, &dir.join("bus"), &dir, "boot", true).unwrap();
        assert_eq!(
            all.iter().map(|part| part.name).collect::<Vec<_>>(),
            ["pai-schedule", "pai-controls"]
        );
        assert!(missing.is_empty());
        assert!(dir.join("schedule/store").is_dir());
        assert!(
            actions_environment(&dir, &dir)
                .iter()
                .any(|(name, value)| name == "PAI_SCHEDULE_SOCKET" && value.ends_with("call.sock"))
        );
        // `--controls` or a real voice already runs one.
        let (without, _) = parts(&dir, &dir.join("bus"), &dir, "boot", false).unwrap();
        assert_eq!(without.len(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// On a scene's clock the schedule's topics follow it (`schedule/due`, for the owed reminder), by the pair pai-skills
    /// takes; on real time it is given none.
    #[test]
    fn the_schedule_s_topics_follow_a_scene_s_clock_when_the_lamp_has_one() {
        let dir = folder("schedule-clock");
        std::fs::write(dir.join("pai-schedule"), "#!/bin/sh\n").unwrap();
        let schedule = |dir: &Path| {
            let (all, _) = parts(dir, &dir.join("bus"), dir, "boot", false).unwrap();
            all.into_iter()
                .find(|part| part.name == "pai-schedule")
                .unwrap()
                .args
        };
        assert!(!schedule(&dir).iter().any(|arg| arg == "--clock-file"));
        let clock = crate::scene::clock_path(&dir);
        std::fs::write(&clock, "5000000 1797966000000\n").unwrap();
        let args = schedule(&dir);
        let at = args.iter().position(|arg| arg == "--clock-file").unwrap();
        assert_eq!(args[at + 1], clock.display().to_string());
        assert_eq!(args[at + 2], "--clock-boot-id");
        assert_eq!(args[at + 3], crate::scene::BOOT_ID);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The world view starts as its product unit starts it, on the lamp's bus, and only when its binary is there. A switch
    /// the unit gains has to be given to the part here too.
    #[test]
    fn the_world_view_starts_as_its_unit_does_when_its_binary_is_there() {
        let dir = folder("world");
        let missing = world_view(&dir, &dir.join("bus")).unwrap_err();
        assert!(missing.contains("no pai-world beside pai-sim"), "{missing}");
        std::fs::write(dir.join(WORLD_VIEW_PROGRAM), "#!/bin/sh\n").unwrap();
        let part = world_view(&dir, &dir.join("bus")).unwrap();
        assert_eq!(part.program, dir.join("pai-world"));
        let bus = dir.join("bus").display().to_string();
        assert_eq!(part.args, ["--zone", "system", "--bus-root", bus.as_str()]);
        assert!(part.env.is_empty());
        let unit = include_str!("../../../deploy/product/pai-world.service");
        let start = unit
            .lines()
            .find_map(|line| line.strip_prefix("ExecStart="))
            .unwrap();
        assert!(
            start.ends_with("pai-world --zone system --bus-root /run/pai-bus"),
            "the unit starts pai-world otherwise now: {start}"
        );
        assert!(
            switches(unit).is_empty(),
            "pai-world's unit has a switch now: give it to the part"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The attention starts as its product unit starts it, on the lamp's bus, and only when its binary is there.
    #[test]
    fn the_attention_starts_as_its_unit_does_when_its_binary_is_there() {
        let dir = folder("attention");
        let missing = attention(&dir, &dir.join("bus")).unwrap_err();
        assert!(
            missing.contains("no pai-attention beside pai-sim"),
            "{missing}"
        );
        std::fs::write(dir.join(ATTENTION_PROGRAM), "#!/bin/sh\n").unwrap();
        let part = attention(&dir, &dir.join("bus")).unwrap();
        assert_eq!(part.program, dir.join("pai-attention"));
        let bus = dir.join("bus").display().to_string();
        assert_eq!(part.args, ["--bus-root", bus.as_str()]);
        assert!(part.env.is_empty());
        let unit = include_str!("../../../deploy/product/pai-attention.service");
        let start = unit
            .lines()
            .find_map(|line| line.strip_prefix("ExecStart="))
            .unwrap();
        assert!(
            start.ends_with("pai-attention --bus-root /run/pai-bus"),
            "the unit starts pai-attention otherwise now: {start}"
        );
        assert!(
            switches(unit).is_empty(),
            "pai-attention's unit has a switch now: give it to the part"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The posture starts as its product unit starts it, on the lamp's bus, and only when its binary is there.
    #[test]
    fn the_posture_starts_as_its_unit_does_when_its_binary_is_there() {
        let dir = folder("posture");
        let missing = posture(&dir, &dir.join("bus")).unwrap_err();
        assert!(
            missing.contains("no pai-posture beside pai-sim"),
            "{missing}"
        );
        std::fs::write(dir.join(POSTURE_PROGRAM), "#!/bin/sh\n").unwrap();
        let part = posture(&dir, &dir.join("bus")).unwrap();
        assert_eq!(part.program, dir.join("pai-posture"));
        let bus = dir.join("bus").display().to_string();
        assert_eq!(part.args, ["--bus-root", bus.as_str()]);
        assert!(part.env.is_empty());
        let unit = include_str!("../../../deploy/product/pai-posture.service");
        let start = unit
            .lines()
            .find_map(|line| line.strip_prefix("ExecStart="))
            .unwrap();
        assert!(
            start.ends_with("pai-posture --bus-root /run/pai-bus"),
            "the unit starts pai-posture otherwise now: {start}"
        );
        assert!(
            switches(unit).is_empty(),
            "pai-posture's unit has a switch now: give it to the part"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The light starts as its product unit starts it, on the lamp's bus, and only when its binary is there.
    #[test]
    fn the_light_starts_as_its_unit_does_when_its_binary_is_there() {
        let dir = folder("light");
        let missing = light(&dir, &dir.join("bus")).unwrap_err();
        assert!(missing.contains("no pai-light beside pai-sim"), "{missing}");
        std::fs::write(dir.join(LIGHT_PROGRAM), "#!/bin/sh\n").unwrap();
        let part = light(&dir, &dir.join("bus")).unwrap();
        assert_eq!(part.program, dir.join("pai-light"));
        let bus = dir.join("bus").display().to_string();
        assert_eq!(part.args, ["--bus-root", bus.as_str()]);
        let unit = include_str!("../../../deploy/product/pai-light.service");
        let start = unit
            .lines()
            .find_map(|line| line.strip_prefix("ExecStart="))
            .unwrap();
        assert!(
            start.ends_with("pai-light --bus-root /run/pai-bus"),
            "the unit starts pai-light otherwise now: {start}"
        );
        assert!(
            switches(unit).is_empty(),
            "pai-light's unit has a switch now: give it to the part"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A real voice is refused without the gate beside it, in words that say how to build it.
    #[test]
    fn a_real_voice_needs_the_gate() {
        let dir = folder("gate-voice");
        let refused = gate_for_real_voice(&dir).unwrap_err();
        assert!(refused.contains("--real-voice needs pai-gate"), "{refused}");
        assert!(
            refused.contains("cargo build --release -p pai-gate"),
            "{refused}"
        );
        std::fs::write(dir.join("pai-gate"), "").unwrap();
        assert!(gate_for_real_voice(&dir).is_ok());
    }

    /// The gate starts as its product unit starts it, on the lamp's bus, and only when its binary is there.
    #[test]
    fn the_gate_starts_as_its_unit_does_when_its_binary_is_there() {
        let dir = folder("gate");
        let state = dir.join("gate");
        let missing = gate(&dir, &dir.join("bus"), &state).unwrap_err();
        assert!(missing.contains("no pai-gate beside pai-sim"), "{missing}");
        std::fs::write(dir.join(GATE_PROGRAM), "#!/bin/sh\n").unwrap();
        let part = gate(&dir, &dir.join("bus"), &state).unwrap();
        assert_eq!(part.program, dir.join("pai-gate"));
        let bus = dir.join("bus").display().to_string();
        let state = state.display().to_string();
        assert_eq!(
            part.args,
            ["--bus-root", bus.as_str(), "--state-dir", state.as_str()]
        );
        assert!(part.env.is_empty());
        let unit = include_str!("../../../deploy/product/pai-gate.service");
        let start = unit
            .lines()
            .find_map(|line| line.strip_prefix("ExecStart="))
            .unwrap();
        assert!(
            start.ends_with("pai-gate --bus-root /run/pai-bus --state-dir /var/lib/pai-gate"),
            "the unit starts pai-gate otherwise now: {start}"
        );
        assert!(
            switches(unit).is_empty(),
            "pai-gate's unit has a switch now: give it to the part"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The choice starts as its product unit starts it, on the lamp's bus, and only when its binary is there.
    #[test]
    fn the_choice_starts_as_its_unit_does_when_its_binary_is_there() {
        let dir = folder("choice");
        let missing = choice(&dir, &dir.join("bus")).unwrap_err();
        assert!(
            missing.contains("no pai-choice beside pai-sim"),
            "{missing}"
        );
        std::fs::write(dir.join(CHOICE_PROGRAM), "#!/bin/sh\n").unwrap();
        let part = choice(&dir, &dir.join("bus")).unwrap();
        assert_eq!(part.program, dir.join("pai-choice"));
        let bus = dir.join("bus").display().to_string();
        assert_eq!(part.args, ["--zone", "system", "--bus-root", bus.as_str()]);
        assert!(part.env.is_empty());
        let unit = include_str!("../../../deploy/product/pai-choice.service");
        let start = unit
            .lines()
            .find_map(|line| line.strip_prefix("ExecStart="))
            .unwrap();
        assert!(
            start.ends_with("pai-choice --zone system --bus-root /run/pai-bus"),
            "the unit starts pai-choice otherwise now: {start}"
        );
        assert!(
            switches(unit).is_empty(),
            "pai-choice's unit has a switch now: give it to the part"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The learning starts as its product unit starts it, on the lamp's bus, and only when its binary is there.
    #[test]
    fn the_learning_starts_as_its_unit_does_when_its_binary_is_there() {
        let dir = folder("learn");
        let missing = learn(&dir, &dir.join("bus")).unwrap_err();
        assert!(missing.contains("no pai-learn beside pai-sim"), "{missing}");
        std::fs::write(dir.join(LEARN_PROGRAM), "#!/bin/sh\n").unwrap();
        let part = learn(&dir, &dir.join("bus")).unwrap();
        assert_eq!(part.program, dir.join("pai-learn"));
        let bus = dir.join("bus").display().to_string();
        assert_eq!(part.args, ["--bus-root", bus.as_str()]);
        assert!(part.env.is_empty());
        let unit = include_str!("../../../deploy/product/pai-learn.service");
        let start = unit
            .lines()
            .find_map(|line| line.strip_prefix("ExecStart="))
            .unwrap();
        assert!(
            start.ends_with("pai-learn --bus-root /run/pai-bus"),
            "the unit starts pai-learn otherwise now: {start}"
        );
        assert!(
            switches(unit).is_empty(),
            "pai-learn's unit has a switch now: give it to the part"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The action layer starts as its product unit starts it, on the lamp's bus, and only when its binary is there.
    #[test]
    fn the_action_layer_starts_as_its_unit_does_when_its_binary_is_there() {
        let dir = folder("act");
        let missing = act(&dir, &dir.join("bus")).unwrap_err();
        assert!(missing.contains("no pai-act beside pai-sim"), "{missing}");
        std::fs::write(dir.join(ACT_PROGRAM), "#!/bin/sh\n").unwrap();
        let part = act(&dir, &dir.join("bus")).unwrap();
        assert_eq!(part.program, dir.join("pai-act"));
        let bus = dir.join("bus").display().to_string();
        assert_eq!(part.args, ["--bus-root", bus.as_str()]);
        assert!(part.env.is_empty());
        let unit = include_str!("../../../deploy/product/pai-act.service");
        let start = unit
            .lines()
            .find_map(|line| line.strip_prefix("ExecStart="))
            .unwrap();
        assert!(
            start.ends_with("pai-act --bus-root /run/pai-bus"),
            "the unit starts pai-act otherwise now: {start}"
        );
        assert!(
            switches(unit).is_empty(),
            "pai-act's unit has a switch now: give it to the part"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
