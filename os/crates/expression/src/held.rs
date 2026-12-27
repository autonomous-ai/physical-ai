//! What the lamp feels, held: the one place that does (contract 0.175). The mind names a feeling
//! and `pai-act` asks for it on `expression/feel`; here it is held, let fade, and shown from in the
//! same step of the loop. It is said as `expression/state`'s `mood`, which `pai-world` passes on,
//! and the body and the ring show it from there.
use pai_bus::service::{Request, Server};
use pai_bus::{Bus, Writer};
use pai_msgs::{
    Dials, FeelAsk, Felt, FeltKind, FeltStrength, Mood, MoodBreath, mood_pace, plain_breath_phase,
};
use serde_json::{Value, json};
use std::time::Duration;

/// `until_us` of a feeling whose end nobody knows yet: the words it is said with still go on. The largest whole number
/// every reader of JSON has.
pub const NOT_YET_US: u64 = (1 << 53) - 1;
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
const FELT_ALREADY: &str = "felt_already";

/// What goes on around a feeling, by which it ends.
#[derive(Clone, Copy, Debug, Default)]
pub struct Around<'a> {
    /// The lamp thinks of an answer or says it (`voice/state`, on its face).
    pub talks: bool,
    /// It says something, also between two of its phrases.
    pub says: bool,
    /// It has begun to say something that isn't over, and stands still as somebody speaks (`voice/state`'s `holds`).
    pub stands: bool,
    /// The head makes an act that has a beat, and brings no light of its own (`act/now`): the ring goes with it.
    pub acts: bool,
    /// The newest line said to the lamp, by its id, and since when it is as it is: being said, or over (`hearing/turn`).
    pub line: Option<(&'a str, Option<u64>)>,
    /// Whether somebody is there. None: not known.
    pub someone: Option<bool>,
}

/// The feeling and the lamp's one breath, on times it is given.
#[derive(Clone, Debug, PartialEq)]
pub struct Held {
    felt: Option<Felt>,
    /// The newest ask that came before the feeling had stayed [`FELT_STAYS_US`]: taken once it has. A step names a
    /// change once and says `still` after it, so one let go here never came (Reviewer 4, 26 Dec).
    waits: Option<FeelAsk>,
    /// What it last felt, once that has gone by itself: named again with nothing new, it is no new feeling.
    gone: Option<(FeltKind, FeltStrength)>,
    /// The words the lamp says now are said calmly: that is its feeling until they are over. Until when, as a feeling's.
    calm_words: Option<u64>,
    /// What the lamp says something with, while it stands still for somebody who speaks: it listens to them, and has it again
    /// as the same words go on.
    aside: Option<Felt>,
    /// While an act keeps it: when its own breath is over.
    after_act_us: Option<u64>,
    /// Somebody began to speak while the lamp said something: if that ends now, its feeling ends with it.
    spoken_into: bool,
    /// The last line somebody said to the lamp, and whether somebody was there.
    line: Option<String>,
    someone: Option<bool>,
    breath: MoodBreath,
}

impl Held {
    pub fn new(now_us: u64) -> Self {
        Self {
            felt: None,
            waits: None,
            gone: None,
            calm_words: None,
            aside: None,
            spoken_into: false,
            after_act_us: None,
            line: None,
            someone: None,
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
                // A step doesn't end what a line named. What a line says calmly is calm in the ring too, whoever felt
                // something before. A test may always clear it.
                if talk {
                    // A remark's calm is named before its first word, as its feeling is.
                    self.calm_words = Some(
                        now_us.saturating_add(crate::glow::breath_us(Dials::new(0.5, 0.0, 0.0))),
                    );
                }
                if talk || ask.id.is_none() {
                    (self.aside, self.spoken_into) = (None, false);
                }
                if ask.id.is_some()
                    && !talk
                    && let Some(felt) = &self.felt
                {
                    if felt.by_talk {
                        return Err("held_by_other");
                    }
                    if now_us.saturating_sub(felt.since_us.unwrap_or(0)) < FELT_STAYS_US {
                        return Err(TOO_SOON);
                    }
                }
                self.felt = None;
                self.gone = None;
                None
            }
            Some(kind) => Some(self.named(kind, ask, talk, now_us)?),
        };
        self.pace(now_us);
        Ok(taken)
    }

    /// A thought may give its feeling more strength, and naming it again keeps it no longer. What the lamp says something
    /// with is the talk's for as long as the words go on: a thought's own waits until it has gone.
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
        let own = !talk && ask.id.is_some();
        if own && (self.calm_words.is_some() || self.aside.is_some()) {
            return Err(TOO_SOON);
        }
        self.calm_words = None;
        if !own {
            (self.aside, self.spoken_into) = (None, false);
        }
        if own
            && (self.gone).is_some_and(|(gone, strength)| gone == kind && ask.strength <= strength)
        {
            return Err(FELT_ALREADY);
        }
        if let Some(felt) = &mut self.felt {
            let same = felt.kind == kind && ask.id.is_some();
            if same && (talk || felt.by_talk || ask.strength <= felt.strength) {
                // Said with these words now, it stays as long as they do.
                felt.by_talk |= talk;
                return Ok(felt.step.clone().unwrap_or(step));
            }
            if own && felt.by_talk {
                return Err(TOO_SOON);
            }
            if !talk && !same && now_us.saturating_sub(felt.since_us.unwrap_or(0)) < FELT_STAYS_US {
                return Err(TOO_SOON);
            }
        }
        // A thought's has no words: it is one breath, and its move's time at the least.
        let breath_us = crate::glow::breath_us(dials).max(FELT_STAYS_US);
        self.gone = None;
        self.felt = Some(Felt {
            by_talk: talk,
            kind,
            until_us: now_us.saturating_add(breath_us),
            dials: Some(dials),
            strength: ask.strength,
            since_us: Some(now_us),
            step: Some(step.clone()),
        });
        Ok(step)
    }

    /// What goes on `around` it, before [`Self::tick`]. While the lamp's words go on it stays, whoever named it, and then
    /// for one breath of its own, in which it goes. Somebody who begins to speak to the lamp ends whatever it felt: it listens.
    /// That, and somebody who comes, is news, after which a feeling it had before is a new one.
    ///
    /// Whoever speaks into what the lamp says may mean somebody else, and then the same words go on. So while they aren't over
    /// its feeling is only set aside as it stands still, and is there again with the next sound. Did they end meanwhile,
    /// by a line for the lamp or a stop, it is gone.
    pub fn lives(&mut self, around: Around, now_us: u64) {
        let came = around.someone == Some(true) && self.someone == Some(false);
        self.someone = around.someone.or(self.someone);
        let line = around
            .line
            .filter(|(line, _)| Some(*line) != self.line.as_deref());
        if let Some((line, began_us)) = line {
            self.line = Some(line.to_owned());
            // The world may tell a line once the answer to it is felt already: it was over before, and that feeling is about it.
            let about_it = (self.felt.as_ref())
                .and_then(|felt| felt.since_us)
                .zip(began_us)
                .is_some_and(|(felt, line)| line < felt);
            if !about_it {
                self.waits = None;
                self.spoken_into = around.says || around.stands;
                if !self.spoken_into {
                    self.felt = None;
                    self.pace(now_us);
                }
            }
        }
        if line.is_some() || came {
            self.gone = None;
        }
        if around.stands {
            if let Some(felt) = self.felt.take() {
                self.aside = Some(felt);
                self.pace(now_us);
            }
        } else if around.says {
            if let Some(felt) = self.aside.take() {
                self.felt = Some(felt);
                self.spoken_into = false;
                self.pace(now_us);
            }
        } else {
            // The words are over. Somebody's line was what ended them, and nothing of them is left.
            self.aside = None;
            if std::mem::take(&mut self.spoken_into) {
                self.felt = None;
                self.pace(now_us);
            }
        }
        let goes_on = around.talks || around.stands;
        self.calm_words = self.calm_words.and_then(|until_us| match until_us {
            _ if goes_on => Some(NOT_YET_US),
            NOT_YET_US => None,
            until_us => (now_us < until_us).then_some(until_us),
        });
        let Some(felt) = self.felt.as_mut() else {
            return;
        };
        let breath_us = now_us.saturating_add(crate::glow::breath_us(felt.dials()));
        if goes_on {
            (felt.until_us, self.after_act_us) = (NOT_YET_US, None);
        } else if around.acts {
            // Its breath runs on under the act, and it goes with the act where that is the longer.
            let ends_us = Some(felt.until_us).filter(|until_us| *until_us != NOT_YET_US);
            self.after_act_us = ends_us.or(self.after_act_us).or(Some(breath_us));
            felt.until_us = NOT_YET_US;
        } else if felt.until_us == NOT_YET_US {
            felt.until_us = self.after_act_us.take().unwrap_or(breath_us).max(now_us);
        }
    }

    /// Time passes: one whose end has come goes, and what waited for its place is taken.
    pub fn tick(&mut self, now_us: u64) {
        if self
            .felt
            .as_ref()
            .is_some_and(|felt| now_us >= felt.until_us)
        {
            self.gone = (self.felt.take()).map(|felt| (felt.kind, felt.strength));
            self.pace(now_us);
        }
        if let Some(ask) = self.waits.take() {
            let _ = self.asked(&ask, now_us);
        }
    }

    pub fn felt(&self) -> Option<&Felt> {
        self.felt.as_ref()
    }

    /// What the words that stand still are said with: it is there again as they go on.
    pub fn aside(&self) -> Option<&Felt> {
        self.aside.as_ref()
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

    /// The talk's own.
    fn spoken(kind: &str) -> FeelAsk {
        ask(json!({"id": "line", "from": "talk", "kind": kind}))
    }

    const TALKS: Around = Around {
        talks: true,
        says: true,
        stands: false,
        acts: false,
        line: None,
        someone: None,
    };

    /// Steps of 20 ms, as the program's.
    fn goes_on(held: &mut Held, (from, to): (u64, u64), around: Around) {
        for now in (from..to).step_by(20_000) {
            held.lives(around, now);
            held.tick(now);
        }
    }

    fn kind(held: &Held) -> Option<FeltKind> {
        held.felt().map(|felt| felt.kind)
    }

    /// The talk's feeling is the voice's: while its words go on the ring has the same one, whatever the thinking names.
    #[test]
    fn what_the_lamp_says_something_with_stays_until_the_last_word() {
        let mut held = Held::new(S);
        assert!(mind(&mut held, "curious", "small", "t-1", S));
        assert!(held.asked(&spoken("sad"), 2 * S).is_ok());
        let sad = held.felt().unwrap().clone();
        assert!(sad.by_talk);
        goes_on(&mut held, (2 * S, 30 * S), TALKS);
        for (at, kind) in [(9, "playful"), (15, "calm"), (20, "sad"), (24, "excited")] {
            mind(&mut held, kind, "big", &format!("t-{at}"), at * S);
            assert_eq!(held.felt().unwrap().since_us, sad.since_us, "{kind}");
            assert_eq!(held.felt().unwrap().until_us, NOT_YET_US, "{kind}");
        }
        // Its last word: one breath of its own, a slow one, and then what the thinking felt meanwhile.
        let breath = crate::glow::breath_us(FeltKind::Sad.dials());
        goes_on(&mut held, (30 * S, 30 * S + breath - S), Around::default());
        assert_eq!(kind(&held), Some(FeltKind::Sad));
        goes_on(
            &mut held,
            (30 * S + breath, 31 * S + breath),
            Around::default(),
        );
        assert_eq!(kind(&held), Some(FeltKind::Excited));
        assert!(!held.felt().unwrap().by_talk);
    }

    /// The thinking's too, where the words were said with none: a big one has its gesture after them.
    #[test]
    fn a_thoughts_feeling_stays_under_the_words_too() {
        let mut held = Held::new(S);
        goes_on(&mut held, (S, 2 * S), TALKS);
        assert!(mind(&mut held, "happy", "big", "t-1", 2 * S));
        goes_on(&mut held, (2 * S, 20 * S), TALKS);
        assert_eq!(kind(&held), Some(FeltKind::Happy));
        // The talk's takes its place at once.
        held.asked(&spoken("sad"), 20 * S).unwrap();
        assert_eq!(kind(&held), Some(FeltKind::Sad));
    }

    /// Words that begin again within that breath take it on, as a remark begins after it was named.
    #[test]
    fn words_that_go_on_after_a_gap_have_the_same_feeling() {
        let mut held = Held::new(S);
        held.asked(&spoken("happy"), S).unwrap();
        goes_on(&mut held, (S, 3 * S), Around::default());
        goes_on(&mut held, (3 * S, 20 * S), TALKS);
        assert_eq!(kind(&held), Some(FeltKind::Happy));
        assert_eq!(held.felt().unwrap().since_us, Some(S));
        goes_on(&mut held, (20 * S, 25 * S), Around::default());
        assert_eq!(kind(&held), None);
    }

    /// A calm remark is named before its first word too, and what the thinking feels waits for its last.
    #[test]
    fn a_calm_remark_is_calm_from_its_first_word() {
        let mut held = Held::new(S);
        assert_eq!(held.asked(&spoken("calm"), S), Ok(None));
        goes_on(&mut held, (S, 3 * S), Around::default());
        goes_on(&mut held, (3 * S, 10 * S), TALKS);
        assert!(!mind(&mut held, "playful", "small", "t-1", 10 * S));
        goes_on(&mut held, (10 * S, 20 * S), TALKS);
        assert_eq!(kind(&held), None);
        goes_on(&mut held, (20 * S, 21 * S), Around::default());
        assert_eq!(kind(&held), Some(FeltKind::Playful));
        // One that was named and never said holds nothing back for longer than a breath.
        let mut held = Held::new(S);
        held.asked(&spoken("calm"), S).unwrap();
        assert!(!mind(&mut held, "playful", "small", "t-1", 2 * S));
        goes_on(&mut held, (2 * S, 12 * S), Around::default());
        assert!(held.calm_words.is_none());
    }

    /// While somebody speaks into its words they stand still.
    const STANDS: Around = Around {
        talks: false,
        says: false,
        stands: true,
        ..TALKS
    };

    /// Somebody speaks into what it says: it listens to them, and what it says goes on with the feeling it had, whoever
    /// named that, and as often as they do it. A calm answer goes on calm. A cough has no line.
    #[test]
    fn what_is_said_goes_on_with_its_feeling_after_somebody_spoke_into_it() {
        for (named, line) in [
            ("happy", true),
            ("happy", false),
            ("calm", true),
            ("calm", false),
        ] {
            let mut held = Held::new(S);
            held.asked(&spoken(named), S).unwrap();
            let feels = held.felt().cloned();
            goes_on(&mut held, (S, 5 * S), TALKS);
            for (at, id) in [(5, "l-2"), (9, "l-3"), (13, "l-4")] {
                let line = line.then_some((id, Some(at * S)));
                // The line may be told a moment before its voice stands still.
                goes_on(
                    &mut held,
                    (at * S, at * S + S / 10),
                    Around { line, ..TALKS },
                );
                goes_on(
                    &mut held,
                    (at * S + S / 10, at * S + 2 * S),
                    Around { line, ..STANDS },
                );
                assert_eq!(kind(&held), None, "it listens");
                assert!(!mind(&mut held, "sad", "small", "t-1", at * S + 2 * S));
                assert_eq!(kind(&held), None, "the thinking's waits");
                // With its first sound.
                held.lives(Around { line, ..TALKS }, at * S + 2 * S);
                held.tick(at * S + 2 * S);
                assert_eq!(
                    held.felt().map(|felt| felt.kind),
                    feels.as_ref().map(|felt| felt.kind)
                );
                assert_eq!(
                    held.felt().and_then(|felt| felt.since_us),
                    feels.as_ref().and_then(|felt| felt.since_us)
                );
                goes_on(
                    &mut held,
                    (at * S + 2 * S, at * S + 4 * S),
                    Around { line, ..TALKS },
                );
            }
        }
    }

    /// The line was for the lamp, or they stopped it: what it said is over, and its feeling with it. Also where it was
    /// ended before it stood still.
    #[test]
    fn a_feeling_set_aside_goes_with_the_words_that_end() {
        let line = Some(("l-2", Some(5 * S)));
        let thinks = Around {
            talks: true,
            ..Around::default()
        };
        for stood in [true, false] {
            for after in [Around::default(), thinks] {
                let mut held = Held::new(S);
                held.asked(&spoken("happy"), S).unwrap();
                goes_on(&mut held, (S, 5 * S), TALKS);
                goes_on(&mut held, (5 * S, 5 * S + S / 10), Around { line, ..TALKS });
                if stood {
                    goes_on(
                        &mut held,
                        (5 * S + S / 10, 7 * S),
                        Around { line, ..STANDS },
                    );
                }
                goes_on(&mut held, (7 * S, 8 * S), Around { line, ..after });
                assert_eq!(kind(&held), None, "{stood} {after:?}");
                goes_on(&mut held, (8 * S, 9 * S), Around { line, ..TALKS });
                assert_eq!(kind(&held), None, "the next words have their own");
                held.asked(&spoken("sad"), 9 * S).unwrap();
                goes_on(&mut held, (9 * S, 12 * S), Around { line, ..TALKS });
                assert_eq!(kind(&held), Some(FeltKind::Sad));
            }
        }
    }

    /// An act with a beat goes on after the words: the feeling stays with it, and goes with its end, or a breath after the words
    /// where that is later. A short act takes nothing away.
    #[test]
    fn a_feeling_stays_for_as_long_as_its_act() {
        let acts = Around {
            acts: true,
            ..Around::default()
        };
        let breath = crate::glow::breath_us(FeltKind::Happy.dials());
        for (act_us, ends_us) in [(9 * S, 9 * S), (2 * S, breath)] {
            let mut held = Held::new(S);
            held.asked(&spoken("happy"), S).unwrap();
            goes_on(&mut held, (S, 10 * S), TALKS);
            goes_on(&mut held, (10 * S, 10 * S + act_us), acts);
            assert_eq!(kind(&held), Some(FeltKind::Happy), "{act_us}");
            let over = 10 * S + ends_us;
            if act_us < ends_us {
                let until = (10 * S + act_us, over - S / 10);
                goes_on(&mut held, until, Around::default());
                assert_eq!(kind(&held), Some(FeltKind::Happy));
            }
            goes_on(&mut held, (over, over + S / 10), Around::default());
            assert_eq!(kind(&held), None, "{act_us}");
        }
    }

    /// Somebody begins to speak to it: it lets go and listens, whoever named the feeling. The same line going on, or
    /// over, does nothing to the answer to it.
    #[test]
    fn a_line_begun_ends_what_it_felt() {
        for talk in [true, false] {
            let mut held = Held::new(S);
            if talk {
                held.asked(&spoken("happy"), S).unwrap();
            } else {
                assert!(mind(&mut held, "happy", "small", "t-1", S));
                assert!(!mind(&mut held, "sad", "small", "t-2", 2 * S));
            }
            let line = Around {
                line: Some(("l-2", Some(3 * S))),
                ..Around::default()
            };
            goes_on(&mut held, (3 * S, 4 * S), line);
            assert_eq!(kind(&held), None);
            held.asked(&spoken("curious"), 4 * S).unwrap();
            goes_on(
                &mut held,
                (4 * S, 9 * S),
                Around {
                    line: line.line,
                    ..TALKS
                },
            );
            assert_eq!(kind(&held), Some(FeltKind::Curious));
        }
    }

    /// The world tells a line late, once the answer to it is felt: it began before, so the answer keeps its feeling. The next
    /// one, begun after, ends it.
    #[test]
    fn a_line_told_late_does_not_end_the_feeling_of_its_own_answer() {
        let mut held = Held::new(S);
        held.asked(&spoken("happy"), 5 * S).unwrap();
        let line = |id, began| Around {
            talks: true,
            line: Some((id, Some(began))),
            ..Around::default()
        };
        goes_on(&mut held, (5 * S, 6 * S), line("l-2", 3 * S));
        assert_eq!(kind(&held), Some(FeltKind::Happy));
        goes_on(&mut held, (6 * S, 7 * S), line("l-3", 6 * S));
        assert_eq!(kind(&held), None);
    }

    /// The thinking names a feeling at each step. The same one again is no news; a stronger one is, and one after a line,
    /// after somebody came, after calm or after another feeling.
    #[test]
    fn the_same_name_with_nothing_new_keeps_nothing_alive() {
        let begins = |news: &dyn Fn(&mut Held)| {
            let mut held = Held::new(S);
            let there = |someone| Around {
                someone: Some(someone),
                ..Around::default()
            };
            held.lives(there(false), S);
            for at in 1..30 {
                goes_on(&mut held, (at * S, at * S + S), there(false));
                let _ = held.asked(&ask(json!({"id": "t", "kind": "sad"})), at * S + S);
            }
            assert_eq!(kind(&held), None);
            news(&mut held);
            let _ = held.asked(&ask(json!({"id": "t-9", "kind": "sad"})), 40 * S);
            kind(&held) == Some(FeltKind::Sad)
        };
        assert!(!begins(&|_| ()));
        assert!(!begins(&|held| held.lives(Around::default(), 35 * S)));
        assert!(begins(&|held| {
            let line = Some(("l-3", None));
            held.lives(
                Around {
                    line,
                    ..Around::default()
                },
                35 * S,
            );
        }));
        assert!(begins(&|held| {
            let someone = Some(true);
            held.lives(
                Around {
                    someone,
                    ..Around::default()
                },
                35 * S,
            );
        }));
        assert!(begins(&|held| {
            assert!(mind(held, "calm", "small", "t-5", 35 * S));
        }));
        assert!(begins(&|held| {
            assert!(mind(held, "happy", "small", "t-5", 32 * S));
        }));
        let mut held = Held::new(S);
        assert!(mind(&mut held, "sad", "small", "t-1", S));
        held.tick(20 * S);
        let again = ask(json!({"id": "t-2", "kind": "sad"}));
        assert_eq!(held.asked(&again, 21 * S), Err(FELT_ALREADY));
        assert!(mind(&mut held, "sad", "medium", "t-3", 22 * S));
    }

    /// A line that says what a thought felt already goes on with it: the same feeling, since the same time, and the line's.
    #[test]
    fn a_line_goes_on_with_what_a_thought_felt() {
        let mut held = Held::new(S);
        assert!(mind(&mut held, "sad", "small", "t-1", S));
        assert_eq!(held.asked(&spoken("sad"), 9 * S), Ok(Some("t-1".into())));
        goes_on(&mut held, (9 * S, 40 * S), TALKS);
        let felt = held.felt().unwrap();
        assert_eq!((felt.since_us, felt.by_talk), (Some(S), true));
        goes_on(&mut held, (40 * S, 50 * S), Around::default());
        assert_eq!(kind(&held), None);
    }

    /// Most of what the lamp says is said calmly. Then the ring is calm too, whatever the thinking felt before, and what it
    /// feels meanwhile waits for the last word.
    #[test]
    fn what_is_said_calmly_is_calm_in_the_ring_too() {
        let mut held = Held::new(S);
        assert!(mind(&mut held, "curious", "small", "t-1", S));
        goes_on(&mut held, (S, 2 * S), TALKS);
        assert_eq!(held.asked(&spoken("calm"), 2 * S), Ok(None));
        assert_eq!(kind(&held), None);
        for at in 3..9 {
            assert!(!mind(&mut held, "playful", "small", "t-2", at * S));
            // Its own calm in between changes nothing of that.
            assert!(mind(&mut held, "calm", "small", "t-3", at * S));
            assert!(!mind(&mut held, "playful", "small", "t-4", at * S));
            goes_on(&mut held, (at * S, at * S + S), TALKS);
            assert_eq!(kind(&held), None, "{at}");
        }
        goes_on(&mut held, (9 * S, 10 * S), Around::default());
        assert_eq!(
            kind(&held),
            Some(FeltKind::Playful),
            "the last word is said"
        );
        // The same words may turn: a feeling of the talk's own comes at once.
        let mut held = Held::new(S);
        held.asked(&spoken("calm"), S).unwrap();
        goes_on(&mut held, (S, 2 * S), TALKS);
        held.asked(&spoken("sad"), 2 * S).unwrap();
        assert_eq!(kind(&held), Some(FeltKind::Sad));
    }

    /// A feeling of the thinking's has no words: it is one breath, 10 s for sadness, and 5 s, its move's time, for joy.
    #[test]
    fn a_thoughts_feeling_is_one_breath_and_naming_it_again_makes_it_no_longer() {
        for (name, lasts_us) in [("happy", FELT_STAYS_US), ("sad", 9_960_000)] {
            let mut held = Held::new(S);
            assert!(mind(&mut held, name, "small", "t-1", 10 * S));
            assert!(!mind(&mut held, "curious", "small", "t-2", 14 * S));
            assert!(
                mind(&mut held, name, "small", "t-3", 14 * S),
                "it waits no more"
            );
            held.tick(10 * S + lasts_us - 1);
            assert!(kind(&held).is_some(), "{name}");
            held.tick(10 * S + lasts_us);
            assert_eq!(kind(&held), None, "{name}");
        }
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
            assert_eq!(felt.until_us, since * S + FELT_STAYS_US);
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
