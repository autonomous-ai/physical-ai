//! What the lamp feels, held: the one place that does (contract 0.175). The mind names a feeling
//! and `pai-act` asks for it on `expression/feel`; here it is held, let fade, and shown from in the
//! same step of the loop. It is said as `expression/state`'s `mood`, which `pai-world` passes on,
//! and the body and the ring show it from there.
use pai_bus::service::{Request, Server};
use pai_bus::{Bus, Writer};
use pai_msgs::{FeelAsk, Felt, FeltKind, Mood, MoodBreath, mood_pace, plain_breath_phase};
use serde_json::{Value, json};
use std::time::Duration;

/// A feeling goes this long after the mind last named it.
pub const FELT_HOLD_US: u64 = 90_000_000;
/// The least a feeling stays before another takes its place or `calm` ends it: time for its own move, whose longest
/// is a wiggle of about four seconds. No longer, or joy waits behind a curious look.
pub const FELT_STAYS_US: u64 = 5_000_000;
/// `energy` and `warmth` at rest, and as each feeling holds: happy's are what a smile moved them
/// by, and excited's gives the quickest breath. They leave the lamp and `felt` doesn't, so sad,
/// scared, shy, sleepy and confused have calm's: no number may tell a program that someone
/// here is low.
const CALM: (f32, f32) = (0.30, 0.60);
const HAPPY: (f32, f32) = (0.40, 0.63);
const EXCITED: (f32, f32) = (0.70, 0.60);
const PLAYFUL: (f32, f32) = (0.60, 0.63);
const SURPRISED: (f32, f32) = (0.55, 0.60);
const CURIOUS: (f32, f32) = (0.45, 0.55);

/// Why an ask was not taken.
const NO_SUCH: &str = "no_such_feeling";
const BAD_DIALS: &str = "bad_dials";
const TOO_SOON: &str = "too_soon";

/// The feeling and the lamp's one breath, on times it is given.
#[derive(Clone, Debug, PartialEq)]
pub struct Held {
    felt: Option<Felt>,
    /// The newest ask that came before the feeling had stayed [`FELT_STAYS_US`]: taken once it has. A step names a
    /// change once and says `still` after it, so one let go here never came (Reviewer 4, 26 Dec).
    waits: Option<FeelAsk>,
    breath: MoodBreath,
}

impl Held {
    pub fn new(now_us: u64) -> Self {
        Self {
            felt: None,
            waits: None,
            breath: MoodBreath {
                phase: below_one(plain_breath_phase(now_us)),
                pace: 1.0,
                at_us: now_us,
            },
        }
    }

    /// The lamp is to feel something. The step it is felt by, or none for calm; `Err`, a short code
    /// for why it isn't taken, and what is felt hasn't changed. One [`TOO_SOON`] waits its turn
    /// ([`Self::tick`]), the newest alone.
    pub fn asked(&mut self, ask: &FeelAsk, now_us: u64) -> Result<Option<String>, &'static str> {
        let kind = FeelAsk::named(&ask.kind).ok_or(NO_SUCH)?;
        if let Some(dials) = &ask.dials {
            dials.check().map_err(|_| BAD_DIALS)?;
        }
        self.waits = None;
        let taken = self.taken(kind, ask, now_us);
        if taken == Err(TOO_SOON) {
            self.waits = Some(ask.clone());
        }
        taken
    }

    fn taken(
        &mut self,
        kind: Option<FeltKind>,
        ask: &FeelAsk,
        now_us: u64,
    ) -> Result<Option<String>, &'static str> {
        let talk = ask.from == Some(pai_msgs::ActFrom::Talk) && ask.id.is_some();
        let taken = match kind {
            None => {
                // A line names its change once, and a step doesn't end what a line named. A test may
                // always clear it.
                if ask.id.is_some()
                    && let Some(felt) = &self.felt
                {
                    if felt.by_talk != talk {
                        return Err("held_by_other");
                    }
                    if !talk && now_us.saturating_sub(felt.since_us.unwrap_or(0)) < FELT_STAYS_US {
                        return Err(TOO_SOON);
                    }
                }
                self.felt = None;
                None
            }
            Some(kind) => Some(self.named(kind, ask, talk, now_us)?),
        };
        self.pace(now_us);
        Ok(taken)
    }

    /// A thought may renew its feeling or give it more strength. A line already knows
    /// what is held: echoing that name must not keep it alive (0.116, 0.262).
    fn named(
        &mut self,
        kind: FeltKind,
        ask: &FeelAsk,
        talk: bool,
        now_us: u64,
    ) -> Result<String, &'static str> {
        let dials = ask.dials.unwrap_or_else(|| kind.dials());
        let step = ask
            .id
            .clone()
            .unwrap_or_else(|| format!("{}{now_us}", FeelAsk::STEP));
        let until_us = now_us.saturating_add(FELT_HOLD_US);
        if let Some(felt) = &mut self.felt {
            let same = felt.kind == kind && ask.id.is_some();
            if same && (talk || felt.by_talk) {
                return Ok(felt.step.clone().unwrap_or(step));
            }
            if same && ask.strength <= felt.strength {
                felt.until_us = until_us;
                return Ok(felt.step.clone().unwrap_or(step));
            }
            if !talk && !same && now_us.saturating_sub(felt.since_us.unwrap_or(0)) < FELT_STAYS_US {
                return Err(TOO_SOON);
            }
        }
        self.felt = Some(Felt {
            by_talk: talk,
            kind,
            until_us,
            dials: Some(dials),
            strength: ask.strength,
            since_us: Some(now_us),
            step: Some(step.clone()),
        });
        Ok(step)
    }

    /// Time passes: one that nobody named for [`FELT_HOLD_US`] goes, and what waited for its
    /// [`FELT_STAYS_US`] is taken.
    pub fn tick(&mut self, now_us: u64) {
        if let Some(ask) = self.waits.take() {
            let _ = self.asked(&ask, now_us);
        }
        if self
            .felt
            .as_ref()
            .is_some_and(|felt| now_us >= felt.until_us)
        {
            self.felt = None;
            self.pace(now_us);
        }
    }

    pub fn felt(&self) -> Option<&Felt> {
        self.felt.as_ref()
    }

    /// `energy` and `warmth`, which say the feeling as numbers.
    fn levels(&self) -> (f32, f32) {
        match self.felt.as_ref().map(|felt| felt.kind) {
            Some(FeltKind::Happy | FeltKind::Amused) => HAPPY,
            Some(FeltKind::Excited) => EXCITED,
            Some(FeltKind::Playful) => PLAYFUL,
            Some(FeltKind::Surprised) => SURPRISED,
            Some(FeltKind::Curious) => CURIOUS,
            Some(
                FeltKind::Scared
                | FeltKind::Shy
                | FeltKind::Sad
                | FeltKind::Sleepy
                | FeltKind::Confused,
            )
            | None => CALM,
        }
    }

    /// The breath goes on at the feeling's pace from where it is, and is said anew only when that
    /// changes.
    fn pace(&mut self, now_us: u64) {
        let pace = mood_pace(self.levels().0);
        if pace != self.breath.pace {
            self.breath = MoodBreath {
                phase: below_one(self.breath.phase_at(now_us)),
                pace,
                at_us: now_us,
            };
        }
    }

    pub fn mood(&self) -> Mood {
        let (energy, warmth) = self.levels();
        Mood {
            energy,
            warmth,
            breath: self.breath,
            felt: self.felt.clone(),
        }
    }
}

/// A phase that rounds up to 1 as `f32` is the last below it.
fn below_one(phase: f64) -> f32 {
    (phase as f32).min(1.0 - f32::EPSILON)
}

/// Who may ask: `pai-act`, for the mind, and a person's own root shell on the lamp, for a test. Where
/// nobody can be named (a Mac, the virtual lamp), this process's own user.
pub fn callers() -> Vec<Writer> {
    let mut callers = vec![Writer::new("pai-act.service", "pai"), Writer::by_hand()];
    let container = std::env::var("LAMPOS_CONTAINER").as_deref() == Ok("1");
    if pai_bus::sim_units::SIM_PATHS || pai_bus::service::GUESSES_SAME_USER_CALLERS || container {
        callers.push(Writer::same_user());
    }
    callers
}

/// [`FeelAsk::SERVICE`].
pub struct Asks(Server);

/// One bound already: a test's, which names its caller.
impl From<Server> for Asks {
    fn from(server: Server) -> Self {
        Self(server)
    }
}

impl Asks {
    pub fn on(bus: &Bus) -> std::io::Result<Self> {
        Server::bind_private(
            bus,
            FeelAsk::SERVICE,
            FeelAsk::STEM,
            "expression",
            &callers(),
        )
        .map(Self)
    }

    /// The asks that wait, taken into `held`, and each with its answer for [`Self::answer`].
    pub fn take(&mut self, held: &mut Held, now_us: u64) -> Vec<(Request, Result<Value, String>)> {
        let mut taken = Vec::new();
        // No more than one step's worth: the rest are there at the next.
        while taken.len() < 8
            && let Ok(Some(request)) = self.0.recv(Duration::ZERO)
        {
            let answer = serde_json::from_value::<FeelAsk>(request.body.clone())
                .map_err(|error| error.to_string())
                .map(|ask| match held.asked(&ask, now_us) {
                    Ok(step) => json!({"ok": true, "step": step}),
                    Err(code) => json!({"ok": false, "code": code}),
                });
            taken.push((request, answer));
        }
        taken
    }

    /// Said once the feeling is, so that a yes is one the lamp shows.
    pub fn answer(&mut self, taken: Vec<(Request, Result<Value, String>)>) {
        for (request, answer) in taken {
            let _ = self.0.reply(request, answer);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::FeltStrength;

    const S: u64 = 1_000_000;

    fn ask(body: Value) -> FeelAsk {
        serde_json::from_value(body).unwrap()
    }

    /// The mind's own, small unless it says.
    fn mind(held: &mut Held, kind: &str, strength: &str, step: &str, now_us: u64) -> bool {
        let ask = ask(json!({"id": step, "kind": kind, "strength": strength}));
        let taken = held.asked(&ask, now_us).is_ok();
        assert_eq!(held.mood().check(), Ok(()));
        taken
    }

    fn kind(held: &Held) -> Option<FeltKind> {
        held.felt().map(|felt| felt.kind)
    }

    #[test]
    fn a_spoken_change_is_taken_once_and_only_the_talk_can_let_it_go_early() {
        let mut held = Held::new(S);
        let line = |kind| ask(json!({"id":"line", "from":"talk", "kind":kind}));
        assert!(mind(&mut held, "curious", "small", "t-1", S));
        assert!(held.asked(&line("sad"), 2 * S).is_ok());
        assert_eq!(kind(&held), Some(FeltKind::Sad));
        assert!(!mind(&mut held, "calm", "small", "t-2", 24 * S));
        let once = held.felt().unwrap().clone();
        assert!(once.by_talk);
        assert!(held.asked(&line("sad"), 26 * S).is_ok());
        assert!(mind(&mut held, "sad", "big", "t-3", 27 * S));
        assert_eq!(held.felt(), Some(&once));
        held.tick(2 * S + FELT_HOLD_US);
        assert_eq!(kind(&held), None);
        assert!(held.asked(&line("happy"), 93 * S).is_ok());
        assert!(held.asked(&line("calm"), 94 * S).is_ok());
        assert_eq!(kind(&held), None);
    }

    #[test]
    fn a_spoken_echo_cannot_take_or_renew_a_thoughts_feeling() {
        let mut held = Held::new(S);
        assert!(mind(&mut held, "sad", "small", "t-1", S));
        let original = held.felt().unwrap().clone();
        assert!(!original.by_talk);
        let echo = ask(json!({"id":"line", "from":"talk", "kind":"sad"}));
        assert_eq!(held.asked(&echo, 9 * S), Ok(Some("t-1".into())));
        assert_eq!(held.felt(), Some(&original));
        assert!(mind(&mut held, "calm", "small", "t-2", S + FELT_STAYS_US));
        assert_eq!(kind(&held), None);
    }

    #[test]
    fn a_different_thought_can_still_change_a_feeling_after_its_move() {
        let mut held = Held::new(S);
        let line = ask(json!({"id":"line", "from":"talk", "kind":"sad"}));
        assert!(held.asked(&line, S).is_ok());
        assert!(!mind(&mut held, "excited", "small", "t-2", 2 * S));
        assert!(mind(&mut held, "excited", "small", "t-3", 6 * S));
        let release = ask(json!({"id":"next", "from":"talk", "kind":"calm"}));
        assert_eq!(held.asked(&release, 26 * S), Err("held_by_other"));
        assert_eq!(kind(&held), Some(FeltKind::Excited));
        assert!(mind(&mut held, "calm", "small", "t-4", 26 * S));
        assert_eq!(kind(&held), None);
    }

    #[test]
    fn a_feeling_stays_five_seconds_and_goes_ninety_after_its_last_name() {
        let mut held = Held::new(S);
        assert!(mind(&mut held, "happy", "small", "t-1", 10 * S));
        assert!(!mind(&mut held, "sad", "small", "t-2", 14 * S));
        assert_eq!(kind(&held), Some(FeltKind::Happy));
        assert!(mind(&mut held, "happy", "small", "t-3", 14 * S));
        held.tick(14 * S + FELT_HOLD_US - 1);
        assert_eq!(
            kind(&held),
            Some(FeltKind::Happy),
            "the same name holds it on"
        );
        assert!(mind(&mut held, "sad", "small", "t-4", 15 * S));
        held.tick(15 * S + FELT_HOLD_US - 1);
        assert_eq!(kind(&held), Some(FeltKind::Sad));
        held.tick(15 * S + FELT_HOLD_US);
        assert_eq!(kind(&held), None);
    }

    /// A step says calm when it is over, and `still` when nothing is new: so calm ends it as soon as another feeling
    /// could.
    #[test]
    fn calm_ends_a_feeling_once_it_has_been_seen() {
        let mut held = Held::new(S);
        assert!(mind(&mut held, "calm", "small", "t-1", 2 * S));
        assert!(mind(&mut held, "happy", "small", "t-2", 10 * S));
        assert!(!mind(
            &mut held,
            "calm",
            "small",
            "t-3",
            10 * S + FELT_STAYS_US - 1
        ));
        assert_eq!(kind(&held), Some(FeltKind::Happy));
        assert!(mind(
            &mut held,
            "calm",
            "small",
            "t-4",
            10 * S + FELT_STAYS_US
        ));
        assert_eq!(kind(&held), None);
    }

    /// Named again, at its strength or a weaker one, it goes on as it began; stronger, it begins
    /// anew.
    #[test]
    fn a_feeling_that_grows_begins_anew_and_one_that_fades_does_not() {
        let mut held = Held::new(S);
        for (at, said, is, since) in [
            (10, "small", FeltStrength::Small, 10),
            (12, "big", FeltStrength::Big, 12),
            (14, "big", FeltStrength::Big, 12),
            (16, "small", FeltStrength::Big, 12),
        ] {
            assert!(mind(&mut held, "happy", said, &format!("t-{at}"), at * S));
            let felt = held.felt().unwrap();
            assert_eq!(
                (felt.strength, felt.since_us, felt.step.clone()),
                (is, Some(since * S), Some(format!("t-{since}"))),
                "{at}"
            );
            assert_eq!(felt.until_us, at * S + FELT_HOLD_US);
        }
    }

    /// What it says of itself changes only with the feeling, so nothing downstream is said anew
    /// while one just goes on; and the breath never leaps.
    #[test]
    fn the_mood_said_changes_only_with_the_feeling_and_its_breath_never_leaps() {
        let mut held = Held::new(S);
        let calm = held.mood();
        assert_eq!((calm.energy, calm.warmth), (0.30, 0.60));
        for at in 2..60 {
            held.tick(at * S);
            assert_eq!(held.mood(), calm);
            let plain = plain_breath_phase(at * S);
            assert!((calm.breath.phase_at(at * S) - plain).abs() < 1e-5, "{at}");
        }
        for (name, pace) in [
            ("excited", pai_msgs::MOOD_PACE_QUICKEST),
            ("happy", 1.0625),
            ("sad", 1.0),
        ] {
            let mut held = Held::new(S);
            assert!(mind(&mut held, name, "small", "t-1", 3 * S));
            let breath = held.mood().breath;
            assert!((breath.pace - pace).abs() < 1e-6, "{name} {}", breath.pace);
            let was = calm.breath.phase_at(3 * S);
            assert!((breath.phase_at(3 * S) - was).abs() < 1e-6, "{name}");
        }
    }

    /// A low feeling shows in `felt` alone, which stays on the lamp.
    #[test]
    fn no_number_says_that_it_feels_low() {
        for low in ["sad", "scared", "shy", "sleepy", "confused"] {
            let mut held = Held::new(S);
            let calm = held.mood();
            assert!(mind(&mut held, low, "big", "t-1", 2 * S));
            let said = held.mood();
            assert!(said.felt.is_some());
            assert_eq!(Mood { felt: None, ..said }, calm, "{low}");
        }
    }

    /// Held as the mind's own, but it may say its dials, and it tells itself apart by its step.
    #[test]
    fn a_tests_feeling_is_held_as_the_minds_own_and_says_it_is_a_test() {
        let mut held = Held::new(S);
        let sad = ask(json!({
            "kind": "sad", "strength": "big",
            "dials": {"energy": 0.5, "warmth": -0.5, "direction": 0.0}
        }));
        let step = held.asked(&sad, 10 * S).unwrap().unwrap();
        assert!(step.starts_with(FeelAsk::STEP) && pai_msgs::is_id(&step));
        let felt = held.felt().unwrap().clone();
        assert_eq!(
            (felt.strength, felt.dials().energy),
            (FeltStrength::Big, 0.5)
        );
        assert_eq!(felt.step, Some(step));
        assert!(!mind(&mut held, "happy", "small", "t-1", 14 * S));
        assert!(mind(&mut held, "happy", "small", "t-2", 15 * S));
        assert_eq!(held.felt().unwrap().dials(), FeltKind::Happy.dials());
        // Its calm waits for nothing.
        assert_eq!(held.asked(&ask(json!({"kind": "calm"})), 16 * S), Ok(None));
        assert_eq!(kind(&held), None);
    }

    #[test]
    fn an_ask_that_is_not_taken_changes_nothing_and_says_why() {
        let mut held = Held::new(S);
        assert!(mind(&mut held, "happy", "small", "t-1", 10 * S));
        let before = held.clone();
        for (body, why) in [
            (json!({"kind": "wistful"}), NO_SUCH),
            (
                json!({"kind": "sad", "dials": {"energy": 2.0, "warmth": 0.0, "direction": 0.0}}),
                BAD_DIALS,
            ),
            (json!({"kind": "sad"}), TOO_SOON),
            (json!({"id": "t-2", "kind": "calm"}), TOO_SOON),
        ] {
            assert_eq!(held.asked(&ask(body.clone()), 11 * S), Err(why), "{body}");
            assert_eq!(held.mood(), before.mood());
        }
    }

    /// Sad, and three seconds later it is over: the step says so once, then `still`, which asks for nothing. It isn't
    /// sad for 90 s. The newest ask alone waits, and one that came to nothing puts away what waited.
    #[test]
    fn what_came_too_soon_is_taken_once_the_feeling_has_been_seen() {
        for (asks, then) in [
            (&["calm"][..], None),
            (&["amused"][..], Some(FeltKind::Amused)),
            (&["amused", "calm"][..], None),
            (&["calm", "happy"][..], Some(FeltKind::Happy)),
            (&["calm", "sad"][..], Some(FeltKind::Sad)),
        ] {
            let mut held = Held::new(S);
            assert!(mind(&mut held, "sad", "small", "t-1", 10 * S));
            for (n, kind) in (2..).zip(asks) {
                let taken = mind(&mut held, kind, "small", &format!("t-{n}"), (10 + n) * S);
                assert_eq!(taken, *kind == "sad", "{asks:?}");
            }
            held.tick(10 * S + FELT_STAYS_US - 1);
            assert_eq!(kind(&held), Some(FeltKind::Sad), "{asks:?}");
            held.tick(10 * S + FELT_STAYS_US);
            assert_eq!(kind(&held), then, "{asks:?}");
            let since = held.felt().and_then(|felt| felt.since_us);
            held.tick(17 * S);
            assert_eq!(held.felt().and_then(|felt| felt.since_us), since);
        }
    }

    /// `pai-act` is named as its unit runs, or a lamp would refuse every feeling: the virtual lamp and a
    /// Mac take any program of the same user, so nothing else shows it (Reviewer 4, 25 Dec).
    #[test]
    fn the_user_named_for_pai_act_is_its_units() {
        let unit = include_str!("../../../deploy/product/pai-act.service");
        let user = unit.lines().find_map(|line| line.strip_prefix("User="));
        assert!(callers().contains(&Writer::new("pai-act.service", user.unwrap())));
    }

    /// Over the bus: root by hand is answered; another part of the lamp, or `pai-act`'s name under
    /// another user, is refused.
    #[test]
    fn a_feeling_is_asked_for_by_hand_and_by_no_other_part() {
        use pai_bus::service::{Client, TEST_BY_HAND};
        for (n, (unit, taken)) in [
            (TEST_BY_HAND, true),
            ("pai-act.service", false),
            ("pai-skills.service", false),
        ]
        .into_iter()
        .enumerate()
        {
            let root = std::path::PathBuf::from(format!("/tmp/pxh-{}-{n}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).unwrap();
            let bus = Bus::new(&root).unwrap();
            let mut asks = Asks(
                Server::bind_private_for_test(
                    &bus,
                    FeelAsk::SERVICE,
                    FeelAsk::STEM,
                    "expression",
                    &callers()[..2],
                    pai_bus::caller::Caller {
                        pid: std::process::id(),
                        uid: 0,
                        unit: Some(unit.into()),
                    },
                )
                .unwrap(),
            );
            let asking = std::thread::spawn(move || {
                let mut client =
                    Client::new_private(&bus, FeelAsk::SERVICE, FeelAsk::STEM, "test").unwrap();
                let body = json!({"kind": "happy", "strength": "medium"});
                client.call("a-1", &body, Duration::from_secs(5))
            });
            let mut held = Held::new(S);
            while !asking.is_finished() {
                let said = asks.take(&mut held, 10 * S);
                asks.answer(said);
                std::thread::sleep(Duration::from_millis(1));
            }
            let answer = asking.join().unwrap();
            assert_eq!(answer.is_ok(), taken, "{unit}: {answer:?}");
            assert_eq!(held.felt().is_some(), taken, "{unit}");
            let _ = std::fs::remove_dir_all(&root);
        }
    }
}
