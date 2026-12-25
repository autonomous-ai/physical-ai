//! The first builder on #2602 (23 Oct 02:43), lamp-4ace's request 29 then
//! 30: "Hey Lamp, what time is it in London right now?" got the text
//! "Twenty past eight in…", never played, and "And in Saigon?" was joined to
//! it (`PAI_JOIN_CUT_WORDS`). The thread kept the unplayed text as the
//! lamp's words, so the model took London as answered and said only
//! Saigon's time. A line joined into a later one had none of its answer
//! heard: that answer leaves the thread ([`Engine::unsaying_joined`]).
use super::*;
use crate::thread::Thread;

const LONDON: &str = "What time is it in London right now?";
const SAIGON: &str = "And in Saigon?";
/// Request 1 asks London's time and its answer's text comes, the speech of
/// `held` never played; request 2 cuts it 1 s after its end and is joined
/// by one person. The thread is kept from the engine's output as the worker
/// keeps it. With `unsaying`, the joined line's unplayed answer is taken out
/// of the thread (`crate::thread::unsay` in the worker).
async fn asked_after_a_cut(answer: &'static str, held: &'static str, unsaying: bool) -> After {
    chats_after_a_cut(answer, held, unsaying, false).await
}

/// What the mind was asked, line by line, and the thread's exchanges after,
/// each as (what the person said, what the lamp said).
#[derive(Debug)]
struct After {
    asked: Vec<String>,
    thread: Vec<(String, String)>,
}
impl After {
    fn of(script: &Script, thread: &Mutex<Thread>) -> Self {
        let asked = script.asked.lock().unwrap();
        Self {
            asked: asked
                .iter()
                .map(|line| {
                    line[0]
                        .content
                        .as_ref()
                        .unwrap()
                        .as_str()
                        .unwrap()
                        .to_owned()
                })
                .collect(),
            thread: thread
                .lock()
                .unwrap()
                .recent_for(None, std::time::Instant::now(), Duration::from_secs(300), 6)
                .into_iter()
                .map(|exchange| (exchange.person, exchange.lamp))
                .collect(),
        }
    }

    fn asked_last(&self) -> &str {
        self.asked.last().unwrap()
    }

    fn person_said(&self, words: &str) -> bool {
        self.thread.iter().any(|(person, _)| person == words)
    }

    fn lamp_said(&self, words: &str) -> bool {
        self.thread.iter().any(|(_, lamp)| lamp.contains(words))
    }
}

/// As [`asked_after_a_cut`]; with `held_line`, request 2 is held by the
/// rule and not joined (two voices), so request 1's words, cut short, are
/// answered in its place (#1712's carry).
async fn chats_after_a_cut(
    answer: &'static str,
    held: &'static str,
    unsaying: bool,
    held_line: bool,
) -> After {
    chats_after_a_cut_of(LONDON, answer, held, unsaying, held_line).await
}

/// As [`chats_after_a_cut`], request 1 asking `question`.
async fn chats_after_a_cut_of(
    question: &'static str,
    answer: &'static str,
    held: &'static str,
    unsaying: bool,
    held_line: bool,
) -> After {
    let (release, hold) = tokio::sync::oneshot::channel();
    let script = Arc::new(Script {
        heard: Mutex::new([Ok(question.to_owned()), Ok(SAIGON.to_owned())].into()),
        chats: Mutex::new(
            [
                vec![text(answer), Ok(ChatEvent::Done)],
                vec![text("Half past two here."), Ok(ChatEvent::Done)],
            ]
            .into(),
        ),
        speech_hold: Mutex::new(Some((held, hold))),
        ..Script::default()
    });
    let thread = Arc::new(Mutex::new(Thread::new()));
    let now = Arc::new(Mutex::new(Instant::now()));
    let clock = now.clone();
    let mut engine = Engine::with_clock(script.clone(), Arc::new(move || *clock.lock().unwrap()))
        .heeding(Arc::new(move |request, _, _, _, _| {
            (held_line && request == 2).then_some("not said to the lamp")
        }))
        .joining_cut_words(Arc::new(move |_, _| {
            if held_line {
                Joined::Not("two voices (cosine 0.12)".to_owned())
            } else {
                Joined::Same("the same voice said both")
            }
        }));
    if unsaying {
        let unsaid = thread.clone();
        engine = engine.unsaying_joined(Arc::new(move |request| {
            unsaid.lock().unwrap().unsay(request);
        }));
    }
    // What the worker keeps of each output (`worker::keep_scoped`).
    let keep = |event: &ProviderOutput| {
        let at = std::time::Instant::now();
        match event {
            ProviderOutput::Transcript {
                request: None,
                text,
                finished,
            } => thread.lock().unwrap().person(text, *finished, at),
            ProviderOutput::Transcript {
                request: Some(request),
                text,
                ..
            } if !text.is_empty() => {
                let text = format!("{} ", text.trim_start());
                thread.lock().unwrap().lamp(*request, &text, at);
            }
            _ => {}
        }
    };
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    // Until the held sentence's text is out: all of it before, played.
    loop {
        let event = tokio::time::timeout(Duration::from_secs(2), engine.next())
            .await
            .expect("request 1's text comes");
        keep(&event);
        if matches!(&event, ProviderOutput::Transcript { request: Some(1), text, .. } if text.trim() == held)
        {
            break;
        }
    }
    // Whatever was ready of it goes out before the line that cuts it.
    while let Ok(event) = tokio::time::timeout(Duration::from_millis(100), engine.next()).await {
        keep(&event);
    }
    *now.lock().unwrap() += Duration::from_millis(1_000);
    engine.submit(start(2));
    engine.retire_through(1);
    engine.submit(audio(2, 1));
    engine.submit(end(2));
    loop {
        let event = tokio::time::timeout(Duration::from_secs(2), engine.next())
            .await
            .expect("request 2's turn ends");
        keep(&event);
        if matches!(event, ProviderOutput::TurnComplete { request: 2, .. }) {
            break;
        }
    }
    drop(release);
    After::of(&script, &thread)
}

/// An answer that began playing and was cut is never joined, and the thread
/// keeps it as it did: the next line is asked alone, after it.
#[tokio::test]
async fn an_answer_cut_after_it_began_playing_keeps_its_words() {
    let answer = "Twenty past eight in London. It is a fine evening there.";
    for unsaying in [true, false] {
        let after = asked_after_a_cut(answer, "It is a fine evening there.", unsaying).await;
        assert_eq!(after.asked_last(), SAIGON, "{after:?}");
        assert!(after.person_said(LONDON), "{after:?}");
        assert!(after.lamp_said(answer), "{unsaying}: {after:?}");
    }
}
/// An answer that began playing is never carried: a held line after it
/// answers nothing in its place, and the thread keeps the answer as before.
#[tokio::test]
async fn a_held_line_after_a_played_answer_changes_nothing() {
    let answer = "Twenty past eight in London. It is a fine evening there.";
    for unsaying in [true, false] {
        let after = chats_after_a_cut(answer, "It is a fine evening there.", unsaying, true).await;
        assert_eq!(after.asked, [LONDON], "{unsaying}: nothing asked again");
    }
}
/// The first builder on #3126 (23 Oct 08:15), lamp-4ace's r12 on build G:
/// request 22 was joined (21's unplayed answer unsaid), 23 cut it and was
/// not joined, so 22's words were let go and 23 was answered and played;
/// the follow-up 25 was held in a busy room as "the line began 37 s after
/// the lamp's words ended". The journal's times showed it did begin 37 s
/// after 23's words (the kit waited too long, 08:53), so the hold was
/// right; this pins the let-go path. Here, each line judged by the
/// worker's own rule (`PAI_NAME_OR_FOLLOW_UP`): request 1 calls the lamp
/// and is answered "Eight and two.", its speech held; request 2 is joined
/// to it (1 unsaid) and its answer never begins; request 3
/// cuts it, is not joined (two voices), and is answered and played. The
/// call is then 40 s old and the room busy, and request 4 begins just
/// after 3's words: request 3's played answer is the lamp's words, in the
/// thread and in their end, so 4 is in the conversation going on. The
/// chain is empty here because `Heeding` is never told of a let-go.
#[tokio::test]
async fn a_played_answer_after_words_let_go_keeps_the_conversation_going() {
    use super::worker::Heeding;
    use crate::room_told::Room;
    let _one = crate::provider_worker::tests::one_thread();
    const CALL: &str = "Lamp, what time is it in London right now?";
    const RAIN: &str = "Will it rain tomorrow?";
    const SECOND: &str = "Eight and two.";
    const PLAYED: &str = "Light rain later.";
    const AFTER: &str = "And the day after?";
    let s = Duration::from_secs;
    *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
    // The lamp's words before the call: 44 s ago, or now on a clock booted
    // under 44 s ago, never a panic (#1569).
    {
        let mut thread = Thread::new();
        let now = std::time::Instant::now();
        let before = now.checked_sub(s(44)).unwrap_or(now);
        thread.person("Lamp, what's the weather today?", true, before);
        thread.lamp(100, "Sunny and warm today.", before);
        *crate::thread::THREAD.lock().unwrap() = thread;
    }
    let heeding = Arc::new(Mutex::new(Heeding::new(false, false, None, None)));
    {
        let mut heeding = heeding.lock().unwrap();
        heeding.as_the_only_voice(true, false);
        heeding.needing_name_or_follow_up();
    }
    let (release, hold) = tokio::sync::oneshot::channel();
    let script = Arc::new(Script {
        heard: Mutex::new(
            [
                Ok(CALL.to_owned()),
                Ok(SAIGON.to_owned()),
                Ok(RAIN.to_owned()),
                Ok(AFTER.to_owned()),
            ]
            .into(),
        ),
        chats: Mutex::new(
            [
                vec![text(SECOND), Ok(ChatEvent::Done)],
                // An answer that has not begun when it is cut.
                vec![],
                vec![text(PLAYED), Ok(ChatEvent::Done)],
                vec![text("Sunny again."), Ok(ChatEvent::Done)],
            ]
            .into(),
        ),
        speech_hold: Mutex::new(Some((SECOND, hold))),
        hold_chat: true,
        ..Script::default()
    });
    let now = Arc::new(Mutex::new(Instant::now()));
    let clock = now.clone();
    let judged = heeding.clone();
    let did = heeding.clone();
    type Verdicts = Mutex<Vec<(u64, Option<&'static str>)>>;
    let verdicts: Arc<Verdicts> = Arc::default();
    let told = verdicts.clone();
    let mut engine = Engine::with_clock(script.clone(), Arc::new(move || *clock.lock().unwrap()))
        // Each line a second long, ended now, as the microphone would read it.
        .heeding(Arc::new(move |request, _, heard, from, _| {
            let now_us = monotonic_us();
            let held = judged.lock().unwrap().heed(
                request,
                (now_us.saturating_sub(1_000_000), now_us),
                heard,
                from,
            );
            told.lock().unwrap().push((request, held));
            held
        }))
        .telling_what_it_did(Arc::new(move |what| did.lock().unwrap().lamp_did(what)))
        .joining_cut_words(Arc::new(|_, request| {
            if request == 2 {
                Joined::Same("the same voice said both")
            } else {
                Joined::Not("two voices (cosine 0.12)".to_owned())
            }
        }))
        .unsaying_joined(Arc::new(crate::thread::unsay));
    // What the worker keeps of each output (`worker::keep_scoped`).
    let keep = |event: &ProviderOutput| {
        let at = std::time::Instant::now();
        let mut thread = crate::thread::THREAD.lock().unwrap();
        match event {
            ProviderOutput::Transcript {
                request: None,
                text,
                finished,
            } => thread.person(text, *finished, at),
            ProviderOutput::Transcript {
                request: Some(request),
                text,
                ..
            } if !text.is_empty() => {
                thread.lamp(*request, &format!("{} ", text.trim_start()), at);
            }
            _ => {}
        }
    };
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    loop {
        let event = tokio::time::timeout(Duration::from_secs(2), engine.next())
            .await
            .expect("request 1's text comes");
        keep(&event);
        if matches!(&event, ProviderOutput::Transcript { request: Some(1), text, .. } if text.trim() == SECOND)
        {
            break;
        }
    }
    while let Ok(event) = tokio::time::timeout(Duration::from_millis(100), engine.next()).await {
        keep(&event);
    }
    *now.lock().unwrap() += Duration::from_millis(600);
    engine.submit(start(2));
    engine.retire_through(1);
    engine.submit(audio(2, 1));
    engine.submit(end(2));
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while script.asked.lock().unwrap().len() < 2 {
        assert!(
            std::time::Instant::now() < deadline,
            "request 2 is asked within 5 s: {verdicts:?}"
        );
        if let Ok(event) = tokio::time::timeout(Duration::from_millis(20), engine.next()).await {
            keep(&event);
        }
    }
    *now.lock().unwrap() += Duration::from_millis(1_000);
    engine.submit(start(3));
    engine.retire_through(2);
    engine.submit(audio(3, 1));
    engine.submit(end(3));
    let mut played = false;
    loop {
        let event = tokio::time::timeout(Duration::from_secs(2), engine.next())
            .await
            .expect("request 3's turn ends");
        keep(&event);
        played |= matches!(event, ProviderOutput::Audio { request: 3, .. });
        if matches!(event, ProviderOutput::TurnComplete { request: 3, .. }) {
            break;
        }
    }
    assert!(played, "request 3's answer is played: {verdicts:?}");
    let said = crate::thread::THREAD
        .lock()
        .unwrap()
        .said_last_ago_but(std::time::Instant::now(), &[]);
    assert!(
        said.is_some_and(|ago| ago < s(10)),
        "request 3's played answer is in the thread: {said:?}"
    );
    let ended = heeding.lock().unwrap().said_ended_ago(monotonic_us());
    assert!(
        ended.is_some_and(|ago| ago < s(10)),
        "request 3's played answer is the end of the lamp's words: {ended:?}"
    );
    // The call 40 s ago, and the room busy.
    heeding.lock().unwrap().call_older(s(40));
    {
        let mut room = crate::room_told::room().lock().unwrap();
        for other in 901..=903 {
            room.unanswered(other, monotonic_us());
        }
        assert_eq!(room.at(monotonic_us()), Room::Busy);
    }
    *now.lock().unwrap() += Duration::from_millis(2_000);
    engine.submit(start(4));
    engine.submit(audio(4, 1));
    engine.submit(end(4));
    loop {
        let event = tokio::time::timeout(Duration::from_secs(2), engine.next())
            .await
            .expect("request 4's turn ends");
        keep(&event);
        if matches!(event, ProviderOutput::TurnComplete { request: 4, .. }) {
            break;
        }
    }
    drop(release);
    let asked = script.asked.lock().unwrap().clone();
    *crate::thread::THREAD.lock().unwrap() = Thread::new();
    *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
    assert_eq!(
        asked.last().and_then(|asked| asked.last()),
        Some(&Message::user(AFTER)),
        "the follow-up is answered: {verdicts:?} {asked:?}"
    );
}
