use super::*;
use crate::provider_worker::SetupCapture;

struct WalkSwitch;
impl WalkSwitch {
    fn on() -> Self {
        crate::onboarding::walk_v2::set_on_for_test(true);
        Self
    }
}
impl Drop for WalkSwitch {
    fn drop(&mut self) {
        crate::onboarding::walk_v2::set_on_for_test(false);
        crate::onboarding::walk_v2::set_state(None);
        crate::onboarding::set_under_way(false);
    }
}

fn captured(request: u64, sequence: u64) -> ProviderInput {
    ProviderInput::Audio {
        request,
        privacy_generation: 1,
        sequence,
        read_completed_at_us: 1_000_000 + sequence * 10_000,
        samples: vec![1; pai_audio::CAPTURE_SAMPLES],
    }
}
fn proof(request: u64) -> ProviderInput {
    ProviderInput::SetupInput {
        request,
        privacy_generation: 1,
        camera_generation: 1,
        capture: SetupCapture {
            first_read_us: 1_010_000,
            last_read_us: 1_020_000,
        },
    }
}
async fn person_words(engine: &mut Engine) -> Vec<(u64, SetupCapture, String)> {
    let mut words = Vec::new();
    loop {
        match tokio::time::timeout(Duration::from_secs(2), engine.next())
            .await
            .unwrap()
        {
            ProviderOutput::PersonTranscript {
                request,
                privacy_generation,
                capture,
                text,
            } => {
                assert_eq!(privacy_generation, 1);
                words.push((request, capture, text));
            }
            ProviderOutput::TurnComplete { .. } => return words,
            ProviderOutput::TurnFailed { .. } => panic!("scripted input failed"),
            _ => {}
        }
    }
}

#[tokio::test]
async fn setup_words_have_the_original_capture_join_only_after_input_checks() {
    let _switch = WalkSwitch::on();
    for mode in 0..8 {
        let script = Arc::new(Script {
            heard: Mutex::new([Ok("Hey Lamp, try again.".to_owned())].into()),
            chats: Mutex::new([vec![text("Okay."), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (mut engine, _) = scripted(script);
        engine.privacy((true, 1, true, 1));
        let mut begin = start(1);
        if mode == 3
            && let ProviderInput::Start {
                over_the_lamps_voice,
                ..
            } = &mut begin
        {
            *over_the_lamps_voice = true;
        }
        engine.submit(begin);
        engine.submit(captured(1, 1));
        engine.submit(captured(1, 2));
        if mode == 4 {
            engine
                .turn
                .as_ref()
                .unwrap()
                .audio
                .as_ref()
                .unwrap()
                .try_send(LinePart::Sound(vec![1; 160], false, 0))
                .unwrap();
        }
        if mode != 1 {
            let mut marker = proof(1);
            if mode == 2
                && let ProviderInput::SetupInput { capture, .. } = &mut marker
            {
                capture.first_read_us -= 1;
            }
            if mode == 6
                && let ProviderInput::SetupInput {
                    camera_generation, ..
                } = &mut marker
            {
                *camera_generation = 2;
            }
            engine.submit(marker);
        }
        engine.submit(end(1));
        if mode == 5 {
            engine.privacy((true, 1, false, 2));
            engine.privacy((true, 1, true, 3));
        }
        if mode == 7 {
            engine.privacy((false, 2, true, 1));
            engine.privacy((true, 3, true, 1));
        }
        let words = person_words(&mut engine).await;
        assert_eq!(words.len(), usize::from(mode == 0), "mode {mode}");
        if mode == 0 {
            assert_eq!(words[0].0, 1);
            assert_eq!(words[0].2, "Hey Lamp, try again.");
        }
    }
}

#[tokio::test]
async fn a_new_turn_or_privacy_change_revokes_setup_posting_authority() {
    let _switch = WalkSwitch::on();
    let (mut engine, _) = scripted(Arc::new(Script::default()));
    engine.privacy((true, 1, true, 1));
    engine.submit(start(1));
    engine.submit(captured(1, 1));
    engine.submit(captured(1, 2));
    engine.submit(proof(1));
    let turn = SpokenTurn {
        request: 1,
        session: 1,
        privacy_generation: 1,
        captured: true,
        setup_words: Some(setup_words_digest("start setup")),
        enrollment_generation: crate::remember_speaker::generation(),
    };
    assert!(setup_authorized(&engine.shared, turn));
    assert_ne!(
        turn.setup_words,
        Some(setup_words_digest("old words start setup"))
    );
    engine.privacy((true, 1, false, 2));
    engine.privacy((true, 1, true, 3));
    assert!(!setup_authorized(&engine.shared, turn));
    engine.submit(start(2));
    assert!(!setup_authorized(&engine.shared, turn));
    assert!(engine.shared.setup_authority.lock().unwrap().is_none());
}

#[tokio::test]
async fn setup_input_marker_has_no_authority_with_walk_v2_off() {
    crate::onboarding::walk_v2::set_on_for_test(false);
    let script = Arc::new(Script {
        heard: Mutex::new([Ok("Hey Lamp, try again.".to_owned())].into()),
        chats: Mutex::new([vec![text("Okay."), Ok(ChatEvent::Done)]].into()),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script);
    engine.privacy((true, 1, true, 1));
    engine.submit(start(1));
    engine.submit(captured(1, 1));
    engine.submit(captured(1, 2));
    engine.submit(proof(1));
    assert!(engine.shared.setup_authority.lock().unwrap().is_none());
    engine.submit(end(1));
    assert!(person_words(&mut engine).await.is_empty());
}

#[test]
fn correlated_setup_output_is_retired_with_its_own_input_request() {
    let output = ProviderOutput::PersonTranscript {
        request: 7,
        privacy_generation: 2,
        capture: SetupCapture {
            first_read_us: 10,
            last_read_us: 20,
        },
        text: "retry".to_owned(),
    };
    assert_eq!(output_request(&output), Some(7));
    let decoded: ProviderOutput =
        serde_json::from_str(&serde_json::to_string(&output).unwrap()).unwrap();
    assert!(matches!(
        decoded,
        ProviderOutput::PersonTranscript { request: 7, .. }
    ));
}

#[tokio::test(start_paused = true)]
async fn walk_try_echo_is_asked_only_with_person_words() {
    use crate::memory_scope::FaceCache;
    use crate::onboarding::{self, Step, walk_v2};
    let _one = crate::provider_worker::tests::one_thread();
    let kept_thread = std::mem::take(&mut *crate::thread::THREAD.lock().unwrap());
    let _switch = WalkSwitch::on();
    let face = std::env::temp_dir().join(format!("walk-echo-face-{}", std::process::id()));
    // Exact named tail: yes_echo holds even a named line while a yes waits.
    // Ordinary judge intentionally exempts "Hey Lamp" by name; do not
    // mislabel that existing admission as a Held fixture.
    for (note, words, waits, admits_owner, asks) in [
        (
            walk_v2::TRY_FIRST,
            "Hey Lamp, turn blue.",
            true,
            true,
            false,
        ),
        (
            walk_v2::TRY_REMIND,
            "Hey Lamp, turn blue.",
            true,
            true,
            false,
        ),
        (walk_v2::TRY_REMIND, "Lamp, turn blue.", true, true, false),
        (walk_v2::TRY_FIRST, "Hang on. Turn blue.", false, true, true),
        (
            walk_v2::TRY_REMIND,
            "Hang on. Turn blue.",
            false,
            false,
            true,
        ),
        (
            walk_v2::TRY_REMIND,
            "Hang on. Turn blue.",
            false,
            true,
            true,
        ),
    ] {
        // Each engine starts a new fixture, but the conversation is process-wide.
        // line_of keeps the first words for request 2; neither another test nor
        // an earlier row may supply this row's completion evidence.
        *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
        crate::skill_write_yes::clear_for_test();
        onboarding::set_under_way(true);
        walk_v2::set_state(Some(walk_v2::StateLines {
            step: Step::TrySkill.name().into(),
            walk_id: Some(71),
            evidence_generation: 9,
            ..Default::default()
        }));
        let prompt = onboarding::fixed_words(note).unwrap();
        let judged_line = own_echo::Line {
            request: 2,
            heard: words,
            began_us: 1_010_000,
            over_the_lamps_voice: false,
            called: false,
            cut_it: false,
        };
        let said = own_echo::Said {
            request: 1,
            words: prompt,
            until_us: 1_000_000,
            read_back: false,
        };
        if waits {
            assert!(own_echo::yes_echo(&judged_line, Some(&said)).is_some());
            crate::skill_write_yes::wait_for_yes(
                crate::skill_write_yes::Asks {
                    skill: "echo-fixture".into(),
                    sha256: "ab".repeat(32),
                    writes: Vec::new(),
                    say_back: prompt.into(),
                    grants: None,
                    code: true,
                    remove: false,
                },
                1,
                Instant::now(),
            );
        } else {
            assert!(matches!(
                own_echo::judge(&judged_line, Some(&said)),
                own_echo::Echo::Stripped(ref kept, _) if kept == "Hang on."
            ));
        }
        let script = Arc::new(Script {
            heard: Mutex::new([Ok(words.to_owned())].into()),
            chats: Mutex::new([vec![text("Blue, as asked."), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let cache = Arc::new(FaceCache::default());
        let name = if admits_owner {
            "echo-fixture-owner"
        } else {
            "echo-fixture-other"
        };
        let known = pai_msgs::required_face::KnownObservation {
            person: pai_msgs::required_face::PersonId::new(&crate::remember::person_id(name))
                .unwrap(),
            display_name: None,
            clock_id: pai_bus::kernel_boot_id().unwrap().into(),
            camera_boot: pai_turn_owner::BootId::new([91; 16]).unwrap(),
            camera_epoch: 1,
            capture: pai_msgs::required_face::Capture {
                sequence: 1,
                at_us: pai_ipc::monotonic_us(),
            },
        };
        crate::eyes_known::v2(&face, Some(known));
        let (engine, _) = scripted(script.clone());
        let mut engine = engine.holding_own_echo(true).with_memory_scope(
            pai_turn_owner::BootId::new([91; 16]).unwrap(),
            cache.clone(),
        );
        engine.memory_camera(true, 1);
        cache.replace(
            cache.begin_refresh(),
            Some(
                crate::known_faces::FaceObservation::read(&face).expect("fresh typed face fixture"),
            ),
        );
        *engine.shared.lamp_said.lock().unwrap() = (1, prompt.into());
        engine
            .shared
            .said_until_us
            .store(1_000_000, Ordering::Relaxed);
        engine.submit(start(2));
        engine.submit(captured(2, 1));
        engine.submit(captured(2, 2));
        engine.submit(end(2));
        let out = turn(&mut engine).await;
        let asked = script.asked.lock().unwrap();
        assert_eq!(!asked.is_empty(), asks, "{words}: {out:?}");
        if asks {
            assert_eq!(asked[0].last(), Some(&Message::user(words)));
        }
        crate::skill_write_yes::clear_for_test();
    }
    crate::eyes_known::v2(&face, None);
    *crate::thread::THREAD.lock().unwrap() = kept_thread;
}
