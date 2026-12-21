//! A short sound let through in a quiet room (`PAI_SHORT_SOUNDS=quiet-room`)
//! and checked (`quiet-room-checked`, #800), through the worker's own loop
//! against the scripted service: the request's sound is ended marked as a
//! sound, the service writes down what it heard, and the model answers.
use super::*;

fn quiet() -> (crate::room_told::Room, bool) {
    (crate::room_told::Room::Quiet, false)
}

fn checked(on: bool) -> Options {
    Options {
        reporting: Reporting::Typed,
        holding_answer: false,
        tools: crate::tools::Settings::default(),
        attention: Some(quiet),
        sounds_checked: on,
        name_in_passing_ignored: false,
        cut_in_told: false,
        scoped_session: false,
        policy_holds: None,
        follows_run: false,
        wait_for_room: false,
        staff_note: false,
        desk_noticing: None,
        spoken_to: false,
        voices: None,
        catalog: None,
    }
}

fn heard(text: &str) -> serde_json::Value {
    json!({"serverContent":{"inputTranscription":{"text":text}}})
}

/// A request whose sound the coordinator ended as a sound let through,
/// heard as `text`, and answered by the model: whether the answer's sound
/// came out of the worker.
async fn answered(options: Options, text: &str) -> bool {
    let mut rig = LiveRig::start_with(quick_policy(), options);
    let mut dial = rig.ready().await;
    let played = sound_answered(&mut rig, &mut dial, text).await;
    rig.stop().await;
    played
}

/// In `rig`, a request whose sound the coordinator ended as a sound let
/// through, heard as `text`: whether its answer's sound came out.
async fn sound_answered(rig: &mut LiveRig, dial: &mut Dial, text: &str) -> bool {
    let request = rig.speak(dial, false, false).await;
    let owner = rig.snapshot.owner().unwrap();
    rig.owner.input_ended(real_time(), owner).unwrap();
    rig.publish();
    rig.parent
        .data
        .send(ProviderInput::End {
            request,
            privacy_generation: rig.snapshot.microphone_generation(),
            sound: true,
            cut_in: false,
        })
        .unwrap();
    let ended = rig.service_message(dial).await;
    assert!(
        ended["realtimeInput"].get("activityEnd").is_some(),
        "{ended}"
    );
    dial.service.send(heard(text)).await;
    assert!(matches!(
        rig.output().await,
        ProviderOutput::Transcript { request: None, .. }
    ));
    dial.service.send(provider_audio(9, 480)).await;
    dial.service.send(idle_complete()).await;
    let first = rig.output().await;
    let played = matches!(first, ProviderOutput::Audio { request: got, .. } if got == request);
    if !played {
        assert!(
            matches!(first, ProviderOutput::TurnComplete { request: done, .. } if done == request),
            "{first:?}"
        );
    }
    played
}

/// On lamp-52e6 on 2026-10-15 at 13:03 a room sound of 0.7 s, let through
/// in a quiet room, was heard as "¿Qué?" and answered. Checked, it is not;
/// a short word said to the lamp still is; and without the switch both are
/// answered, as before.
#[tokio::test]
async fn a_sound_heard_as_another_language_is_held_and_a_short_word_is_answered() {
    assert!(!answered(checked(true), "¿Qué?").await);
    assert!(answered(checked(true), "Yes.").await);
    assert!(answered(checked(false), "¿Qué?").await);
}

/// The worker reads `--sounds-checked` where the coordinator puts it, after
/// the first-output file and before the camera; and the second voice's
/// worker, which takes the same flags, takes it too, rather than refusing
/// it as unknown and leaving the lamp without its second voice, and checks
/// sounds with it (`second_provider`'s own test holds the answer).
#[test]
fn both_workers_take_the_flag_that_checks_sounds() {
    let dir = std::path::Path::new("/run/pai-voice");
    let flags = |list: &[&str]| {
        list.iter()
            .map(|flag| (*flag).to_owned())
            .collect::<Vec<_>>()
    };
    let checked = flags(&[
        "--attention",
        crate::first_output::FLAG,
        "/run/pai-voice/first-output",
        crate::not_speech::CHECKED_FLAG,
    ]);
    let (_, files, visual) = parse_flags(dir, &checked).unwrap();
    assert!(files.attention && files.sounds_checked && visual.is_none());
    let (_, files, _) = parse_flags(dir, &flags(&["--attention"])).unwrap();
    assert!(!files.sounds_checked);
    let (_, files, _) = crate::second_provider::worker::parse_flags(dir, &checked).unwrap();
    assert!(crate::second_provider::worker::checks_sounds(&files));
    // As on the Live route, only with the attention rule on.
    let (_, files, _) = crate::second_provider::worker::parse_flags(
        dir,
        &flags(&[crate::not_speech::CHECKED_FLAG]),
    )
    .unwrap();
    assert!(files.sounds_checked && !crate::second_provider::worker::checks_sounds(&files));
}

fn talking() -> (crate::room_told::Room, bool) {
    (crate::room_told::Room::Quiet, true)
}

/// The scene on lamp-4ace on 2026-10-17 at 16:11, checked, in a
/// conversation, with the conversation as the worker itself keeps it: a
/// first request answered with `lamp_line`, then a short sound heard as
/// `text`. Whether the sound's answer came out.
async fn sound_after(lamp_line: &str, text: &str) -> bool {
    let _room = super::spoken_to::OwnRoom::fresh();
    let options = Options {
        attention: Some(talking),
        ..checked(true)
    };
    let mut rig = LiveRig::start_with(quick_policy(), options);
    let mut dial = rig.ready().await;
    let asked = rig.speak(&mut dial, false, true).await;
    dial.service
        .send(heard("Can you get the office build checked?"))
        .await;
    dial.service.send(provider_audio(7, 240)).await;
    dial.service
        .send(json!({"serverContent":{"outputTranscription":{"text":lamp_line}}}))
        .await;
    dial.service.send(idle_complete()).await;
    loop {
        if let ProviderOutput::TurnComplete { request, .. } = rig.output().await
            && request == asked
        {
            break;
        }
    }
    rig.owner
        .complete_turn(real_time(), rig.snapshot.owner().unwrap())
        .unwrap();
    rig.publish();
    let played = sound_answered(&mut rig, &mut dial, text).await;
    rig.stop().await;
    played
}

/// "Yes. Please start it." to the lamp's "Shall I start it?" was ended
/// after "Yes." and heard as "bien": checked, its answer was held and its
/// handing over never run. Right after the lamp's own question it is the
/// person's answer; after a line that asks nothing, it is still held.
#[tokio::test]
async fn a_sound_with_a_word_right_after_the_lamps_question_is_answered() {
    assert!(sound_after("I can hand that to Codex. Shall I start it?", "bien").await);
    assert!(!sound_after("I can hand that to Codex whenever you like.", "bien").await);
}
