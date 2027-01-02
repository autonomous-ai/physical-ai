//! Stable 21233 (0fc31b4f00). Compare output, including comments, before a
//! source rename can turn a known installed file into an apparent local edit.
//! The fixture provenance and deliberate exceptions are in docs/updates.md.

use std::{collections::BTreeMap, fs, path::Path, process::Command, sync::OnceLock};

use pai_update::{
    agent_ns::{self, wrapper},
    harness_install, hermes_gateway,
    hermes_install::{self, Shown},
    install, openclaw_install, sdk_tree, tap_install, writer_unit,
};

// Use the installers' final output, including edits applied to the templates.
fn generated(mut check: impl FnMut(&str, &[u8])) {
    for (name, text) in install::PRODUCT {
        check(&format!("product/{name}"), text.as_bytes());
    }
    check("install-harness.sh", harness_install::product::INSTALLER);
    check("install-hermes.sh", hermes_install::INSTALLER);
    for (name, text) in [
        ("exit-note.conf", install::EXIT_NOTE),
        (
            install::TMPFILES_PATH
                .strip_prefix("/etc/tmpfiles.d/")
                .unwrap(),
            install::TMPFILES,
        ),
        (writer_unit::UNIT, writer_unit::TEXT),
        (harness_install::UNIT, harness_install::TEXT),
        (tap_install::START_UNIT, tap_install::START_UNIT_TEXT),
        ("sysstat.conf", install::SYSSTAT_DROPIN),
        ("timesyncd.conf", install::TIMESYNCD),
        ("fast-time.conf", install::FAST_TIME),
        ("dhcpcd.exit-hook", install::LEASE_HOOK),
        ("harness-hook", agent_ns::HOOK_SHIM_TEXT),
        ("hermes-run-env.sh", hermes_install::RUN_ENV_TEXT),
    ] {
        check(name, text.as_bytes());
    }
    for engine in tap_install::ENGINES {
        check(engine.name, engine.wrapper_text.as_bytes());
    }
    for skills in [false, true] {
        for (tasks, one_path) in [(false, false), (true, false), (true, true)] {
            let shown = Shown {
                skills,
                tasks,
                one_path,
            };
            let variant = format!("skills-{skills}-tasks-{tasks}-one-path-{one_path}");
            let mut script = |name: &str, text: String| {
                check(&format!("{variant}/{name}"), text.as_bytes());
            };
            script("hermes", hermes_install::wrapper_for(shown));
            let (path, namespace) = hermes_install::ns_for(shown);
            if one_path {
                assert_eq!(path, wrapper::NS);
                assert_eq!(namespace, wrapper::ns_text(shown));
            } else {
                assert_eq!(path, hermes_install::NS);
                script("hermes-ns", namespace);
            }
            script("hermes-gateway-ns", hermes_gateway::ns_text(shown));
            script(hermes_gateway::UNIT, hermes_gateway::unit_text(shown));
            script("openclaw", openclaw_install::wrapper_text_for(shown));
            script("openclaw-ns", openclaw_install::ns_text(shown));
            script(
                openclaw_install::UNIT,
                openclaw_install::unit_text_for(shown),
            );
            script("agent-ns", wrapper::ns_text(shown));
            script(
                "example-agent",
                wrapper::text_for("example", shown).unwrap(),
            );
            for engine in tap_install::ENGINES {
                script(
                    &format!("{}-ns", engine.name),
                    tap_install::ns_text(engine, shown),
                );
            }
        }
    }
}

const STABLE: &str = "tests/fixtures/21233";

/// Deliberate, reviewed edits to installed units since 21233 (docs/updates.md):
/// the fixture, the exact 21233 text after the installed-name replay, and what
/// replaces it, applied in order after the compatibility edits below.
/// Each 21233 text must be there once, so the rest of the file is held to its
/// shipped bytes.
const CHANGED: &[(&str, &str, &str)] = &[
    // #13050: exit-note also takes the unit's own stop note, of which it
    // reads only the kind and file:line.
    (
        "exit-note.conf",
        "# sandbox, so it can write /run/pai-exits; it reads only systemd's $SERVICE_RESULT, $EXIT_CODE\n\
         # and $EXIT_STATUS and `systemctl show`'s restarts and times, never a journal. A success writes\n\
         # nothing, and the note never fails a stop.\n",
        "# sandbox, so it can write /run/pai-exits; it reads only systemd's $SERVICE_RESULT, $EXIT_CODE\n\
         # and $EXIT_STATUS, `systemctl show`'s restarts and times, and of the unit's own stop note only its\n\
         # kind and file:line, never a message or the journal. A success writes nothing, and the note never\n\
         # fails a stop.\n",
    ),
    // #10152: pai-eyes asks its camera helper on the bus's private call
    // camera/reauthorize, so it names no helper socket; the helper is
    // pai-eyes-camera-helper.service (pinned below, `added_digest`).
    (
        "product/pai-eyes.service",
        "# A camera that stops opening (#2892, lamp-52e6 after a voice restart) is re-authorized by\n\
         # pai-eyes-camera.socket's root helper, asked after three failed opens, at most once a minute.\n",
        "# A camera that stops opening (#2892, lamp-52e6 after a voice restart) is re-authorized by\n\
         # pai-eyes-camera-helper.service's root helper, asked after three failed opens, at most once a minute,\n\
         # on the bus's private call camera/reauthorize (#10152; its socket is gone).\n",
    ),
    // Contract 0.324: the eyes say whom they see, and pai-world adds who was heard.
    (
        "product/pai-eyes.service",
        "# Whether anyone is at the lamp, on room/presence (presence.md): a face seen, or a voice said to the\n\
         # lamp (addressed, so chatter at the next desk never counts), within 20 s. Read by skills made on the\n\
         # lamp (\"when I come back to my desk\"); Light out stays off until its own check (the first builder, 2 Nov).\n\
         Environment=PAI_PRESENCE=on\n\
         Environment=PAI_PRESENCE_VOICE=addressed\n",
        "# Whether anyone is at the lamp, on room/presence (presence.md): a face seen within 20 s. pai-world adds\n\
         # who said something to the lamp from out of its sight. Read by skills made on the lamp (\"when I come\n\
         # back to my desk\"); Light out stays off until its own check (the first builder, 2 Nov).\n\
         Environment=PAI_PRESENCE=on\n",
    ),
    (
        "product/pai-eyes.service",
        " --camera-helper /run/pai-eyes-camera/camera.sock ",
        " --camera-helper on ",
    ),
    // #13050: the eyes' folder is emptied after a stop but for the run's
    // stop note, which exit-note (run after the unit's own ExecStopPost=)
    // takes into the crash report; the next start empties it with the rest.
    (
        "product/pai-eyes.service",
        "# outlives the run that wrote it. As lampos, its owner.\n\
         ExecStartPre=-/usr/bin/find /run/pai-eyes -mindepth 1 -delete\n\
         ExecStopPost=-/usr/bin/find /run/pai-eyes -mindepth 1 -delete\n",
        "# outlives the run that wrote it. As lampos, its owner. After a stop the run's stop note (stop-note.json, cloud.md,\n\
         # \"Health and crash reports\") is left for exit-note, which runs after this line; the next start empties it with the rest.\n\
         ExecStartPre=-/usr/bin/find /run/pai-eyes -mindepth 1 -delete\n\
         ExecStopPost=-/usr/bin/find /run/pai-eyes -mindepth 1 ! -name stop-note.json -delete\n",
    ),
    // #10152: pai-control asks `pose` and `status` on the bus's npu/app, so
    // pai-npu takes no --socket and serves no npu.sock.
    (
        "product/pai-npu.service",
        "ExecStart=/opt/pai/npu/current/pai-npu serve --socket /run/pai-npu/npu.sock --state",
        "# pai-control asks `pose` and `status` on the bus's private call npu/app, an app's JPEG attached (#10152,\n\
         # docs/npu.md): no socket of its own.\n\
         ExecStart=/opt/pai/npu/current/pai-npu serve --state",
    ),
    (
        "product/pai-control.service",
        "# `pose` (#7415, docs/npu.md): forwarded to pai-npu's /run/pai-npu/npu.sock (lampos's, 0700).\n\
         # Connecting needs no\n\
         # ReadWritePaths= (as the body's and the voice's sockets).\n",
        "# `pose` (#7415, docs/npu.md): asked of pai-npu on the bus's private call npu/app (#10152), the app's JPEG\n\
         # attached as a sealed memory file; the bus root is already writable here (--bus-root).\n",
    ),
    (
        "product/pai-control.service",
        "--bus-root /run/pai-bus\n",
        "--bus-root /run/pai-bus\n\
         # The app's Connect SDK switch: the owner's setting is read again, and the network's door shut or opened, with no other\n\
         # socket touched and no restart, so the robot's own agent keeps its body (docs/control.md, \"The owner's developer\n\
         # setting\"). It ends well only once the door is as the setting says.\n\
         ExecReload=/opt/pai/control/current/pai-control reread --admin-socket /run/pai-control/admin.sock\n",
    ),
    // The sign-in said aloud is the talk's (contract 0.235): the voice has no switch for it.
    (
        "product/pai-cloud.service",
        "# never on the broker. The same switch as pai-voice.service's, with PAI_TASKS_SIGN_IN there.\n",
        "# never on the broker.\n",
    ),
    (
        "product/pai-tasks.service",
        "by voice (PAI_TASKS_SIGN_IN in\n\
         # pai-voice.service, #1676) or from the owner's app through --app-socket (PAI_TASKS_SIGN_IN_APP in both,\n",
        "by voice (contract\n\
         # 0.235, #1676) or from the owner's app through --app-socket (PAI_TASKS_SIGN_IN_APP in pai-cloud.service,\n",
    ),
    // #11536 (#10751): with no setup account (a robot set up on the network it
    // is already on), pai-cloud runs the agents' forwarder alone with the
    // voice's key: no account condition, an empty account credential, and
    // os-server stopped only when setup's account is there.
    (
        "product/pai-cloud.service",
        "# Not before setup has finished (#806), and only with setup's account, the voice's key and\n\
         # lamp-update's state to hand in: without them it has nothing to say who the lamp is.\n\
         ConditionPathExists=/var/lib/pai-setup/done\n\
         ConditionPathExists=/etc/pai/setup/backend.json\n",
        "# Not before setup has finished (#806), and only with the voice's key and lamp-update's state\n\
         # to hand in. Without setup's account (a robot set up on the network it is already on, #10751)\n\
         # it runs the agents' forwarder alone, with the voice's key, so Hermes and OpenClaw reach the\n\
         # model as on a lamp, with no Backend pairing; nothing that needs the account runs.\n\
         ConditionPathExists=/var/lib/pai-setup/done\n",
    ),
    (
        "product/pai-cloud.service",
        "ExecStartPre=-+/usr/bin/systemctl stop os-server.service\n",
        "# Only with setup's account: without it pai-cloud is the forwarder alone and never on the broker,\n\
         # so it must not stop os-server (#1418).\n\
         ExecStartPre=-+/bin/sh -c 'test -e /etc/pai/setup/backend.json || exit 0; exec /usr/bin/systemctl stop os-server.service'\n",
    ),
    (
        "product/pai-cloud.service",
        "# the voice's key (the ping's bearer) and lamp-update's state (the build, for `version`).\n",
        "# the voice's key (the ping's bearer) and lamp-update's state (the build, for `version`).\n\
         # No account (#10751): an empty one, which pai-cloud reads as none.\n\
         SetCredential=account:\\n\n",
    ),
    // #10152: pai-eyes asks pai-npu on the bus's npu/look, npu/asd, npu/body,
    // npu/expression and npu/activity, so pai-npu takes no --faces-socket and
    // serves no faces.sock.
    (
        "product/pai-npu.service",
        "# PAI_EYES_NPU: #8964, the eyes' YuNet, face mesh and face print on the NPU, for pai-eyes alone on --faces-socket\n\
         # below; on, the same line here and in pai-eyes.service (its why and rules are its row in docs/switches.md). Unset,\n\
         # --faces-socket does nothing: no second socket, no fetch, no file. On, the models come from the same Store as\n",
        "# PAI_EYES_NPU: #8964, the eyes' YuNet, face mesh and face print on the NPU, for pai-eyes alone on the bus's private\n\
         # calls npu/look, npu/asd, npu/body, npu/expression and npu/activity (#10152, each input attached as a sealed memory\n\
         # file); on, the same line here and in pai-eyes.service (its why and rules are its row in docs/switches.md). Unset,\n\
         # nothing of it runs: no call served, no fetch, no file. On, the models come from the same Store as\n",
    ),
    (
        "product/pai-npu.service",
        " --models-host cdn.autonomous.ai --faces-socket /run/pai-npu/faces.sock\n",
        " --models-host cdn.autonomous.ai\n",
    ),
    (
        "product/pai-eyes.service",
        "# PAI_EYES_NPU (#8964): YuNet, the face mesh and the face print on the NPU, asked of pai-npu's\n\
         # /run/pai-npu/faces.sock, the CPU's for any look, face or check the NPU fails; on, the same line here and in\n",
        "# PAI_EYES_NPU (#8964): YuNet, the face mesh and the face print on the NPU, asked of pai-npu on the bus's private\n\
         # call npu/look (#10152), the CPU's for any look, face or check the NPU fails; on, the same line here and in\n",
    ),
    // #10709: the skills' manage helper says the skills folder on the bus's
    // skills/folder after each request, so the bus is writable to it.
    (
        "product/pai-skills-manage@.service",
        "# the folder's mode. ProtectSystem=strict still limits its writes to the two paths below.\n\
         # It answers one line and exits. Only the skills folder and that state folder are writable; /etc\n\
         # is read-only, the key with it.\n",
        "# the folder's mode. ProtectSystem=strict still limits its writes to the paths below.\n\
         # It answers one line and exits. Only the skills folders, that state folder, the voice's made\n\
         # skills and the bus (skills/folder, #10709) are writable; /etc is read-only, the key with it.\n",
    ),
    (
        "product/pai-skills-manage@.service",
        "ReadWritePaths=/var/lib/pai/skills -/var/lib/pai/skills-dev -/var/lib/pai-skills-state -/var/lib/pai/voice/made-skills\n",
        "# The bus, to say the skills folder after each request (skills/folder, #10709; docs/skills.md).\n\
         ReadWritePaths=/var/lib/pai/skills -/var/lib/pai/skills-dev -/var/lib/pai-skills-state -/var/lib/pai/voice/made-skills -/run/pai-bus\n",
    ),
    (
        "product/pai-skills-manage@.service",
        "User=root\nGroup=root\n",
        "User=root\n\
         Group=root\n\
         # In the bus's group (skills/folder, #10709): a folder it makes on the bus keeps the parent's set-group-ID\n\
         # bit (chmod clears it for a caller outside the folder's group without CAP_FSETID), so its kept value is\n\
         # root:pai and pai-skills reads it. With CAP_DAC_OVERRIDE it reads nothing more than before.\n\
         SupplementaryGroups=pai\n",
    ),
    // #12964: every hearing of the name is told with how sure it is, on one topic (contract 0.342).
    (
        "product/pai-name.service",
        " --least 0.9 --step-ms 10 --near 0.5 ",
        " --least 0.5 --step-ms 10 ",
    ),
];

// Replay the reviewed name map on the historical inputs only. The updater
// switches and recovery slices stay literal. Build all six agent layouts once.
fn expected_files() -> &'static BTreeMap<String, String> {
    static FILES: OnceLock<BTreeMap<String, String>> = OnceLock::new();
    FILES.get_or_init(|| {
        let output = Command::new("python3")
            .args([
                "-I",
                "-B",
                "-c",
                r#"
import json, pathlib, runpy, sys
sys.path.insert(0, '../../tools')
tool = runpy.run_path('../../tools/rename-installed.py')
replay = tool['Replay'](json.loads(tool['MAP'].read_bytes()))
root = pathlib.Path(sys.argv[1])
files = {}
def add(key, text):
    if key in files:
        raise ValueError('duplicate fixture ' + key)
    files[key] = text

for path in root.rglob('*.fixture'):
    name = path.relative_to(root).with_suffix('').as_posix()
    folder, _, leaf = name.rpartition('/')
    text = path.read_bytes().decode()
    if folder.startswith('skills-'):
        mapped = True
    elif folder:
        mapped = folder == 'product' and not leaf.startswith('lamp-update')
    else:
        mapped = leaf in ('lampos.conf', 'exit-note.conf', 'sysstat.conf',
                          'lamp-skill-start-dir.service', 'codex', 'claude', 'hermes-run-env.sh')
    if name == 'lamp-update-harness.service':
        # Only the helper directory moves in this updater unit.
        text = text.replace('/usr/local/lib/lampos', '/usr/local/lib/pai')
    if not mapped or (folder == 'product' and leaf in replay.retain):
        add(name, text)
    if mapped:
        source = 'os/deploy/' + name if folder else tool['PRODUCT'] + leaf
        target = replay.destination(source).rsplit('/', 1)[1]
        expected = replay.rewrite(source, text)
        if folder.startswith('skills-'):
            # These settings belong to the fixed updater and its launch protocol.
            for key in ('HERMES_SKILLS', 'HERMES_GATEWAY', 'OPENCLAW_SKILLS',
                        'OPENCLAW_GATEWAY', 'OPENCLAW_NPM_CI', 'SKILL_DEFAULT_AGENT'):
                expected = expected.replace('PAI_' + key, 'LAMP_' + key)
        if folder.startswith('skills-') and leaf == 'openclaw':
            # The wrapper checks the gateway unit as an escaped cgroup suffix.
            expected = expected.replace(r'/lamp-openclaw-gateway\.service$',
                                        r'/pai-openclaw-gateway\.service$')
        add(folder + '/' + target if folder else target, expected)
json.dump(files, sys.stdout)
"#,
                STABLE,
            ])
            .output()
            .expect("run the installed-name replay on build 21233");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&output.stdout).unwrap()
    })
}

/// Units added since 21233, so with no fixture to compare: each pinned by its
/// reviewed bytes, so that any later edit, even in a comment, still fails.
fn added_digest(name: &str) -> Option<&'static str> {
    match name {
        // #10152: the eyes' camera helper, resident and answering the bus's
        // camera/reauthorize for pai-eyes alone, in place of 21233's
        // lamp-eyes-camera.socket and its template (which no install writes
        // now and no update removes).
        "product/pai-eyes-camera-helper.service" => {
            Some("9bf57fb9d6859d4081587df246d17aaca1417948006de035477daa18f8307523")
        }
        // Brain v3's new parts, on `first/brain-v3` only: added units no
        // lamp has (`migration::catalog::ADDED`), pinned as read.
        "product/pai-posture.service" => {
            Some("94b00ce48dc96a2a1060965b530685043ecd781d1338c755a5f08c225c68142a")
        }
        // It no longer waits for `pai-mood.service`, retired (#12577).
        "product/pai-gate.service" => {
            Some("3bfe75b2ff9964d972442d3127982b0a57ec2a21363139f76f5e16c367b673e9")
        }
        "product/pai-attention.service" => {
            Some("9ae4862d228b34ddbcd4e2a9dfe4ce567ffee5f6d699703749376acba3c1b084")
        }
        "product/pai-light.service" => {
            Some("bfd432a0605b26c288169922907c8999fdb574f104d939449a367f624898e8d1")
        }
        "product/pai-learn.service" => {
            Some("6db5bc32537c2eb81b5879bea0428e5bc002b86e1cc157941b8a9747d3e3dc4d")
        }
        "product/pai-act.service" => {
            Some("f2be29c53371be117ecef03a1e8466579c2b1b0fe51aae704929e145e91dee8f")
        }
        // One act of the library's, in a unit of its own (contract 0.197).
        "product/pai-act-run@.service" => {
            Some("7ebd0282bde2b821acee3e0b3783fd1f30864ee07fff4bd2e9c9b4cb804c31df")
        }
        "product/pai-act-run.socket" => {
            Some("25cf4134d35b5a5ffa9ad74b14a8765afa887f21f41fa2cc5f18f43549d1cbcb")
        }
        // Ruling 1 of 23 Dec 2026: the mind moves from its crate's folder into the
        // product, as the B arm ran it. It judges each line too.
        "product/pai-mind.service" => {
            Some("b295e520f35f651b6ce8817a1550276ccf622b9ecd465b3b56c8b2d293daf092")
        }
        "product/pai-thought.service" => {
            Some("b20106768bc19b5ffb0f21d206ba6cc8c6970a45c5c6fe06d8c9a955db5f820c")
        }
        // The mind's web look-ups, from its crate's folder (#12578).
        "product/pai-search.service" => {
            Some("8ba59b1b8a14816ef2d2734f9817e1c4028bd08187c8e6c61ac4369e885ea519")
        }
        // #10709's A41: setup's one-shot that publishes the owner's
        // language on the bus at each start of the lamp, added as Brain
        // v3's parts are.
        "product/pai-setup-language.service" => {
            Some("1a5f297bd51485a5dcd142fa63f0436bc30c354124965ca7950352a65975cfd3")
        }
        // What a new lamp has met (contract 0.212).
        "product/pai-setup-meeting.service" => {
            Some("9f39302f5d4ea2b391f063274c205521e56f626848daa4b757f7f509dd7360c0")
        }
        // The lamp's yeses and the settings asked for out loud.
        "product/pai-setup-settings.service" => {
            Some("cba735c3f4866ea74d13172a6b3e733a4bc3e0d2f956f8f121a369871943ad03")
        }
        // The programs in the old voice's place (#12964): the sound card, the words out of it, the words
        // into it, and the stop word.
        "product/pai-sound.service" => {
            Some("c8f25aa73195dc995c222aeeb6e5d1403a4daf10a8d64bbacd367a5e62b5e7fa")
        }
        "product/pai-hear.service" => {
            Some("558c74bb6cbfd9207d1f052f34e3dc6d077595986907a5ce6919d4c201e95afa")
        }
        "product/pai-speak.service" => {
            Some("95110cb8a7d61f56172394b556cb006368e62358d7242b37ef2e72459fbfdf47")
        }
        "product/pai-stop.service" => {
            Some("bb5ea0e75df2058aa69d558fc504cc7482f270fb4e86b71396a7ec1ddab6a437")
        }
        // Whose voice said a line, a child of the old voice's until now.
        "product/pai-same-voice.service" => {
            Some("187684e9f9d3e5396cf94d39f6eb46ab5043e904a2cf0770ff9ab56c5e3c53cd")
        }
        _ => None,
    }
}

// #11080 and #11125 changed helper logic as well as names. Pin both the
// original and the reviewed installed bytes independently of the live tree.
fn installed_digests(name: &str) -> Option<(&'static str, &'static str)> {
    match name {
        // #10529 removes the speaker self-test and stall switches and the
        // adjacent stall comments; #11589 removes `PAI_RESTORED_MUTE` (and
        // lamp-4ace's comment on it), the restart guard's switch, which no
        // start reads since a crash never mutes. Pin both mapped 21233 units
        // and their replacements.
        // #10529 (#11329) also drops the PAI_MEMORY_HITS_PLACES_20 line and its
        // comment from the product unit only; the lamp-4ace unit never had it.
        // #9774 (#11489) also folds the about-me switch lines into one, in the
        // product unit only; the lamp-4ace unit never had them. #10529 group 8
        // (#11530) drops the PAI_MEMORY_NOTE_ABOUT_MOST line, product only.
        // #10529 group 7 (#11528) drops `PAI_MEMORY_NOTICED_IN_RANK`, product
        // only. #10529 group 4 (#11352) drops the journal, lookup focus and
        // day-lines switches from the product unit; the lamp-4ace unit is
        // unchanged. #10529 group 5 (#11513) drops `PAI_MEMORY_OVERALL_SPAN`,
        // product only.
        // #10152's last units step sets PAI_EYES_WHO_SOCKET to `eyes/who`, the
        // service it names, no path, with its comment, product only.
        // #10529 (#11323's redo) drops PAI_MEMORY_HITS_WITHIN_MS and its
        // comment, product only.
        // Ruling 1 of 23 Dec 2026 sets `PAI_SECOND_CHAT=agent` and
        // `PAI_SECOND_AGENT_URL=bus:voice/say` with their comment, product only:
        // the mind answers every line.
        // The Gemini Live route's removal (23 Dec) drops PAI_PROVIDER_PATIENCE,
        // which only its worker read, and the comments naming Live.
        // #12831: the mind has a due reminder said, so `PAI_SCHEDULE_SPEAK`,
        // `PAI_SCHEDULE_DELIVERY_DIR` and `PAI_OFFLINE_RINGS` go. So does
        // `PAI_DESK_TIME`: the mind knows the sitting from `world/state`.
        // The settings that nothing reads since the voice's own chat went are
        // out too.
        // 0.174 gives it the speaker's volume: its card and control, and the folder
        // of the kept level and the night's limits, pai-actions' until then.
        // The spoken setup is out, and so are the switches of a face kept or
        // renamed by the voice: no line of either is left.
        // 0.235 takes out its own sign-in, `PAI_TASKS_SIGN_IN`: the talk has it.
        // Its own functions for the settings are out (`pai-act` has `set_setting`),
        // and with them `PAI_REPORTS` and `PAI_SLEEP_ASKED` and their comments.
        // Ended work is told by the mind (0.261): `PAI_TASK_NEWS` and `PAI_TASK_NEWS_AT_PAUSE` are out.
        // The five switches of the rules that joined and held a line are out
        // (contract 0.255), and the session person is the eyes' alone. So are the four
        // of who a line was said to: `pai-call` says that.
        // The question about a face from a photo is the brain's (0.300): `PAI_PHOTO_FACES` is out.
        // The night is `pai-learn`'s (0.295): the five switches of the voice's are out.
        "product/pai-voice.service" => Some((
            "7cff9d8695d8a959c6e3a5b8a5c5f167e2d946f5297bc3db7f600040dd3c7e68",
            "cfbbad7a2a98e830a8659355fec4ea267cd1996a33f48aa8549df181e6c69fd5",
        )),
        // #10529 group 7 (#11528) rewords the meaning-search comment: a fused
        // recall keeps fusion's order. #10152 then says its socket has the
        // trust the eyes' who.sock once gave, as that socket is gone. #10709's
        // A42 gives it the owner's name credential, pai-skills' until then, and
        // `--owner-file %d/owner` for `memory/person`. Pin the mapped 21233
        // unit and its replacement.
        "product/pai-memory.service" => Some((
            "4154624237f75c48190be71e36c5e065ed90178b132a976f4212988d13bc8881",
            "21a2a67d480a1187f22ca9ed9ddaf5bbe70b264d2add97575e1caaee09b22ade",
        )),
        // #11137 and the FAQ rename change 46 of 84 bundled skill files.
        // #10682 changes only the FAQ when line in that installed bundle, and
        // #11298 the when line of ten wellbeing skills (snooze vs off).
        // #11243 removes 13 files of five disabled trials. All 71 retained files match.
        // #11244 removes 12 more files and changes only faq/knowledge.md.
        // #10683 adds welcome-back's moment sentence (the model may call
        // `stay_quiet`) to its SKILL.md and nothing else. (#11135's light-out
        // comment is no longer in the bundle: light-out is one of the five.)
        // Pin both bundles so another edit, even in a comment, still fails.
        // #11312: faq's knowledge names Ask Grok under Linked accounts.
        // The PM's 11:49 on #11876 (Brain v3): with `PAI_SKILLS_ASK` gone,
        // welcome-back's SKILL.md and the comments of welcome-back,
        // watch-you-leave and smoky-air's skill.toml say the choice weighs
        // what a skill starts by itself. Text and comments only: no key or
        // value changes, so an update or a rollback runs every skill as before.
        // #12537 (Brain v3): night-sleep's SKILL.md says `pai-thought` holds the
        // lamp's sleep now. Text only: no key or value changes.
        // #12713 (Brain v3): pose has no "okay" of its own: its say step and
        // `speak = true` are gone, so the stand is asked at once.
        // #12831: night-sleep is no product skill now, and faq's knowledge
        // doesn't name it. The mind says when the lamp sleeps, and its rest was
        // refused already, so no lamp does anything else. Nor is reminders one:
        // the mind has a due reminder said. faq's knowledge no longer names
        // a search setting the voice had; a comment only.
        // Nor is light-show: the shows are acts of pai-act's library, and faq's
        // knowledge says "stop" ends one.
        // #12831: act-it-out, a skill the agent does by its page, is new.
        // Contract 0.311: so is calendar.
        // Contract 0.212: head-pat and head-pat-wiggle answer a pet in a new lamp's first talk too.
        // onboarding is no product skill now: the lamp leads its first talk itself, and faq's knowledge says so.
        // Contract 0.261: task-news is no product skill now, the mind tells what came of a person's work.
        // faq's knowledge says which agent and model it runs on are read with the talk's `status`. Text only.
        // welcome-back, watch-you-leave, music-sway, head-pat and head-pat-wiggle are out: the thinking says
        // hello, looks after somebody, sways and answers a hand by its own acts (contract 0.326).
        // What a skill says holds no old trigger's condition any more; `did_ms` tells when it was last done.
        // 0.326: each skill says in one line (`when`) when it fits, and the thinking picks by it.
        // Contract 0.328: `mail` is new, also to themselves (`me`), and `calendar` puts things in.
        // Contract 0.320: prepare-unplug says what is asked as it folds (`asks_then`), and its own
        // question after the fold (`ask_off`) is gone: `pai-mind` asks, and brings the yes.
        // #13006: company-lean and company-look are out, nothing asked for them.
        // #12992: the FAQ describes voice shutdown, night limits, saved pictures and the current skills.
        // #13006: the droop can be switched off. The unplug skill waits for proof before asking.
        // #13006: the FAQ explains button release, what survives forgetting a conversation, recordings and how long
        // written entries and pictures are kept.
        // #13006: a failed fold warns people to keep their hands clear in prepare-unplug.
        // #13006: bedtime-morning holds the light at two fifths of the day's.
        // #13038: the body owns the guarded fold. No installable files for it remain in the bundle.
        // #13038: posture comes with sit-back as one of its kinds, and the FAQ names both so.
        // #13038: the night is the lamp's own, by its owner's quiet hours. The skill that had it leaves the bundle.
        // #13038: point-light's look finds the thing and turns to it once (`look.md`), and its page says that it looks itself.
        // #13110: stuffy-air is in the product's install again, alone of the optional nudges (the PM, 30 Dec, #13165).
        // #13294: point-light is for aiming and lighting up as well, where they know where the thing is.
        // #13293: mail says how to count, one search for 10 in the inbox.
        // #13194: the pose and posture pages each say they are not the other.
        "lamp-product-skills" => Some((
            "84527224bb9cf941003ecd472cf75265aa715719d782857b26376547e1f0378a",
            "edcdb959aca50f913ffb563c821d40fee6a93fa22877261670d70b26755e2faf",
        )),
        // #11176 also updates the connection hint for default-on access.
        // Prefer PAI sockets and tokens, respecting an explicitly empty token.
        // #11606: comments only; the gone app-tools switch is no longer named.
        // #11854: keep_connected(app=True) reconnects an installed app through pai-control's restart.
        "sdk-python/lampos/client.py" => Some((
            "f446ebd9ad0dbe0bf970d17ee3c677d444e576eddf3ce378bc8ea9c515e447f7",
            "1ea0e70415d63079aeb65ac21c572bb34f55012676aaf05088cd2e6e514a6265",
        )),
        // Prefer PAI_LOG.
        "sdk-python/lampos/debug.py" => Some((
            "9f71d4456cfa66af6446902392557e79ba4ea7726ba17a50a84a2f5365b3d948",
            "f29c7bbf6e56ca429e924fae923300e97c322ea17ab9884ed25a35f5e323b0a5",
        )),
        // Prefer PAI_HOME.
        "sdk-python/lampos/keys.py" => Some((
            "03e0ca1cd936142b02a6f61adb70c700561f8eca363bc563f89ed59cf69823a8",
            "7ec1166553eafb32149ca7991a9a8de247aa9b189e6e7efe735eb28e574e9f67",
        )),
        // Subscribe to robot/pause alongside lamp/pause.
        "sdk-python/lampos/push.py" => Some((
            "fc539b0aabe4d4c15cdbda4cdf1d2296189d25b9b1416e88a9119ef5ca437a2d",
            "0f5fa3e077ad3022fb4fc76e3b2fe14d744ca9dfc1043f8f4d23db323cfd973c",
        )),
        // #10971 synchronized the title across the three schema copies, and #11606
        // names the settings its descriptions give by their new names, with the
        // gone summary and sooner switches no longer named. Text only. Brain v3
        // (#11922, contract 0.7) adds `brief`, a skill's line for the mind.
        // #12018 adds `own_move` to the core permissions' names. #12831 takes out
        // the `sleep` grant, `through` and `broken_by`: only night-sleep used them,
        // and `[reminder]` and `from = "schedule"`: only reminders did.
        // #12831: `page`, a skill an agent does by its page alone.
        // Contract 0.212 takes out `[onboarding]`, its grant and `from = "onboarding"`: only that skill used them.
        // Contract 0.261 takes out `[news]` and `from = "tasks"`: only task-news did.
        // Contract 0.341 lets an agent page declare its own local [schedule], and 0.358 any skill on its chosen days.
        // Contract 0.383: each linked service by its one name.
        // Contract 0.328: a skill done by its page may have `"write"` in an account.
        // #13038: `[was]`, `[seen]` and `[does]`, a skill's kinds with a switch, a fact and a line each. Contract 0.523
        // takes out `[startle]` and its grant: only that skill used them.
        // #13038: a watch asks for no words any more, only that somebody asked aloud, and says how it stands; a record of the room says where it begins.
        "sdk-python/lampos/skill-format.schema.json" => Some((
            "9b7da564b75e6745658111726aee6b801f0a8431f42104c1832a09591e13c5cd",
            "2ee4822dc82f39564c63e56673e3558b9a405a6021767f799c2d30b36d0ed48e",
        )),
        // #11079: FakeLamp's `app.took` answers `taken` as the lamp does (only for a turn
        // `trigger()` named, once).
        // #11606: comments only; pai-control and pai_msgs named, the gone app-tools switch not.
        // #11854: FakeLamp.restart_app_socket() restarts the fake's app socket for reconnect tests.
        "sdk-python/lampos/testing.py" => Some((
            "d31cc3e84643974a284de97934d808750bb3f50ac0fd1709f894cddc23b4d04f",
            "bf29c3b6b3c03f13e5aaf4537a1fac415df7742b2bc23280d8ad72f2bde2d8be",
        )),
        // Prefer PAI account, store and token settings.
        "sdk-python/lampos/store.py" => Some((
            "6ae5028553340b6c6126045ca93816db8742f03ff6dbbe286a8afaf7fd47473d",
            "7f889115b473095551b725c6ab51269b10a76e0c65b748a748827ff6569dcb48",
        )),
        // #11596 names the new settings, paths and `pai_msgs` in these five
        // files' messages, help and comments; `client.py`, `store.py` and
        // `testing.py` above moved with it. Text only.
        "sdk-python/lampos/app.py" => Some((
            "5e9a11c7eed9bf31a48a268d8bca595c8d77c1a1ba82378fbd32a7daa09bed4b",
            "bab50a193cff07038b4db38adc4f25fba24644f6324a44ab03ec7cf4f5fc05ae",
        )),
        "sdk-python/lampos/cli.py" => Some((
            "df10a4e74c075f76e80bb463868830c6143ee8865a3040e4f4ddff28b94aaa21",
            "ee854296284b5b7fedf814921e927f9a13d9e7608a791ea1afaeabbd3fd87ead",
        )),
        "sdk-python/lampos/moves.py" => Some((
            "14b7924c2d9886eaa51ee15ee3c11f6aa7fc799b1254d45add227d5779c9689c",
            "da9d1a72e05a1a2f8e2841f932f14fe57d3d3da2b8af995c246122e2594a1be5",
        )),
        // #11312: the Store check's service codes name grokbot.
        "sdk-python/lampos/skillcheck.py" => Some((
            "ea3f70b2f636d6ca44bb60d2c509fc1e90f98a1b3d29c87700c4e4589d6803f0",
            "e399b16035913b6d3585a3201474562cb241419901ac279a463673b629f91b77",
        )),
        "sdk-python/lampos/studio.py" => Some((
            "1bd2297088844e109cc1f8fd3aff872cb86debf54aacdcdb4dc29a47bbc06c83",
            "7cf717acb1bca530be8e44131f9a2a5c805b5481304b32a9dd67b095a3f25b90",
        )),
        // The docs' copies of the control schema, the hardware sheet and the
        // model name the new settings, paths and `pai_msgs` (#9961); the
        // gone app tools switch is no longer named. Text only.
        // #11312: the control schema names the grokbot service.
        // #12831: the door of an agent at its work.
        // One connection carries all of an agent's work.
        // Contract 0.383: each linked service by its one name.
        // Retiring the old voice removes the unavailable turns.finished event.
        // A clip may be as loud as the lamp's own sounds, and hello says how loud (`app.py`, `client.py`, `debug.py`
        // and `testing.py` above with it).
        "sdk-python/lampos/control.schema.json" => Some((
            "8a0d7c7fe6375518f6d857ca0e36284fb25506da7a539945bc53b9ea76480abb",
            "454fef3dcd8e18e2e69a32d6fad6d284650ccd99bcee27f8735832df72206419",
        )),
        "sdk-python/lampos/lamp.hardware.json" => Some((
            "31eb7a476d3914e3785a3a252d5e9ba767f6a293fc63f2d8512c1954e91edae3",
            "7aec927cf78d12a0f6445906594c5974494dc0bf65fba7c9ddc56f57dd028869",
        )),
        "sdk-python/lampos/lamp.model.json" => Some((
            "4e69d219efd4dc5a32d60ebe8159a44806288759b92c82985d4ca4ed0d91641b",
            "e0f6370e7006899e2389f0e0a34e5b7ae06d51e6000cddb973d21c85470bdb05",
        )),
        _ => None,
    }
}

// #9961 (train 7.2) deliberately adds these lines to every namespace script
// the build writes for the product: the old name of each folder the
// namespace shows, as the move leaves it on the lamp. Allow only this exact
// change, once, before comparing with 21233.
const OLD_NAMES: &str = concat!(
    "# A moved folder's old name, a link on the lamp (#9961), is shown here too: launchers name it as text.\n",
    "for n in \"$H\" \"$W\"; do on=${n#/var/lib/}; on=${on%%/*}; case $on in pai-?*) [ -L \"/var/lib/lampos-${on#pai-}\" ] || ln -s \"$on\" \"/var/lib/lampos-${on#pai-}\" || fail \"old name of $n not shown\" ;; esac; done; unset n on\n",
    "if [ -n \"$K\" ]; then mkdir /var/lib/lampOS && ln -s ../pai/skills /var/lib/lampOS/skills || fail \"old name of $K not shown\"; fi\n",
);

/// Deliberate edits of installed files since 21233, each reviewed with its
/// effect on updates and recovery (docs/updates.md): the file's name, a
/// piece of its replayed historical bytes, and what replaces it. Each piece
/// is there exactly once, so an edit never matches by accident.
const EDITED: &[(&str, &str, &str)] = &[
    // #12192: HAT v2's room microphone has its gain set at each start, by its
    // card's name.
    (
        "product/pai-ears.service",
        "ExecStartPre=-/usr/bin/amixer -c device_cmedia sset Mic capture 4\n",
        "ExecStartPre=-/usr/bin/amixer -c device_cmedia sset Mic capture 4\n\
         # HAT v2's room microphone is on the board's own codec (sndi2s4), its gain 10 (3 dB a step). The board maker's\n\
         # start script sets it by card number, so where the camera's sound part came up first it stayed 0 and the room was heard\n\
         # 30 dB too low: on 2 of 5 lamps read (#12192). By the card's name here, both sides, at each start; HAT v1 has the codec\n\
         # and doesn't use it.\n\
         ExecStartPre=-/usr/bin/amixer -c sndi2s4 cset \"name='ADCL PGA Volume'\" 10\n\
         ExecStartPre=-/usr/bin/amixer -c sndi2s4 cset \"name='ADCR PGA Volume'\" 10\n",
    ),
    // `pai-peek` retired (#12964): nothing starts after it, reads an agent's steps for it, or removes
    // what it kept.
    (
        "product/pai-bridge.service",
        "pai-npu.service pai-peek.service pai-services.service",
        "pai-npu.service pai-services.service",
    ),
    (
        "product/pai-bridge.service",
        " -/run/pai-npu -/run/pai-peek -/run/pai-phonon",
        " -/run/pai-npu -/run/pai-phonon",
    ),
    (
        "product/pai-cloud.service",
        "# The owner's dev monitor from the app (#5883, #6401; cloud.md \"The dev monitor\"): monitor.set/get/link in `can`, so the\n\
         # app shows its switch. The monitor itself stays off until the owner turns it on in the app. On for every lamp: the lead's call (16 Nov).\n",
        "",
    ),
    (
        "product/pai-tasks.service",
        "# An OpenClaw task's own steps on the bus (#7267, docs/tasks.md \"An agent's steps\"): each tool call, its result's first\n\
         # 120 bytes, the agent's reply and an error, read from its session in OpenClaw's SQLite every second (read-only),\n\
         # nothing written. Read while pai-peek is in monitor mode (#9211: the words go only to its socket, the bus\n\
         # copy has none).\n",
        "",
    ),
    (
        "product/pai-setup-change@.service",
        "only from pai-cloud; the\n\
         # dev monitor's kept turns (#9211, pai-peek's StateDirectory), removed at the owner's Off once pai-peek stopped.\n",
        "only from pai-cloud.\n",
    ),
    (
        "product/pai-setup-change@.service",
        " -/var/lib/pai/light -/var/lib/pai-peek\n",
        " -/var/lib/pai/light\n",
    ),
    // What the person says to the last word of an agent that ended goes to that agent (docs/switches.md, #12992).
    (
        "product/pai-tasks.service",
        " --close-told --reply-named",
        " --close-told --answer-ended --reply-named",
    ),
    // 0.174: two comments that named pai-actions for the volume and the recordings.
    (
        "product/pai-control.service",
        "the voice's say socket, pai-actions' call socket (`volume`),\n",
        "the voice's say socket, pai-act's `act/ask` on the bus (`volume`),\n",
    ),
    (
        "product/pai-skills.service",
        "# The same line in pai-voice, pai-skills and pai-actions; played on",
        "# The same line in pai-voice; played on",
    ),
    // pai-actions has nothing left to do (25 Dec 2026): no unit waits for it or is told where it is.
    (
        "product/pai-control.service",
        " pai-actions.service pai-skills-manage.socket",
        " pai-skills-manage.socket",
    ),
    (
        "product/pai-control.service",
        " --actions-socket /run/pai-actions/call.sock",
        "",
    ),
    (
        "product/pai-skills.service",
        "pai-body.service pai-actions.service\n",
        "pai-body.service\n",
    ),
    (
        "product/pai-skills.service",
        " --actions-socket /run/pai-actions/call.sock",
        "",
    ),
    ("product/pai-health.service", " --expect actions", ""),
    (
        "product/pai-cloud.service",
        "ReadWritePaths=/run/pai-bus /run/pai-actions ",
        "ReadWritePaths=/run/pai-bus ",
    ),
    // Brain v3 (contract 0.191): which accounts are linked, by name alone,
    // answered to pai-mind on the bus, for whoever speaks in the private room.
    (
        "product/pai-services.service",
        "Environment=PAI_SKILL_SECRETS=on\n",
        "Environment=PAI_SKILL_SECRETS=on\n\
         # Which accounts are linked, and a read in one for the lamp's agent, answered on the bus (docs/contract/0.191.md, 0.311.md).\n\
         # In the private room whoever asks is the owner, as in pai-voice.service.\n\
         Environment=PAI_PRIVATE_ROOM=on\n",
    ),
    (
        "product/pai-services.service",
        "ProtectSystem=strict\n",
        "ProtectSystem=strict\n\
         # The bus, for services/linked, services/read and services/change.\n\
         ReadWritePaths=-/run/pai-bus\n",
    ),
    (
        "product/pai-services.service",
        "RestrictSUIDSGID=yes\n",
        "# No RestrictSUIDSGID here: every folder of the bus carries its group's bit on, so with it this program could open\n\
         # none of its own there, and no account could be read or changed (docs/bus.md). It is root with no capability.\n",
    ),
    // `PAI_DESK_TIME` is out: the mind knows the sitting from `world/state` (contract 0.170, 0.326).
    (
        "product/pai-skills.service",
        "# PAI_DESK_TIME: its why and rules are its row in docs/switches.md (#7694). The same line in pai-voice.\nEnvironment=PAI_DESK_TIME=on\n",
        "",
    ),
    // Brain v3 (contract 0.19, #12188): the gate's state folder, a person's
    // mute, closed to the bridge as every part's is.
    // The mind's own folder has a socket for a line typed on the lamp, root's alone (contract 0.272).
    (
        "product/pai-bridge.service",
        "peek's, seen's, the linked services',\n",
        "seen's, the mind's, the linked services',\n",
    ),
    (
        "product/pai-bridge.service",
        "InaccessiblePaths=-/run/pai-services -/run/pai-voice",
        "InaccessiblePaths=-/run/pai-mind -/run/pai-services -/run/pai-voice",
    ),
    (
        "product/pai-bridge.service",
        "InaccessiblePaths=-/var/lib/lamp-journal -/var/lib/pai-journal -/var/lib/pai/voice -/var/lib/pai/consent -/var/lib/pai/light\n",
        "InaccessiblePaths=-/var/lib/lamp-journal -/var/lib/pai-journal -/var/lib/pai/voice -/var/lib/pai/consent -/var/lib/pai/light\n\
         # A person's mute, kept by the gate (brain-v3-contract.md 0.19).\n\
         InaccessiblePaths=-/var/lib/pai-gate\n\
         # The day's descriptions of what the lamp saw (thought.md).\n\
         InaccessiblePaths=-/var/lib/pai-thought\n",
    ),
    // ACTS (contract 0.197): the socket that starts one act of the library is pai-act's alone.
    (
        "product/pai-bridge.service",
        "InaccessiblePaths=-/run/pai-apps-manage\n",
        "InaccessiblePaths=-/run/pai-apps-manage\n\
         # One act of the library under way: pai-act alone starts one (contract 0.197). The acts added on the lamp.\n\
         InaccessiblePaths=-/run/pai-act-run -/var/lib/pai-acts\n",
    ),
    // The pictures the lamp's agent was given, in memory (#12831).
    (
        "product/pai-bridge.service",
        "InaccessiblePaths=-/run/pai-act-run -/var/lib/pai-acts\n",
        "InaccessiblePaths=-/run/pai-act-run -/var/lib/pai-acts\n\
         # The pictures the lamp's agent was given, in memory (install.md, \"Hermes on the lamp\").\n\
         InaccessiblePaths=-/run/pai-hermes-pictures\n\
         InaccessiblePaths=-/run/pai-amp-mute-line\n",
    ),
    // The lamp's own lines as pai-speak keeps their sound, closed to the bridge as every part's state is.
    (
        "product/pai-bridge.service",
        "InaccessiblePaths=-/var/lib/pai-thought\n",
        "InaccessiblePaths=-/var/lib/pai-thought\n\
         # The lamp's own few lines as sound, in what may be a person's own voice (hear-and-speak.md).\n\
         InaccessiblePaths=-/var/lib/pai-speak -/run/pai-speak\n",
    ),
    // pai-cloud's state folder closed to pai-skills, which asks the relay's
    // day used on cloud/day_used now (#10709 A43, the app team's P3 on #12156).
    (
        "product/pai-skills.service",
        "InaccessiblePaths=-/var/lib/pai/consent\n",
        "InaccessiblePaths=-/var/lib/pai/consent\n\
         # pai-cloud's state folder is its own: this part asks the relay's day used on cloud/day_used (#10709 A43).\n\
         InaccessiblePaths=-/var/lib/pai-cloud\n",
    ),
    // So are its pose and its look (contract 0.194): it sends nothing on the body's own sockets.
    (
        "product/pai-skills.service",
        " --gaze-socket /run/pai-body/gaze.sock --mood-socket /run/pai-body/mood.sock",
        "",
    ),
    // A skill's light is asked of pai-act alone (contract 0.194), so the switch that sent it to the
    // ring is gone.
    (
        "product/pai-skills.service",
        "# A skill's light is asked of the ring (#1132): the ring's half is the voice's PAI_LIGHT_REQUESTS (17 Oct).\n\
         Environment=PAI_LIGHT_REQUESTS=on\n",
        "",
    ),
    // #10709, B1, B3, B4 and B7: pai-cloud asks pai-skills on `skills/state`
    // for its off file, the camera's and seen_more's yeses and the runs
    // counted, and no longer sees pai-skills' state folder.
    (
        "product/pai-cloud.service",
        "InaccessiblePaths=-/run/pai-eyes-image\n",
        "InaccessiblePaths=-/run/pai-eyes-image\n\
         # pai-skills' state folder: the page and the reports ask pai-skills on `skills/state` for the skills\n\
         # turned off, the owner's camera and seen_more yeses and the runs counted (#10709), never read it here.\n\
         InaccessiblePaths=-/var/lib/pai-skills-state\n",
    ),
    // #10709, E3: the skills page, its remove and files checks, Share and
    // the reports ask pai-skills on `skills/catalog` for the skills there
    // are, and load none in pai-cloud; the four switches stay for Share's
    // packer, which still loads the skill it packs.
    (
        "product/pai-cloud.service",
        "# So the skills page loads skills as pai-skills does: its list loads each skill in this process\n\
         # (lamp_skills::load_each), and these four of pai-skills' switches change what loads. A connector's\n",
        "# So Share packs a skill as pai-skills loads it: its packer loads the skill in this process\n\
         # (pai_skills::package::pack), and these four of pai-skills' switches change what loads (the skills\n\
         # page loads none here: it asks pai-skills on `skills/catalog`, #10709). A connector's\n",
    ),
    // #10152, the eyes' known files retired (#10686): who is known is asked on
    // the who socket. pai-eyes takes an old line's --known-file once and
    // ignores it; pai-cloud asks the eyes, not `tellable`; pai-skills is
    // given the eyes' who socket in place of the known file; and two
    // comments that named the known file say the eyes' answer.
    (
        "product/pai-eyes.service",
        " --known-file /run/pai-eyes/known",
        "",
    ),
    // The head's aim is `pai-attention`'s alone, on `body/gaze_command`
    // (#12761): the eyes send the body no aim, so their line names no body
    // socket. pai-eyes takes an old line's --body-socket once and ignores it.
    (
        "product/pai-eyes.service",
        " --body-socket /run/pai-body/gaze.sock",
        "",
    ),
    // Who is speaking is read from the eyes' own ears alone: `voice/activity`
    // was the old voice's, and went with it (#12964).
    (
        "product/pai-eyes.service",
        "# Attention (#9157's switch-on): who is speaking, read from the eyes' own speech detector on mic2/audio\n\
         # joined with the voice's speech marks (SPEECH_OWN, HEARD_ACTIVITY), the one near face speaking while that line is\n",
        "# Attention (#9157's switch-on): who is speaking, read from the eyes' own speech detector on mic2/audio\n\
         # (SPEECH_OWN) and no other program's word, the one near face speaking while that line is\n",
    ),
    (
        "product/pai-eyes.service",
        "Environment=PAI_EYES_HEARD_ACTIVITY=on\n",
        "",
    ),
    // The eyes do not read how a face seems (#12464, the PM's ruling of 24
    // Dec 2026): their line names no Blendshape V2 model, and neither unit
    // asks for the expression model. pai-eyes takes an old line's
    // --seems-blendshapes and `,expression` and ignores them.
    (
        "product/pai-eyes.service",
        "# `,expression`: the seems read asks the expression model for the near face's mood, Blendshape V2 alone without its\n\
         # answer (#1671; the owner approved AffectNet-trained mood models on 15 Dec, as relayed on #10529: https://github.com/autonomous-ai/physical-ai/issues/10529#issuecomment-7726443908).\n",
        "",
    ),
    (
        "product/pai-eyes.service",
        "asd,gaze,expression,activity\n",
        "asd,gaze,activity\n",
    ),
    (
        "product/pai-eyes.service",
        "# How the near face seems, on humans/seems for Mood (#1671, #2799): Google's\n\
         # Blendshape V2 from Face Mesh V2's points, both placed by install (models.json). FER+ (`--seems`)\n\
         # never runs here: its training pictures are for research only. Nothing is read without the\n\
         # lamp's yes, for everyone it sees, on consent/state, taken from the voice's service alone (privacy-switch.md). The mesh\n\
         # runs on the look, one a look, so the speaking read above reads the lips, and the read takes its\n\
         # points on its own thread, off the look (eyes.md).\n",
        "# The face mesh (--mouth-model, placed by install, models.json) runs on the look, one a look, so the speaking\n\
         # read above reads the lips (eyes.md).\n",
    ),
    (
        "product/pai-eyes.service",
        " --seems-blendshapes /opt/pai/eyes/models/face_blendshapes.onnx",
        "",
    ),
    (
        "product/pai-npu.service",
        "# `,expression`: the expression read's model, from the Store's expression/ folder (#1671); until the Store has it, the\n\
         # op is refused `unavailable` and the eyes' seems read is Blendshape V2's alone.\n",
        "",
    ),
    (
        "product/pai-npu.service",
        "npu/look, npu/asd, npu/body, npu/expression and npu/activity (#10152",
        "npu/look, npu/asd, npu/body and npu/activity (#10152",
    ),
    (
        "product/pai-npu.service",
        "asd,gaze,expression,activity\n",
        "asd,gaze,activity\n",
    ),
    (
        "product/pai-cloud.service",
        "# The eyes' known file: beside it, their `tellable`, read just before guard mode's named text\n\
         # goes to the broker, so a yes taken back while it waited names nobody (#2562). Read only, as\n\
         # lampos, under ProtectSystem=strict (/run/pai-eyes is 0755, `tellable` the eyes' 0600 file\n\
         # of the same user); missing or unreadable, the text goes unnamed.\n\
         Environment=PAI_CLOUD_KNOWN_FILE=/run/pai-eyes/known\n",
        "",
    ),
    (
        "product/pai-skills.service",
        "# The eyes' known file (pai-eyes --known-file, 0600 to lampos), so a watch's own asker ends it by\n\
         # their face (#1685, docs/guard-mode.md); read only while a watch is on.\n\
         # An Environment= line too, as --known-file is as new as guard mode\n\
         # (19 Oct) and would end an older pai-skills at its start (#2157).\n\
         Environment=PAI_SKILLS_KNOWN_FILE=/run/pai-eyes/known\n",
        "# The eyes' who socket, subscribed to for who is known at the lamp ({\"known_subscribe\":true}: the name and its\n\
         # id alone, pushed on each change) so a watch's own asker ends it by their face (#1685, docs/guard-mode.md)\n\
         # and a hello is asked for its person:\n\
         # the eyes take it from this unit as pai alone (#10152, docs/eyes.md \"Who may ask\"). An Environment=\n\
         # line, as an older pai-skills ignores it.\n\
         Environment=PAI_EYES_WHO_SOCKET=/run/pai-eyes/who.sock\n",
    ),
    // #10709's A42: the owner's name is memory's private `memory/person`, so
    // pai-skills' credential, its switch and their comment go; the credential
    // is pai-memory's now (pinned below).
    (
        "product/pai-skills.service",
        "# The owner's typed setup name, for a made skill's read (#5288). A blank fallback when there is none, so the read\n\
         # is skipped (\"no owner's face enrolled\"), never the unit refused (SetCredential= is LoadCredential='s default,\n\
         # systemd 252). One newline, never empty: an empty SetCredential= in a unit file fails the start at CREDENTIALS\n\
         # (\"Protocol error\", status 243) with the name file or its folder missing (lamp-75c9 and lamp-9adf, 5 Nov); the\n\
         # name is read trimmed, so a newline is no name. Read at the unit's start, so a later rename or a forget-everything\n\
         # leaves the old name, which fails closed: the eyes' known file no longer shows that name, so the read stops at\n\
         # \"not the owner\".\n\
         SetCredential=owner:\\n\n\
         LoadCredential=owner:/etc/pai/person/name\n\
         Environment=PAI_SKILLS_OWNER_FILE=%d/owner\n",
        "",
    ),
    (
        "product/pai-eyes.service",
        "# One memory id per person, kept in people.json through a rename and said on the known file's second line (#2176\n\
         # row 3);",
        "# One memory id per person, kept in people.json through a rename and given in the eyes' answer of who is known\n\
         # (`id`, #2176 row 3);",
    ),
    // #10152, the app's photo of a person comes to the eyes in parts on the bus's
    // eyes/photo, held in their memory only: the folder pai-cloud and the eyes
    // shared (/run/pai-photos) is gone from tmpfiles and every unit. pai-eyes
    // takes an old line's --photo-dir once and ignores it; pai-cloud no longer
    // reads PAI_EYES_PHOTO_DIR.
    (
        "pai.conf",
        "# A face from the app's photo (#1968, docs/cloud.md): pai-cloud writes it, the eyes read and remove\n\
         # it. Neither unit's own folder, so neither one's stop or restart removes it under the other, and it\n\
         # is there before both start (Reviewer-lead on #2263). 0700, as the eyes require.\n\
         d /run/pai-photos 0700 pai pai -\n",
        "",
    ),
    (
        "product/pai-eyes.service",
        "# A face from the app's photo (#5750, cloud.md and eyes.md, \"A face from a photo\"): --photo-dir reads the photo\n\
         # pai-cloud put in /run/pai-photos (made at boot by pai.conf) once, removes it, and keeps its one face's print\n",
        "# A face from the app's photo (#5750, cloud.md and eyes.md, \"A face from a photo\"): pai-cloud sends it in parts on\n\
         # the bus's eyes/photo (#10152), held in memory only, and the eyes keep its one face's print\n",
    ),
    (
        "product/pai-eyes.service",
        " --photo-dir /run/pai-photos",
        "",
    ),
    (
        "product/pai-cloud.service",
        "# The app's faces.add_photo (#1968, cloud.md \"A face from the app's photo\"; on with the eyes' --photo-dir and the\n\
         # voice's asking, #5750): a JPEG of at most 8 MiB from the lamp's own account written as a new 0600 file in the\n\
         # photo folder, the eyes asked, and the file removed after, answered or not; nothing of a photo leaves the lamp.\n",
        "# The app's faces.add_photo (#1968, cloud.md \"A face from the app's photo\"; on with PAI_PHOTO_FACES and the\n\
         # voice's asking, #5750): a JPEG of at most 8 MiB from the lamp's own account handed to the eyes in parts on the\n\
         # bus's eyes/photo (#10152), held in their memory only; nothing of a photo leaves the lamp.\n",
    ),
    (
        "product/pai-cloud.service",
        "Environment=PAI_EYES_PHOTO_DIR=/run/pai-photos\n",
        "",
    ),
    (
        "product/pai-cloud.service",
        "# The bus (the microphones, health and the light) and pai-actions' socket (the volume); the\n\
         # app's photos, for the eyes, with PAI_PHOTO_FACES=on (docs/cloud.md; made by pai.conf at boot);\n",
        "# The bus (the microphones, health and the light, the app's photos for the eyes);\n",
    ),
    (
        "product/pai-cloud.service",
        " -/run/pai-photos -/run/pai-attachments",
        " -/run/pai-attachments",
    ),
    (
        "product/pai-bridge.service",
        " -/run/pai-records -/run/pai-photos\n",
        " -/run/pai-records\n",
    ),
    (
        "product/pai-bridge.service",
        "# the voice's, waking's and the records'; the photos, attachments, the eyes' kept sitting, the camera\n",
        "# the voice's, waking's and the records'; attachments, the eyes' kept sitting, the camera\n",
    ),
    (
        "product/pai-npu.service",
        " -/run/pai-eyes-kept -/run/pai-photos -/var/lib/pai-control",
        " -/run/pai-eyes-kept -/var/lib/pai-control",
    ),
    (
        "product/pai-seen.service",
        " -/run/pai-eyes-kept -/run/pai-photos -/var/lib/pai-control",
        " -/run/pai-eyes-kept -/var/lib/pai-control",
    ),
    // #10152, the eyes' who socket gone: every caller asks the eyes on the bus
    // (eyes/who, eyes/known), and pai-cloud and pai-skills read nothing
    // for them, so their lines go. pai-eyes' --who-socket and the voice's
    // PAI_EYES_WHO_SOCKET stay one build: an older pai-eyes will not start
    // with the recogniser and no --who-socket, and a newer one takes the flag
    // once and ignores it.
    (
        "product/pai-cloud.service",
        "Environment=PAI_EYES_WHO_SOCKET=/run/pai-eyes/who.sock\n",
        "",
    ),
    (
        "product/pai-skills.service",
        "# The eyes' who socket, subscribed to for who is known at the lamp ({\"known_subscribe\":true}: the name and its\n\
         # id alone, pushed on each change) so a watch's own asker ends it by their face (#1685, docs/guard-mode.md)\n\
         # and a hello is asked for its person:\n\
         # the eyes take it from this unit as pai alone (#10152, docs/eyes.md \"Who may ask\"). An Environment=\n\
         # line, as an older pai-skills ignores it.\n\
         Environment=PAI_EYES_WHO_SOCKET=/run/pai-eyes/who.sock\n",
        "",
    ),
    // A build later, once the eyes that take and ignore it are in a promoted
    // build (docs/updates.md, "one build apart"): pai-eyes' --who-socket goes
    // too. The voice's PAI_EYES_WHO_SOCKET becomes `eyes/who`, the service it
    // names, no path; the voice's unit is pinned by its digest above.
    (
        "product/pai-eyes.service",
        " --who-socket /run/pai-eyes/who.sock",
        "",
    ),
    // The old decision model removed (the owner's split, 20 Dec 2026): health
    // no longer expects the `policy` part, which no build has now (Builder 4
    // on #11999).
    ("product/pai-health.service", " --expect policy", ""),
    // #10709's A41: pai-skills reads the owner's language from setup's kept
    // `setup/language`, so its unit no longer names the language file.
    (
        "product/pai-skills.service",
        "# The owner's language, as the voice reads it (#4473): the turn-off's spoken yes is heard by English words only, so\n\
         # an owner who speaks another language is never asked for one, and the lamp stays (#5777, unplug.md step 7).\n\
         Environment=PAI_LANGUAGE_FILE=/etc/pai/setup/language\n",
        "",
    ),
    // #10709's A41 (Mobile's P3 on #12150): pai-cloud reads the language from
    // `setup/language`, so it starts after the one-shot that publishes it at
    // boot, and a `system.info` as the lamp starts never says `en` before it.
    (
        "product/pai-cloud.service",
        "After=network-online.target pai-actions.service\n",
        "# After the owner's language is on the bus (setup/language, published at boot by pai-setup-language, #10709's\n\
         # A41), so the app's first system.info as the lamp starts never says `en` for want of it.\n\
         After=network-online.target pai-setup-language.service\n",
    ),
    // Brain v3, the PM's 11:49 on #11876: what a skill starts by itself is
    // raised as an impulse for the choice (pai-choice), so `PAI_SKILLS_ASK`
    // and its comment go. A pai-skills from before reads the switch: under
    // this unit, without it, such an older binary asks the old Policy of
    // every skill it starts by itself, nothing answers `skills/ask`, and so
    // it starts nothing by itself until updated again. A rollback is silent,
    // never unweighed; a person's own asks (tools, the app) are unchanged.
    (
        "product/pai-skills.service",
        "# PAI_SKILLS_ASK=skip acts without asking the Policy, but for Welcome back's hello: a skill whose\n\
         # [ask] is the Policy's hello is asked still, on skills/ask (pai-policy --hello --act hello --gate),\n\
         # for its hard rules, one hello an hour to each person among them (the first builder, 30 Oct, on the\n\
         # launch testers' findings); unanswered, it is not said. Without PAI_SKILLS_ASK every skill is asked\n\
         # about and refused, and nothing is done.\n",
        "# A skill's trigger starts nothing by itself but a warning: the thinking (pai-thought) asks for a skill on\n\
         # skills/run when its moment has come (docs/skills.md, \"The ask\").\n",
    ),
    (
        "product/pai-skills.service",
        "Environment=PAI_SKILLS_ASK=skip\n",
        "",
    ),
    // Keep the shipped pace and reach. Rest includes breathing and
    // changes of posture, with timed shifts switched off (#12872).
    (
        "product/pai-body.service",
        " --awake-seconds 90 --idle on ",
        " --awake-seconds 90 --idle off ",
    ),
    (
        "product/pai-body.service",
        "# Someone at the lamp (room/presence) keeps a standing lamp up, at most 15 quiet minutes and never with a warm arm; its\n\
         # shifts at rest come every 20 to 60 s and sag the arm toward its fold, livelier after talk (#7301, body.md).\n",
        "# While pai-act is there to ask it down, no time folds a standing lamp (#12872). With it gone, someone at the lamp\n\
         # (world/state) keeps it up, never with a warm arm (#7301, body.md).\n\
         # --idle off (#12872): no shift at rest by a clock, the old runtime's looped sway among them. At rest the lamp breathes, and\n\
         # it moves when something makes it move.\n",
    ),
    (
        "product/pai-body.service",
        "# --speed 300, Tuning::SPEED_CAP (24 Oct; energy level 1, Tuning::ENERGY_SPEED_CAP is 800 for the levels above): ",
        "# The base speed leaves each energy level its own pace, from 300 to 800 counts/s.\n\
         # --speed 300 at level 1. ",
    ),
    // The yeses are said by setup's settings program, which keeps the language and the voice asked for too.
    (
        "product/pai-setup-change.socket",
        "Two other peers, by cgroup: pai-skills\n\
         # for the turn-off alone, and pai-voice for the language or the voice asked out loud alone (not gated by\n\
         # PAI_SETTINGS_CHANGE).\n",
        "One other peer, by cgroup: pai-skills\n\
         # for the turn-off alone (not gated by PAI_SETTINGS_CHANGE).\n",
    ),
    (
        "product/pai-seen.service",
        "# The owner's yes comes on consent/state, from the voice's service alone (pai_msgs::ConsentState, seen.md):\n",
        "# The owner's yes comes on consent/state, from setup's settings program alone (pai_msgs::ConsentState, seen.md):\n",
    ),
    (
        "product/pai-setup-change@.service",
        "# follow them on consent/state, said by pai-voice (#11414). The",
        "# follow them on consent/state, said by pai-setup-settings.service. The",
    ),
    (
        "product/pai-setup-change@.service",
        "# which pai-voice says on consent/state (#11414); the privacy",
        "# which pai-setup-settings.service says on consent/state; the privacy",
    ),
    // The room's microphone opens by the gate's word, no longer by the voice's (contract 0.294).
    (
        "product/pai-ears.service",
        "After=sound.target local-fs.target pai-voice.service\n",
        "After=sound.target local-fs.target pai-gate.service\n",
    ),
    (
        "product/pai-ears.service",
        "Voice leases the microphones from it and Ears captures only under that lease.",
        "and Ears captures only while pai-gate says that the senses are open (gate/senses).",
    ),
    // The programs the lamp is deaf, blind or still without are never given up on, and expected by pai-health.
    (
        "product/pai-name.service",
        "StartLimitIntervalSec=600\nStartLimitBurst=5\n",
        "# Started again for as long as it takes (docs/keeper.md, \"Restart limits\"): nobody can call the lamp while it is gone.\nStartLimitIntervalSec=0\n",
    ),
    (
        "product/pai-expression.service",
        "StartLimitIntervalSec=600\nStartLimitBurst=5\n",
        "# Started again for as long as it takes (docs/keeper.md, \"Restart limits\"): no feeling shows while it is gone.\nStartLimitIntervalSec=0\n",
    ),
    (
        "product/pai-controls.service",
        "StartLimitIntervalSec=600\nStartLimitBurst=5\n",
        "# Started again for as long as it takes (docs/keeper.md, \"Restart limits\"): the slide can't be read while it is gone, so the gate stays shut.\nStartLimitIntervalSec=0\n",
    ),
    (
        "product/pai-ears.service",
        "StartLimitIntervalSec=600\nStartLimitBurst=5\n",
        "# Started again for as long as it takes (docs/keeper.md, \"Restart limits\"): nothing is heard while it is gone.\nStartLimitIntervalSec=0\n",
    ),
    (
        "product/pai-world.service",
        "StartLimitIntervalSec=600\nStartLimitBurst=5\n",
        "# Started again for as long as it takes (docs/keeper.md, \"Restart limits\"): nobody knows who is here while it is gone.\nStartLimitIntervalSec=0\n",
    ),
    (
        "product/pai-world.service",
        "RestartSec=10s\n",
        "RestartSec=2s\n",
    ),
    (
        "product/pai-health.service",
        " --expect air",
        " --expect air --expect gate --expect world --expect call --expect thought --expect act --expect attention --expect learn --expect posture --expect light --expect setup",
    ),
    // What started after the old voice starts after the program that speaks (#12964).
    (
        "product/pai-air.service",
        "After=local-fs.target pai-voice.service\n",
        "After=local-fs.target pai-speak.service\n",
    ),
    (
        "product/pai-body.service",
        "After=pai-voice.service\n",
        "After=pai-speak.service\n",
    ),
    (
        "product/pai-control.service",
        "After=local-fs.target network-online.target pai-voice.service pai-body.service pai-skills-manage.socket pai-apps-manage.socket\n",
        "After=local-fs.target network-online.target pai-speak.service pai-body.service pai-skills-manage.socket pai-apps-manage.socket\n",
    ),
    (
        "product/pai-expression.service",
        "After=pai-voice.service pai-body.service\n",
        "After=pai-speak.service pai-body.service\n",
    ),
    (
        "product/pai-eyes.service",
        "After=pai-voice.service pai-body.service\n",
        "After=pai-speak.service pai-body.service\n",
    ),
    (
        "product/pai-name.service",
        "After=pai-voice.service\n",
        "After=pai-speak.service\n",
    ),
    (
        "product/pai-seen.service",
        "After=local-fs.target network-online.target pai-voice.service\n",
        "After=local-fs.target network-online.target pai-speak.service\n",
    ),
    (
        "product/pai-skills.service",
        "After=local-fs.target pai-voice.service pai-body.service\n",
        "After=local-fs.target pai-speak.service pai-body.service\n",
    ),
    (
        "product/pai-world.service",
        "After=local-fs.target pai-voice.service\n",
        "After=local-fs.target pai-speak.service\n",
    ),
    // Nobody makes a print of a voice in the product (#12964).
    (
        "product/pai-services.service",
        concat!(
            "# Reads on (the header), and sends: a \"send\" needs a voice print, which pai-voice.service now makes for\n",
            "# the services alone (PAI_SAME_VOICE_MODEL, PAI_SAME_VOICE_FOR=services). Before it, on lamp-9adf on\n",
            "# 4 Nov, every send was refused for its voice (services.md).\n",
        ),
        concat!(
            "# Reads on (the header), and sends: a \"send\" needs to know its owner's voice (services.md). The old voice made a print of\n",
            "# it, for the services alone. Nobody does now, so every send is refused for its voice.\n",
        ),
    ),
    // The programs in the old voice's place (#12964).
    (
        "product/pai-health.service",
        " --expect voice",
        " --expect sound --expect hear --expect speak --expect stop",
    ),
    (
        "product/pai-eyes.service",
        "StartLimitIntervalSec=600\nStartLimitBurst=5\n",
        "# Started again for as long as it takes (docs/keeper.md, \"Restart limits\"): nobody is seen while they are gone.\nStartLimitIntervalSec=0\n",
    ),
    (
        "product/pai-schedule.service",
        "StartLimitIntervalSec=600\nStartLimitBurst=5\n",
        "# Started again for as long as it takes (docs/keeper.md, \"Restart limits\"): no reminder comes while it is gone.\nStartLimitIntervalSec=0\n",
    ),
    (
        "product/pai-cloud.service",
        "StartLimitIntervalSec=600\nStartLimitBurst=5\n",
        "# Started again for as long as it takes (docs/keeper.md, \"Restart limits\"): the app can't reach the lamp while it is gone.\nStartLimitIntervalSec=0\n",
    ),
    (
        "product/pai-health.service",
        "StartLimitIntervalSec=600\nStartLimitBurst=5\n",
        "# Started again for as long as it takes (docs/keeper.md, \"Restart limits\"): nobody says which part is down while it is gone.\nStartLimitIntervalSec=0\n",
    ),
    // That it sits is told in its own words, and it asks for no line (contract 0.325).
    (
        "product/pai-body.service",
        "once an hour; a seat says one line (#7281).\n",
        "once an hour (#7281).\n",
    ),
    // `pai-light` draws the ring now, and is shown the face's folder as it starts.
    (
        "product/pai-waking.service",
        "from power-on until the\n\
         # voice asks for the ring, the asleep face's warm glow opening up the ring like an eye; pale and slow if no\n\
         # voice has asked within 5 minutes. On in the product (#2848), after cold power-ons 3 of 3 on lamp-06c1 (#2847).\n",
        "from power-on until\n\
         # pai-light asks for the ring, the asleep face's warm glow opening up the ring like an eye; pale and slow if it\n\
         # hasn't asked within 5 minutes. On in the product (#2848), after cold power-ons 3 of 3 on lamp-06c1 (#2847).\n",
    ),
    (
        "product/pai-waking.service",
        "Description=lampOS: the waking face, the ring's light until the voice takes it\n",
        "Description=lampOS: the waking face, the ring's light until pai-light takes it\n",
    ),
    (
        "product/pai-waking.service",
        "Type=simple\n\
         # Root: the ring's device, as the voice opens it.\n",
        "# exec: it has started once its folder is there. pai-light starts right after it and is shown that folder only as it\n\
         # starts: without it, it could not ask for the ring, and the ring would stay with this face.\n\
         Type=exec\n\
         # Root: the ring's device is root's.\n",
    ),
    (
        "product/pai-waking.service",
        "# The release socket the voice asks on, /run/pai-waking/release.sock; gone when it ends.\n",
        "# The release socket pai-light asks on, /run/pai-waking/release.sock; gone when it ends.\n",
    ),
    // The camera's picture for programs opens by the gate's word (contract 0.294).
    (
        "product/pai-bridge.service",
        "#  (b) it honours the privacy slide as pai-control does: voice/privacy saying private, never heard, or its lease a second\n",
        "#  (b) it honours the privacy slide as pai-control does: gate/senses saying shut, never heard, or 1.5 s\n",
    ),
    (
        "product/pai-bridge.service",
        "#  (c) the lamp is not muted (voice/mute), whatever muted it, in place of the ring's mark since the PM's c7962976286,\n",
        "#  (c) the lamp is not muted (gate/muted), whatever muted it, in place of the ring's mark since the PM's c7962976286,\n",
    ),
    (
        "product/pai-bridge.service",
        "#  Both words are taken only from pai-voice.service, as the kernel names each message's sender.\n",
        "#  Both words are taken only from pai-gate.service, as the kernel names each message's sender.\n",
    ),
    // The arm calibrated from the app (#13226): done by the helper for changes, and no body while the arm may be in
    // somebody's hands.
    (
        "product/pai-setup-change@.service",
        "# answered first, then pai.target restarted (this instance is not part of it) or pai-setup\n\
         # shutdown started.\n",
        "# answered first, then pai.target restarted (this instance is not part of it) or pai-setup\n\
         # shutdown started.\n\
         # And the arm calibrated from the app (#13226, \"The arm calibrated from the app\"), minutes long: under\n\
         # lamp-update's lock pai-body stops, its own tool sets the zeros that read wrong, as the body's user, and\n\
         # pai-body starts again. While the arm may be in somebody's hands, /run/pai-setup-change/arm-loose holds\n\
         # pai-body.service back. By hand each step is said through pai-act.\n",
    ),
    (
        "product/pai-setup-change@.service",
        "ReadWritePaths=/etc /run/pai-bus -/var/lib/lampos-update -/var/lib/pai/consent -/var/lib/pai/light\n",
        "# The arm's calibration (#13226): the body's own lock on the servo port, and arm-loose.\n\
         ReadWritePaths=/etc /run/pai-bus -/var/lib/lampos-update -/var/lib/pai/consent -/var/lib/pai/light\n\
         ReadWritePaths=-/run/pai-locks -/run/pai-setup-change\n",
    ),
    (
        "product/pai-body.service",
        "ConditionPathExists=/var/lib/pai-setup/done\n",
        "ConditionPathExists=/var/lib/pai-setup/done\n\
         # Nor while its arm may be in somebody's hands: a calibration from the app was cut short (#13226,\n\
         # lampOS/docs/setup.md, \"The arm calibrated from the app\"). A lamp started anew has no such mark.\n\
         ConditionPathExists=!/run/pai-setup-change/arm-loose\n",
    ),
];

// `text` with each `(old, new)` made, each `old` found exactly once.
fn once(name: &str, text: &str, edits: &[(&str, &str)]) -> String {
    let mut text = text.to_owned();
    for (old, new) in edits {
        assert_eq!(text.matches(old).count(), 1, "{name}: {old:?}");
        text = text.replacen(old, new, 1);
    }
    text
}

fn difference(name: &str, actual: &[u8]) -> Option<String> {
    let stripped;
    let actual = match std::str::from_utf8(actual) {
        Ok(text) if name.ends_with("-ns") && text.matches(OLD_NAMES).count() == 1 => {
            stripped = text.replacen(OLD_NAMES, "", 1);
            stripped.as_bytes()
        }
        _ => actual,
    };
    if let Some(pinned) = added_digest(name) {
        assert!(
            !expected_files().contains_key(name),
            "{name}: added since 21233, yet a fixture has it"
        );
        let digest = pai_update::manifest::sha256_hex(actual);
        return (digest != pinned)
            .then(|| format!("{name}: expected reviewed bytes {pinned}, installed {digest}"));
    }
    let text = expected_files()
        .get(name)
        .unwrap_or_else(|| panic!("unexpected installed file {name}"));
    if let Some((original, installed)) = installed_digests(name) {
        use pai_update::manifest::sha256_hex;
        assert_eq!(
            sha256_hex(text.as_bytes()),
            original,
            "{name}: changed 21233 fixture"
        );
        let digest = sha256_hex(actual);
        return (digest != installed)
            .then(|| format!("{name}: expected reviewed bytes {installed}, installed {digest}"));
    }
    // Exact compatibility edits applied after the installed-name replay.
    let mut expected = match name {
        // #9961 (the Lead's rule): the old agent folder's name is one link to
        // the new folder, never a link to a socket that may not be there.
        "pai.conf" => {
            let old = "L+ /run/lampos-agent/agent.sock - - - - /run/pai-agent/agent.sock\n";
            assert!(text.contains(old), "{name}: old agent socket link missing");
            text.replacen(
                old,
                concat!(
                    "# The old name points at the new folder (#9961): never dangling, the socket shows through it only while it is on.\n",
                    "L+ /run/lampos-agent - - - - /run/pai-agent\n",
                ),
                1,
            )
        }
        "product/pai-app@.service" | "product/pai-app-net@.service" => text.replacen(
            "BindReadOnlyPaths=/run/pai-apps\n",
            concat!(
                "BindReadOnlyPaths=/run/pai-apps\n",
                "# Older installed helpers use the old variable or the fixed path directly.\n",
                "BindReadOnlyPaths=/run/pai-apps:/run/lampos-apps\n",
            ),
            1,
        ),
        // #11108 adds one file alias after the private control socket is restored.
        name if name.contains("-tasks-true-") && name.ends_with("-ns") => {
            let restore = "if [ -n \"$L\" ]; then mkdir -p \"${L%/*}\" && touch \"$L\" && mount --move \"$S/l\" \"$L\" && ro \"$L\" || fail \"$L not shown\"; fi\n";
            let alias = "if [ -n \"$L\" ]; then mkdir /run/lampos-control && ln -s \"$L\" /run/lampos-control/control.sock || fail \"legacy control socket\"; fi\n";
            assert!(text.contains(restore), "{name}: control socket restore missing");
            text.replacen(restore, &format!("{restore}{alias}"), 1)
        }
        // #11176 keeps the setup check and removes the opt-in file condition.
        "product/pai-bridge.service" => text
            .replacen(
                "# Connect SDK is the kit switch; the organiser CLI writes the same setting.\n",
                "# After setup the kit is on unless the owner disables it in the app or CLI.\n",
                1,
            )
            .replacen(
                "ConditionPathExists=/etc/systemd/system/pai-control.service.d/developer.conf\n",
                "",
                1,
            )
            .replacen("runs as lampos", "runs as pai", 2)
            .replacen(
                "InaccessiblePaths=-/etc/pai -/etc/wpa_supplicant -/run/credentials\n",
                concat!(
                    "# The updater still uses the old roots. The bridge runs from /opt/pai.\n",
                    "InaccessiblePaths=-/etc/lampOS -/opt/lampOS -/var/lib/lampOS -/var/lib/lampos-skills-state\n",
                    "InaccessiblePaths=-/etc/pai -/etc/wpa_supplicant -/run/credentials\n",
                ),
                1,
            )
            .replacen(
                "InaccessiblePaths=-/var/lib/pai-journal ",
                "InaccessiblePaths=-/var/lib/lamp-journal -/var/lib/pai-journal ",
                1,
            )
            // The camera's third condition is the mute, no longer the ring's mark.
            .replacen(
                concat!(
                    "so off reads, sends and asks nothing (feeds test\n",
                    "#      with_the_kit_off_no_frame_is_opened_or_sent_and_no_mark_asked_until_it_is_on);\n",
                ),
                concat!(
                    "so off reads and sends nothing (feeds test\n",
                    "#      with_the_kit_off_no_frame_is_opened_or_sent_until_it_is_on);\n",
                ),
                1,
            )
            .replacen(
                concat!(
                    "#  (b) it honours the not-private check as pai-control does: voice/privacy saying private, or its lease a second\n",
                    "#      old, reads and sends nothing and lets the ring's mark lapse; no lease ever is not private (feeds test\n",
                    "#      a_private_or_stale_lease_opens_and_sends_nothing_and_no_lease_is_not_private);\n",
                    "#  (c) the ring shows the camera in use while any client reads: light/mark (camera, bridge:camera) each second while\n",
                    "#      the feed runs, and a frame only within 1 s of the ring's light/mark_drawn for it, so a mark never drawn sends\n",
                    "#      nothing (feeds tests the_camera_mark_is_asked_each_second_while_subscribed_and_stops_after and\n",
                    "#      without_the_ring_s_word_nothing_is_opened_or_sent_and_with_it_frames_flow).\n",
                ),
                concat!(
                    "#  (b) it honours the privacy slide as pai-control does: voice/privacy saying private, never heard, or its lease a second\n",
                    "#      old, reads and sends nothing (feeds test an_unheard_closed_or_stale_slide_opens_and_sends_nothing);\n",
                    "#  (c) the lamp is not muted (voice/mute), whatever muted it, in place of the ring's mark since the PM's c7962976286,\n",
                    "#      item 4; no mute heard for 3 s is muted (feeds test\n",
                    "#      a_muted_lamp_opens_and_sends_nothing_whatever_muted_it_and_unmuted_frames_flow).\n",
                    "#  Both words are taken only from pai-voice.service, as the kernel names each message's sender.\n",
                ),
                1,
            ),
        // #11176 documents the new default.
        "product/pai-control.service" => text.replacen(
            concat!(
                "# installed and enabled on every lamp, and off unless the owner's developer setting in the app writes\n",
                "#   [Service]\n",
                "#   Environment=PAI_CONTROL=on\n",
                "# as a drop-in and restarts it. Off, the network door closes; product local sockets stay up.\n",
            ),
            concat!(
                "# After setup the LAN listener defaults on. The owner's Connect SDK choice or pai-setup kit off\n",
                "# closes it via the shared drop-in and restart. Local sockets stay up. Clients here still pair.\n",
            ),
            1,
        ),
        // #11176 documents the new default.
        "sdk-python/lampos/errors.py" => text.replacen(
            "    \"off\": \"Developer access is off on this lamp: the owner turns it on in the app. For `pose`, the lamp's NPU service is off (its LAMP_NPU switch).\",\n",
            "    \"off\": \"Check whether the owner disabled Connect SDK. For `pose`, check the lamp's NPU service.\",\n",
            1,
        ),
        // #9961 (tests-9674's checker): OpenClaw's gateway switch is
        // PAI_OPENCLAW_GATEWAY, with the old name kept on both sides for one
        // train, so either order of unit and wrapper finds its gateway.
        name if name.starts_with("skills-") && name.ends_with("/openclaw") => {
            let old = "A=${LAMP_OPENCLAW_GATEWAY-}\nunset LAMP_OPENCLAW_GATEWAY\n";
            assert!(text.contains(old), "{name}: old gateway switch missing");
            text.replacen(
                old,
                concat!(
                    "A=${PAI_OPENCLAW_GATEWAY-${LAMP_OPENCLAW_GATEWAY-}}\n",
                    "unset PAI_OPENCLAW_GATEWAY LAMP_OPENCLAW_GATEWAY\n",
                ),
                1,
            )
            .replace("LAMP_OPENCLAW_GATEWAY=on", "PAI_OPENCLAW_GATEWAY=on")
        }
        name if name.starts_with("skills-") && name.ends_with("/pai-openclaw-gateway.service") => {
            let renamed = text.replace("LAMP_OPENCLAW_GATEWAY=on", "PAI_OPENCLAW_GATEWAY=on");
            let set = " PAI_OPENCLAW_GATEWAY=on\n";
            assert_eq!(renamed.matches(set).count(), 1, "{name}: gateway switch");
            renamed.replacen(set, " PAI_OPENCLAW_GATEWAY=on LAMP_OPENCLAW_GATEWAY=on\n", 1)
        }
        // #10758 hands pai-cloud the reasoning agents' own model key, each file
        // with its blank fallback, after the fast brain's.
        "product/pai-cloud.service" => text.replacen(
            "LoadCredential=own_deepseek.checked:/etc/pai/voice/own/deepseek.checked\n",
            concat!(
                "LoadCredential=own_deepseek.checked:/etc/pai/voice/own/deepseek.checked\n",
                "# The reasoning agents' own model (#10758, docs/cloud.md), when the app set one: the same files from the keys\n",
                "# helper's /etc/pai/voice/agents (beside its own/, never in it), as own_agents_<file>, each with its blank fallback first. The fast brain's above.\n",
                "SetCredential=own_agents_openai_compatible.key:\\n\n",
                "LoadCredential=own_agents_openai_compatible.key:/etc/pai/voice/agents/openai_compatible.key\n",
                "SetCredential=own_agents_openai_compatible.url:\\n\n",
                "LoadCredential=own_agents_openai_compatible.url:/etc/pai/voice/agents/openai_compatible.url\n",
                "SetCredential=own_agents_openai_compatible.model:\\n\n",
                "LoadCredential=own_agents_openai_compatible.model:/etc/pai/voice/agents/openai_compatible.model\n",
                "SetCredential=own_agents_openai_compatible.checked:\\n\n",
                "LoadCredential=own_agents_openai_compatible.checked:/etc/pai/voice/agents/openai_compatible.checked\n",
                "SetCredential=own_agents_openrouter.key:\\n\n",
                "LoadCredential=own_agents_openrouter.key:/etc/pai/voice/agents/openrouter.key\n",
                "SetCredential=own_agents_openrouter.model:\\n\n",
                "LoadCredential=own_agents_openrouter.model:/etc/pai/voice/agents/openrouter.model\n",
                "SetCredential=own_agents_openrouter.checked:\\n\n",
                "LoadCredential=own_agents_openrouter.checked:/etc/pai/voice/agents/openrouter.checked\n",
                "SetCredential=own_agents_gemini.key:\\n\n",
                "LoadCredential=own_agents_gemini.key:/etc/pai/voice/agents/gemini.key\n",
                "SetCredential=own_agents_gemini.model:\\n\n",
                "LoadCredential=own_agents_gemini.model:/etc/pai/voice/agents/gemini.model\n",
                "SetCredential=own_agents_gemini.checked:\\n\n",
                "LoadCredential=own_agents_gemini.checked:/etc/pai/voice/agents/gemini.checked\n",
                "SetCredential=own_agents_anthropic.key:\\n\n",
                "LoadCredential=own_agents_anthropic.key:/etc/pai/voice/agents/anthropic.key\n",
                "SetCredential=own_agents_anthropic.model:\\n\n",
                "LoadCredential=own_agents_anthropic.model:/etc/pai/voice/agents/anthropic.model\n",
                "SetCredential=own_agents_anthropic.checked:\\n\n",
                "LoadCredential=own_agents_anthropic.checked:/etc/pai/voice/agents/anthropic.checked\n",
                "SetCredential=own_agents_deepseek.key:\\n\n",
                "LoadCredential=own_agents_deepseek.key:/etc/pai/voice/agents/deepseek.key\n",
                "SetCredential=own_agents_deepseek.url:\\n\n",
                "LoadCredential=own_agents_deepseek.url:/etc/pai/voice/agents/deepseek.url\n",
                "SetCredential=own_agents_deepseek.checked:\\n\n",
                "LoadCredential=own_agents_deepseek.checked:/etc/pai/voice/agents/deepseek.checked\n",
            ),
            1,
        )
        // #10758 part 2: then each task engine's own model, from its folder
        // under the agents', each file with its blank fallback.
        .replacen(
            "LoadCredential=own_agents_deepseek.checked:/etc/pai/voice/agents/deepseek.checked\n",
            &engine_credentials(),
            1,
        ),
        // #10758: the keys helper also writes the agents' folder beside its own.
        "product/pai-setup-keys@.service" => text.replacen(
            "ConfigurationDirectory=pai/voice/own\n",
            concat!(
                "ConfigurationDirectory=pai/voice/own\n",
                "# The reasoning agents' own model (#10758), beside the voice's folder, never in it.\n",
                "ConfigurationDirectory=pai/voice/agents\n",
            ),
            1,
        ),
        "product/pai-schedule.service" => {
            text.replacen("--zone ${PAI_ZONE}", "--zone environment", 1)
        }
        // The eyes' visits follow the owner's opt-in on seen/opt_in, deliberately
        // (docs/seen.md, "The opt-in on the bus"): pai-eyes no longer loads
        // pai-seen's visits file or passes `--visits`, and pai-seen no longer
        // keeps the file, nor the runtime folder that held only it. Each exact
        // edit is found once.
        "product/pai-eyes.service" => once(
            name,
            text,
            &[
                (
                    "# pai-seen reads the camera from camera/image (#10152). Its unit keeps\n\
                     # eyes-visits.env (`pai-seen visits`), which sets PAI_EYES_VISITS=--visits on:\n\
                     # humans/familiar, the level of the one at the lamp with no name, face or picture (PAI_BUS=on above; the first\n\
                     # builder's yes on #6543). \"-\": no file, no visits.\n\
                     Environment=PAI_EYES_VISITS=\n\
                     EnvironmentFile=-/run/pai-seen/eyes-visits.env\n",
                    "# Visits (humans/familiar, the level of the one at the lamp with no name, face or picture) are counted only while\n\
                     # pai-seen says on seen/opt_in that the owner's opt-in stands, taken from pai-seen.service alone (#10152; eyes.md).\n",
                ),
                (
                    " --photo-dir /run/pai-photos $PAI_EYES_VISITS\n",
                    " --photo-dir /run/pai-photos\n",
                ),
            ],
        ),
        "product/pai-seen.service" => once(
            name,
            text,
            &[
                (
                    "# After the voice (its say socket says the opt-in back), and before the eyes, so the visits file\n\
                     # below is there when the eyes start and read it.\n",
                    "# After the voice (its say socket says the opt-in back), and before the eyes, so seen/opt_in, whose yes the\n\
                     # eyes count visits by, is said as they start.\n",
                ),
                (
                    "# The eyes' visits file (eyes-visits.env, read by pai-eyes.service), kept at every start.\n\
                     ExecStartPre=/opt/pai/seen/current/pai-seen visits --folder /run/pai-seen\n",
                    "",
                ),
                (
                    "# besides the eyes that does.\n",
                    "# besides the eyes that does. Whether the opt-in stands is said on seen/opt_in (docs/seen.md), which the eyes\n\
                     # take from this unit alone; it replaced the eyes' visits file this unit kept, so it has no runtime folder.\n",
                ),
                (
                    "# Its own state, private and writable (the said-back record), and the eyes' visits file, kept\n\
                     # across its own stop and restart.\n\
                     StateDirectory=pai-seen\n\
                     StateDirectoryMode=0700\n\
                     RuntimeDirectory=pai-seen\n\
                     RuntimeDirectoryMode=0700\n\
                     RuntimeDirectoryPreserve=yes\n",
                    "# Its own state, private and writable (the said-back record).\n\
                     StateDirectory=pai-seen\n\
                     StateDirectoryMode=0700\n",
                ),
            ],
        ),
        _ => text.clone(),
    };
    // #10797 deliberately turns the eyes' gaze on in the product: pai-eyes and
    // pai-npu add `,gaze` to PAI_EYES_NPU, each with its comment. Keep the
    // original fixtures and allow only this exact change.
    let gaze = match name {
        "product/pai-eyes.service" => Some(
            "# `,gaze`: the largest face's gaze from its mesh and the NPU's gaze model, said as `looking` on\n\
             # humans/faces/tracked (docs/eyes.md, \"Whether a face looks at the lamp\"); the mesh alone until the model is fetched.\n",
        ),
        "product/pai-npu.service" => Some(
            "# `,gaze`: the gaze model (ETH-XGaze ResNet-18), from the Store's gaze/ folder: whether a face looks at the lamp.\n",
        ),
        _ => None,
    };
    if let Some(comment) = gaze {
        expected = expected.replacen(
            "Environment=PAI_EYES_NPU=on,mesh,print,asd\n",
            &format!("{comment}Environment=PAI_EYES_NPU=on,mesh,print,asd,gaze\n"),
            1,
        );
    }
    // #10790 deliberately turns the expression model on in the product: pai-eyes
    // and pai-npu add `,expression` to PAI_EYES_NPU after `,gaze`, each with its
    // comment after the gaze's. Keep the original fixtures and allow only this
    // exact change.
    let expression = match name {
        "product/pai-eyes.service" => Some(
            "# `,expression`: the seems read asks the expression model for the near face's mood, Blendshape V2 alone without its\n\
             # answer (#1671; the owner approved AffectNet-trained mood models on 15 Dec, as relayed on #10529: https://github.com/autonomous-ai/physical-ai/issues/10529#issuecomment-7726443908).\n",
        ),
        "product/pai-npu.service" => Some(
            "# `,expression`: the expression read's model, from the Store's expression/ folder (#1671); until the Store has it, the\n\
             # op is refused `unavailable` and the eyes' seems read is Blendshape V2's alone.\n",
        ),
        _ => None,
    };
    if let Some(comment) = expression {
        expected = expected.replacen(
            "Environment=PAI_EYES_NPU=on,mesh,print,asd,gaze\n",
            &format!("{comment}Environment=PAI_EYES_NPU=on,mesh,print,asd,gaze,expression\n"),
            1,
        );
    }
    // #10814 deliberately turns the activity read on in the product: pai-eyes
    // and pai-npu add `,activity` to PAI_EYES_NPU after `,expression`, each with
    // its comment after the expression's. Keep the original fixtures and allow
    // only this exact change.
    let activity = match name {
        "product/pai-eyes.service" => Some(
            "# `,activity`: with the seen-activity yes and a face in view, the look's picture every 5.25 s to Perception Encoder Core B16 on the NPU,\n\
             # for what the person at the desk is doing on humans/doing_now, which stays on the lamp; no answer, no read (#10529).\n",
        ),
        "product/pai-npu.service" => Some(
            "# `,activity`: the activity read's model (Perception Encoder Core B16's image tower), from the Store's activity/ folder (#10529);\n\
             # until the Store has it, the op is refused `unavailable` and the eyes make no activity read.\n",
        ),
        _ => None,
    };
    if let Some(comment) = activity {
        expected = expected.replacen(
            "Environment=PAI_EYES_NPU=on,mesh,print,asd,gaze,expression\n",
            &format!(
                "{comment}Environment=PAI_EYES_NPU=on,mesh,print,asd,gaze,expression,activity\n"
            ),
            1,
        );
    }
    // #10758 part 2: Codex's, Claude Code's and OpenClaw's namespaces read
    // their engine's own forwarder token first, Hermes's shared one as
    // before when it is missing or empty. Only the token line changes.
    let engine = name.rsplit_once('/').and_then(|(_, leaf)| match leaf {
        "codex-ns" => Some("codex"),
        "claude-ns" => Some("claude"),
        "openclaw" => Some("openclaw"),
        _ => None,
    });
    if let Some(engine) = engine {
        let read = "T=$(cat /var/lib/pai-cloud/hermes-token 2>/dev/null) && [ -n \"$T\" ] || ";
        assert_eq!(expected.matches(read).count(), 1, "{name}: the token line");
        expected = expected.replacen(
            read,
            &format!(
                "T=$(cat /var/lib/pai-cloud/engine-token-{engine} 2>/dev/null) && [ -n \"$T\" ] || {read}"
            ),
            1,
        );
    }
    for (unit, from, to) in CHANGED {
        if name == *unit {
            assert_eq!(
                expected.matches(from).count(),
                1,
                "{name}: a reviewed edit's 21233 text"
            );
            expected = expected.replacen(from, to, 1);
        }
    }
    // #12831: the pictures the tools of the lamp's agent give it stay in
    // memory. The folder is made at boot, the gateway's unit mounts a memory
    // disk there and its script shows it in place of Hermes's own folder.
    let (before, added, after) = match name.rsplit('/').next() {
        Some("pai.conf") => (
            "",
            concat!(
                "# The pictures the tools of the lamp's agent give it (docs/install.md, \"Hermes on the lamp\"): the gateway's unit mounts\n",
                "# a memory disk of its own here. Made at boot, so it is there before pai-bridge, which hides it (\"-\" skips a folder\n",
                "# that is missing), and pai-tasks sees the pictures without that disk too. tmpfs, so none outlives a reboot.\n",
                "d /run/pai-hermes-pictures 0700 pai pai -\n",
            ),
            "# The eyes' runtime folder (pai-eyes.service:",
        ),
        Some("pai-hermes-gateway.service") => (
            "",
            concat!(
                "# The pictures its tools give it: a memory disk of their own, bounded, which hermes-gateway-ns shows it in place of its\n",
                "# folder on the disk. Kept past a stop: pai-tasks deletes each work's there. Without it (-) the gateway makes its own.\n",
                "ExecStartPre=-+/bin/sh -c 'I=/run/pai-hermes-pictures; findmnt -n -M \"$$I\" >/dev/null || { mkdir -p \"$$I\" && mount -t tmpfs -o size=64m,mode=0700,uid=$$(id -u pai),gid=$$(id -g pai),nosuid,nodev,noexec none \"$$I\"; }'\n",
            ),
            "ExecStartPre=/bin/sh -c 'K=/var/lib/pai-hermes-gateway/api-key;",
        ),
        Some("hermes-gateway-ns") => (
            "mount --bind \"$H\" \"$S/h\" || fail \"no $H\"\n",
            concat!(
                "# The pictures its tools give it, in memory: on the unit's own memory disk (pai-tasks deletes a work's there), or\n",
                "# on one only the gateway sees. What an earlier build left on the disk goes; a link there is not followed.\n",
                "[ ! -L /tmp/.lampos-ns/h/.hermes ] && rm -rf /tmp/.lampos-ns/h/.hermes/image_cache || fail \"its old pictures not deleted\"\n",
                "J=/tmp/.lampos-ns/h/.hermes/image_cache\n",
                "mkdir -p \"$J\" || fail \"no folder for its pictures\"\n",
                "if [ -d /run/pai-hermes-pictures ] && [ -w /run/pai-hermes-pictures ]; then mount --bind /run/pai-hermes-pictures \"$J\"; else echo \"hermes-gateway-ns: no /run/pai-hermes-pictures: the pictures its tools give it stay in memory until it stops, whatever is forgotten\" >&2; mount -t tmpfs -o size=64m,mode=0700,nosuid,nodev,noexec none \"$J\"; fi || fail \"its pictures not in memory\"\n",
                "unset J\n",
            ),
            "",
        ),
        _ => ("", "", ""),
    };
    if !added.is_empty() {
        let was = format!("{before}{after}");
        expected = once(
            name,
            &expected,
            &[(&was, &format!("{before}{added}{after}"))],
        );
    }
    // The consent topic deliberately moves pai-seen's and pai-eyes' yes onto
    // `consent/state`: pai-seen's unit drops `--opt-in-folder` and both units'
    // comments say where the yes comes from. Keep the original fixtures and allow
    // only these exact changes.
    if name == "product/pai-seen.service" {
        expected = expected
            .replacen(
                "# The owner's yes, /var/lib/pai/consent/seen-activity.json, only read here, as a member of lampos\n\
                 # (the folder is root:lampos 0750, the file 0640 root:lampos, written by the voice and the app's root\n\
                 # path; any forget removes it). pai-seen never writes the consent folder: under ProtectSystem=strict\n\
                 # it can't. Its \"said once\" record goes in its own state folder below.\n",
                "# The owner's yes comes on consent/state, from the voice's service alone (pai_msgs::ConsentState, seen.md):\n\
                 # pai-seen neither reads nor writes /var/lib/pai/consent, the voice's and root's helper's own store\n\
                 # (under ProtectSystem=strict it can't write it). Its \"said once\" record goes in its own state folder below.\n",
                1,
            )
            .replacen(
                " --opt-in-folder /var/lib/pai/consent --state-folder",
                " --state-folder",
                1,
            );
    }
    if name == "product/pai-eyes.service" {
        expected = expected.replacen(
            "# lamp's kept yes, for everyone it sees, in /var/lib/pai/consent/face-expressions.json (privacy-switch.md). The mesh\n",
            "# lamp's yes, for everyone it sees, on consent/state, taken from the voice's service alone (privacy-switch.md). The mesh\n",
            1,
        );
    }
    // Root's helper no longer restarts pai-ears after the app's room sounds
    // yes: its unit's two comments say so, exactly.
    if name == "product/pai-setup-change@.service" {
        expected = once(
            name,
            &expected,
            &[
                (
                    "# holding the same lock. The owner's two yeses from the app (#5500): written or removed, and after a\n\
                     # new room sounds yes pai-ears restarted once no update is at work. The app's restart and shutdown too (#2193, #3697):\n",
                    "# holding the same lock. The owner's two yeses from the app (#5500): written or removed; nothing restarts, the parts\n\
                     # follow them on consent/state, said by pai-voice (#11414). The app's restart and shutdown too (#2193, #3697):\n",
                ),
                (
                    "# and after a new room sounds yes pai-ears' try-restart under the same lock; the privacy light's look\n",
                    "# which pai-voice says on consent/state (#11414); the privacy light's look\n",
                ),
                // A new language or voice restarts nothing (#12831).
                (
                    "# after a new language (#4473) restarts pai-voice once it rests between turns (5 s, at most 45 s),\n\
                     # holding the same lock. The owner's two yeses from the app (#5500): written or removed; nothing restarts, the parts\n",
                    "# after new character words (#5394) restarts pai-voice once it rests between turns (5 s, at most 45 s),\n\
                     # holding the same lock; a new language or voice restarts nothing, pai-voice takes it at the next line. The owner's two yeses from the app (#5500): written or removed; nothing restarts, the parts\n",
                ),
            ],
        );
    }
    // And each reader of a yes is kept out of the consent folder, which it
    // no longer reads: one line after a hide the unit had.
    let hidden = "# The consent folder is the voice's and root's helper's own: this part takes its yes on consent/state (#11414).\n\
                  InaccessiblePaths=-/var/lib/pai/consent\n";
    let after = [
        ("pai-eyes.service", "InaccessiblePaths=-/run/pai-apps\n"),
        (
            "pai-ears.service",
            "InaccessiblePaths=-/run/pai-eyes-image\n",
        ),
        (
            "pai-seen.service",
            "InaccessiblePaths=-/run/pai-eyes -%S/pai-eyes -/run/pai-eyes-kept -/run/pai-photos -/var/lib/pai-control\n",
        ),
        (
            "pai-skills.service",
            "InaccessiblePaths=-/run/pai-eyes-image\n",
        ),
    ];
    if let Some((_, line)) = after
        .iter()
        .find(|(unit, _)| name.strip_prefix("product/") == Some(*unit))
    {
        assert_eq!(expected.matches(line).count(), 1, "{name}: {line}");
        expected = expected.replacen(line, &format!("{line}{hidden}"), 1);
    }
    for (_, from, to) in EDITED.iter().filter(|(edited, ..)| *edited == name) {
        assert_eq!(expected.matches(from).count(), 1, "{name}: {from:?}");
        expected = expected.replacen(from, to, 1);
    }
    let expected = expected.into_bytes();
    (actual != expected).then(|| {
        let offset = actual
            .iter()
            .zip(&expected)
            .position(|(a, b)| a != b)
            .unwrap_or(actual.len().min(expected.len()));
        format!(
            "{name} differs from build 21233 at byte {offset}, check the installed bytes before changing the fixture"
        )
    })
}

fn compare(name: &str, actual: &[u8]) {
    if let Some(message) = difference(name, actual) {
        panic!("{message}");
    }
}

#[test]
fn the_installer_and_generated_scripts_keep_their_shipped_bytes() {
    // Both original updater slices survive alongside the renamed product ones.
    // Brain v3's six new parts on `first/brain-v3` (`added_digest`), and
    // `pai-addons.service` and `pai-policy.service` gone (#11935, #11999).
    // #10709's A41: `pai-setup-language.service` (`added_digest`).
    // `pai-mood.service` retired (#12577). `pai-mind`, `pai-thought` and
    // `pai-call` in the product by ruling 1 of 23 Dec 2026 (`added_digest`).
    // `pai-search` (#12578). `pai-call` retired: it runs inside `pai-mind`. The unit of one act and
    // its socket (contract 0.197).
    // What a new lamp has met (contract 0.212).
    // The settings program of setup.
    // `pai-peek` retired (#12964).
    // Retire the hourly records timer and its worker.
    assert_eq!(install::PRODUCT.len(), 77);
    let mut errors = Vec::new();
    generated(|name, actual| {
        if let Some(message) = difference(name, actual) {
            errors.push(message);
        }
    });
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn the_published_units_and_installed_skills_keep_their_shipped_bytes() {
    let out = tempfile::tempdir().unwrap();
    fs::write(out.path().join("lamp-update"), "update").unwrap();
    let os = Path::new("../..");
    let build = pai_update::publish::make(
        out.path(),
        &os.join("deploy"),
        &os.join("../skills"),
        "lamp-voice",
        7,
        &"c".repeat(40),
        "https://channel.test/build-7/",
        None,
        Vec::new(),
    )
    .unwrap();
    for unit in &build.units {
        compare(
            &format!("{}/{}", unit.lamp, unit.on_lamp()),
            &fs::read(out.path().join(unit.file_name())).unwrap(),
        );
    }
    // With Brain v3's six new parts on `first/brain-v3` (`added_digest`),
    // and `pai-addons.service` and `pai-policy.service` gone (#11935, #11999),
    // and the owner's language one-shot
    // (`pai-setup-language.service`, #10709's A41). `pai-mood.service` retired
    // (#12577). `pai-mind`, `pai-thought` and `pai-call` in the product by
    // ruling 1 of 23 Dec 2026 (`added_digest`). `pai-search` (#12578).
    // `pai-call` retired: it runs inside `pai-mind`. The unit of one act and its socket (contract 0.197).
    // What a new lamp has met (contract 0.212).
    // The settings program of setup. `pai-peek` retired (#12964).
    // The hourly pai-records timer and service leave with the old voice.
    assert_eq!(build.units.len(), 65);
    compare(
        "lamp-product-skills",
        &fs::read(out.path().join(pai_update::product_skills::BUNDLE)).unwrap(),
    );
}

#[test]
fn the_staged_python_tree_keeps_its_paths_and_bytes() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("usr/local/lib/lampos/sdk-python");
    fs::create_dir_all(dir.parent().unwrap()).unwrap();
    sdk_tree::write(root.path()).unwrap();
    assert!(sdk_tree::present(root.path()));
    // `pai/`, the package the agents' tools run from (#12831), is written from the repository's own
    // `sdk/python/src/pai`, and no release had it here: there is nothing of it to keep.
    let (pai, kept): (Vec<_>, Vec<_>) =
        (sdk_tree::FILES.iter()).partition(|(name, _)| name.starts_with("pai/"));
    assert!(pai.iter().any(|(name, _)| *name == "pai/agent_tools.py"));
    for (name, bytes) in pai {
        assert_eq!(fs::read(dir.join(name)).unwrap(), *bytes, "{name}");
    }
    assert_eq!(kept.len(), 69);
    for (name, _) in kept {
        compare(
            &format!("sdk-python/{name}"),
            &fs::read(dir.join(name)).unwrap(),
        );
    }
}

/// The lines #10758 part 2 adds to pai-cloud's unit after the agents'
/// last: each engine's model files, each with its blank fallback first.
fn engine_credentials() -> String {
    let files = [
        "openai_compatible.key",
        "openai_compatible.url",
        "openai_compatible.model",
        "openai_compatible.checked",
        "openrouter.key",
        "openrouter.model",
        "openrouter.checked",
        "gemini.key",
        "gemini.model",
        "gemini.checked",
        "anthropic.key",
        "anthropic.model",
        "anthropic.checked",
        "deepseek.key",
        "deepseek.url",
        "deepseek.checked",
    ];
    let mut lines = String::from(concat!(
        "LoadCredential=own_agents_deepseek.checked:/etc/pai/voice/agents/deepseek.checked\n",
        "# Each task engine's own model (#10758 part 2, docs/cloud.md), when the app set one: the same files from the keys\n",
        "# helper's /etc/pai/voice/agents/<engine>, as own_engine_<engine>_<file>, each with its blank fallback first. One line per file,\n",
        "# not one directory credential: systemd 252 fails the start on a missing LoadCredential= directory, and an engine's folder\n",
        "# exists only once the helper kept a key there; a per-file blank fallback keeps pai-cloud starting either way.\n",
    ));
    for engine in ["codex", "claude", "openclaw", "gemini", "opencode", "grok"] {
        for file in files {
            lines.push_str(&format!(
                "SetCredential=own_engine_{engine}_{file}:\\n\nLoadCredential=own_engine_{engine}_{file}:/etc/pai/voice/agents/{engine}/{file}\n"
            ));
        }
    }
    lines
}
