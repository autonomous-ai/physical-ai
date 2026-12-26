//! The owner's Update now (#7517): a round waiting for its quiet moment is
//! taken over when the owner asks, gives the voice its moment (at most
//! 10 s) and switches, talking or not; a round it asked from the start
//! waits for no 45 s of quiet. Everything after the switch is as any round.
use super::*;
use pai_msgs::ActStatus;
use pai_update::update_now::NowAsk;

/// The round's side of an Update now, heard once from `from` on (the
/// lamp's clock in ms), keeping what the round said of it.
struct Asks {
    now: Rc<Cell<u64>>,
    from: u64,
    told: bool,
    waiting: Vec<Option<&'static str>>,
    asked: usize,
}

impl NowAsk for Asks {
    fn heard(&mut self) -> bool {
        if !self.told && self.now.get() >= self.from {
            self.told = true;
            return true;
        }
        false
    }
    fn waiting(&mut self, waiting: Option<&'static str>) {
        self.waiting.push(waiting);
    }
    fn asked(&mut self) {
        self.asked += 1;
    }
}

/// A lamp with the action layer: the talk it is asked for goes as `goes` says, each so many ms after
/// it was asked. It speaks from its start to its end, or to `silent`.
struct TellingEars {
    ears: FakeEars,
    goes: Vec<(u64, ActStatus)>,
    silent: u64,
    /// When, from the ask on, it is in the middle of an answer to somebody.
    answers: std::ops::Range<u64>,
    /// When, from the ask on, the voice says nothing on the bus any more.
    lost: u64,
    asked: Vec<u64>,
    taken_back: usize,
}

impl Ears for TellingEars {
    fn listen(&mut self, wait: Duration) -> Vec<Heard> {
        let mut heard = self.ears.listen(wait);
        let since = self.asked.last().map(|asked| self.ears.now.get() - asked);
        let tells = self.told() == Some(ActStatus::Started);
        if since.is_some_and(|ms| tells && ms < self.silent || self.answers.contains(&ms)) {
            heard.push(Heard::State(Voice::Speaking));
        }
        if since.is_some_and(|ms| ms >= self.lost) {
            heard.clear();
        }
        heard
    }
    fn ask_to_tell(&mut self, _round: u64) -> bool {
        self.asked.push(self.ears.now.get());
        true
    }
    fn told(&mut self) -> Option<ActStatus> {
        let since = self.ears.now.get() - self.asked.last()?;
        let gone = self.goes.iter().rev().find(|(at, _)| *at <= since);
        gone.map(|(_, status)| *status)
    }
    fn tell_no_more(&mut self) {
        self.taken_back += 1;
    }
    fn health(&mut self) -> Option<Health> {
        self.ears.health()
    }
}

fn round_asked(lamp: &mut Lamp, talking: Talk, asks: &mut Asks) -> Outcome {
    let mut ears = FakeEars {
        now: Rc::clone(&lamp.now),
        root: lamp.root.clone(),
        talking,
    };
    round_heard(lamp, &mut ears, asks)
}

/// An Update now on a lamp whose talk of it goes as `goes` says and is `silent` by then, in a room
/// that is quiet but for that: how many ms it took from the ask to the switch, and the ears.
fn told_by_a_talk(goes: &[(u64, ActStatus)], silent: u64, lamp: &mut Lamp) -> (u64, TellingEars) {
    told_after_an_answer(goes, silent, 0..0, lamp)
}

/// As [`told_by_a_talk`], while it answers somebody meanwhile.
fn told_after_an_answer(
    goes: &[(u64, ActStatus)],
    silent: u64,
    answers: std::ops::Range<u64>,
    lamp: &mut Lamp,
) -> (u64, TellingEars) {
    told_until_lost(goes, silent, answers, u64::MAX, lamp)
}

/// As [`told_after_an_answer`], by a voice that says nothing on the bus from `lost` on.
fn told_until_lost(
    goes: &[(u64, ActStatus)],
    silent: u64,
    answers: std::ops::Range<u64>,
    lost: u64,
    lamp: &mut Lamp,
) -> (u64, TellingEars) {
    build_two(lamp);
    let act = lamp.systemd.units["lamp-voice.service"].clone();
    lamp.systemd.units.insert("pai-act.service".into(), act);
    let mut asks = Asks {
        now: Rc::clone(&lamp.now),
        from: 0,
        told: false,
        waiting: Vec::new(),
        asked: 0,
    };
    let mut ears = TellingEars {
        ears: FakeEars {
            now: Rc::clone(&lamp.now),
            root: lamp.root.clone(),
            talking: Box::new(|_| false),
        },
        goes: goes.to_vec(),
        silent,
        answers,
        lost,
        asked: Vec::new(),
        taken_back: 0,
    };
    let outcome = round_heard(lamp, &mut ears, &mut asks);
    assert_eq!(outcome, Outcome::Switched(2), "{:?}", lamp.said);
    assert_eq!(ears.asked.len(), 1, "asked once");
    (voice_restarted_at(lamp) - ears.asked[0], ears)
}

/// The talk is asked for as any program asks for one, and the switch waits for its end: no 3 s of
/// silence, in which its words are still being written, counts for it.
#[test]
fn update_now_waits_for_the_lamp_to_have_said_so() {
    let mut lamp = Lamp::new();
    let goes = [(4_000, ActStatus::Started), (7_000, ActStatus::Done)];
    let (took, ears) = told_by_a_talk(&goes, 7_000, &mut lamp);
    assert!((7_000..9_000).contains(&took), "{took}");
    assert_eq!(ears.taken_back, 0);
    let said = |what: &str| lamp.said.iter().any(|line| line.contains(what));
    assert!(said("the lamp said so"), "{:?}", lamp.said);
}

/// Not said, as with nobody there or while muted: the switch waits for the quiet alone.
#[test]
fn update_now_goes_on_when_the_talk_was_let_go() {
    let mut lamp = Lamp::new();
    let (took, ears) = told_by_a_talk(&[(0, ActStatus::Stopped)], 0, &mut lamp);
    assert!(took < 5_000, "{took}");
    assert_eq!(ears.taken_back, 0);
}

/// Begun just before its moment is over, as after a long story: said to its end, and not cut.
#[test]
fn update_now_lets_the_lamp_finish_its_sentence() {
    let mut lamp = Lamp::new();
    let goes = [
        (0, ActStatus::Waits),
        (9_000, ActStatus::Started),
        (16_000, ActStatus::Done),
    ];
    let (took, ears) = told_by_a_talk(&goes, 16_000, &mut lamp);
    assert!((16_000..18_000).contains(&took), "{took}");
    assert_eq!(ears.taken_back, 0);
}

/// Begun, and nobody tells its end, as when the action layer starts again: the lamp's silence does.
#[test]
fn update_now_goes_on_when_nobody_tells_the_end() {
    let mut lamp = Lamp::new();
    let (took, ears) = told_by_a_talk(&[(2_000, ActStatus::Started)], 6_000, &mut lamp);
    // Last heard speaking on the look before 6 s; 3 s of silence from there.
    assert!((8_000..12_000).contains(&took), "{took}");
    assert_eq!(ears.taken_back, 0);
}

/// Somebody asked just before, and the answer is still going on as the moment is over (Mirror PM's case 6):
/// the answer whole, and then the sentence.
#[test]
fn update_now_never_leaves_in_the_middle_of_an_answer() {
    let mut lamp = Lamp::new();
    let goes = [
        (0, ActStatus::Waits),
        (14_000, ActStatus::Started),
        (18_000, ActStatus::Done),
    ];
    let (took, ears) = told_after_an_answer(&goes, 18_000, 6_000..13_000, &mut lamp);
    assert!((18_000..20_000).contains(&took), "{took}");
    assert_eq!(ears.taken_back, 0);
}

/// The answer ends just before the moment does, and the words of the sentence are still being made then: the voice rests,
/// but not for long enough to be quiet.
#[test]
fn update_now_never_leaves_between_an_answer_and_its_sentence() {
    let mut lamp = Lamp::new();
    let goes = [
        (0, ActStatus::Waits),
        (10_600, ActStatus::Started),
        (18_000, ActStatus::Done),
    ];
    let (took, ears) = told_after_an_answer(&goes, 18_000, 5_000..9_000, &mut lamp);
    assert!((18_000..20_000).contains(&took), "{took}");
    assert_eq!(ears.taken_back, 0);
}

/// A broken voice says for good that it speaks: the update that mends it isn't held for that.
#[test]
fn update_now_isnt_held_by_a_voice_that_never_ends() {
    let mut lamp = Lamp::new();
    let (took, ears) = told_after_an_answer(&[(0, ActStatus::Waits)], 0, 0..600_000, &mut lamp);
    assert!((20_000..22_000).contains(&took), "{took}");
    assert_eq!(ears.taken_back, 1);
}

/// A voice that breaks after its first word, with nobody to tell the end of it: whether it says for good that it speaks
/// or nothing at all any more, the update that mends it comes (Reviewer 5).
#[test]
fn update_now_isnt_held_by_a_voice_that_breaks_in_its_words() {
    for (silent, lost) in [(u64::MAX, u64::MAX), (6_000, 6_000), (5_000, 5_000)] {
        for begins in [4_000, 9_000] {
            let mut lamp = Lamp::new();
            let goes = [(0, ActStatus::Waits), (begins, ActStatus::Started)];
            let (took, ears) = told_until_lost(&goes, silent, 0..0, lost, &mut lamp);
            let most = begins + 10_000;
            assert!(
                (most..most + 3_000).contains(&took),
                "{begins} {lost}: {took}"
            );
            assert_eq!(ears.taken_back, 1);
        }
    }
    // After an answer that had it wait already: its moment isn't given a third time.
    let mut lamp = Lamp::new();
    let goes = [(0, ActStatus::Waits), (14_000, ActStatus::Started)];
    let (took, _) = told_after_an_answer(&goes, u64::MAX, 6_000..13_000, &mut lamp);
    assert!((24_000..27_000).contains(&took), "{took}");
}

/// Not begun when its moment is over: taken back, so it isn't said by a lamp that is back already.
#[test]
fn update_now_takes_back_a_talk_that_comes_too_late() {
    let mut lamp = Lamp::new();
    let goes = [(0, ActStatus::Waits), (60_000, ActStatus::Started)];
    let (took, ears) = told_by_a_talk(&goes, 70_000, &mut lamp);
    assert!((10_000..12_000).contains(&took), "{took}");
    assert_eq!(ears.taken_back, 1);
}

fn round_heard(lamp: &mut Lamp, ears: &mut dyn Ears, asks: &mut Asks) -> Outcome {
    let clock = FakeClock(Rc::clone(&lamp.now));
    let disk = FakeDisk(lamp.free);
    let _rounding = rounding();
    round(
        &lamp.config,
        &mut World {
            channel: &mut lamp.channel,
            systemd: &mut lamp.systemd,
            ears,
            disk: &disk,
            clock: &clock,
            say: &mut |line| lamp.said.push(line.to_owned()),
            phase: &mut |phase| lamp.phases.push(phase),
            target: &mut |_| {},
            now: Some(asks),
        },
    )
}

fn voice_restarted_at(lamp: &Lamp) -> u64 {
    lamp.systemd
        .restarted_at
        .iter()
        .find(|(unit, _)| unit == "lamp-voice.service")
        .map(|(_, at)| *at)
        .expect("the voice is restarted")
}

#[test]
fn update_now_takes_over_a_wait_for_quiet_and_switches_within_ten_seconds_while_someone_talks() {
    let mut lamp = Lamp::new();
    build_two(&mut lamp);
    lamp.config.quiet_wait = Duration::from_secs(3600);
    let start = lamp.now.get();
    let mut asks = Asks {
        now: Rc::clone(&lamp.now),
        from: start + 120_000,
        told: false,
        waiting: Vec::new(),
        asked: 0,
    };
    // Someone talks the whole time: a plain round would wait the hour.
    let outcome = round_asked(&mut lamp, Box::new(|_| true), &mut asks);
    assert_eq!(outcome, Outcome::Switched(2), "{:?}", lamp.said);
    let restarted = voice_restarted_at(&lamp);
    assert!(
        restarted >= asks.from && restarted <= asks.from + 12_000,
        "asked at {}, the voice restarted at {restarted}",
        asks.from
    );
    assert_eq!(asks.asked, 1);
    assert_eq!(
        asks.waiting,
        [
            Some(pai_msgs::UpdateRound::WAITING_QUIET),
            Some(pai_msgs::UpdateRound::WAITING_GIVE_WAY),
            None,
            None,
        ]
    );
    assert!(
        lamp.said
            .iter()
            .any(|line| line.contains("switching anyway")),
        "{:?}",
        lamp.said
    );
}

#[test]
fn update_now_from_the_start_waits_only_for_the_voices_moment() {
    let mut lamp = Lamp::new();
    build_two(&mut lamp);
    let start = lamp.now.get();
    let mut asks = Asks {
        now: Rc::clone(&lamp.now),
        from: 0,
        told: false,
        waiting: Vec::new(),
        asked: 0,
    };
    // A quiet room: the voice's 3 s, not 45 s of quiet.
    let outcome = round_asked(&mut lamp, Box::new(|_| false), &mut asks);
    assert_eq!(outcome, Outcome::Switched(2), "{:?}", lamp.said);
    let restarted = voice_restarted_at(&lamp);
    assert!(restarted < start + 10_000, "{restarted} from {start}");
    assert!(
        lamp.said
            .iter()
            .any(|line| line.contains("the voice gave way")),
        "{:?}",
        lamp.said
    );
}

#[test]
fn without_update_now_a_talking_room_is_still_waited_for() {
    let mut lamp = Lamp::new();
    build_two(&mut lamp);
    lamp.config.quiet_wait = Duration::from_secs(120);
    let mut asks = Asks {
        now: Rc::clone(&lamp.now),
        from: u64::MAX,
        told: false,
        waiting: Vec::new(),
        asked: 0,
    };
    let outcome = round_asked(&mut lamp, Box::new(|_| true), &mut asks);
    assert!(matches!(outcome, Outcome::NotQuiet(_)), "{outcome:?}");
    assert_eq!(asks.asked, 0);
    assert_eq!(
        lamp.read("/etc/systemd/system/lamp-voice.service"),
        voice_unit(&sha("voice 1"))
    );
}
