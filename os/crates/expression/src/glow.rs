//! The feeling in the ring, beside the head's (Brain v3, `docs/brain-v3.md`,
//! the amygdala's row: "The feeling shows at once in the light and the
//! head"). One planner has two outputs: what `feeling.rs` shows in the head,
//! this asks of the ring in the same tick, on `light/request`.
//!
//! The ring never shows a feeling alone. A glow begins only while the head
//! shows the feeling (lively, which has no pose, while the head might), and
//! is renewed only while the head may go on. Each ask holds for
//! [`HOLDS_US`], the time the head takes to go back, so a glow no longer
//! renewed is gone about when the head is, with nothing to take back.
//!
//! The lights are the skill `feelings`' authored ones: one step warmer, and
//! one level down, breathing or steady. Never brighter than the person's
//! light, and nothing over a light they put out. A person who changes their
//! light ends it. Each feeling glows once, however long Mood goes on feeling
//! it, and none glows at night ([`QUIET`]). The head's small pose shows every
//! feeling; the ring keeps the skill's limits ([`rests_us`], [`AN_HOUR`],
//! [`A_DAY`]), so in a lively room it doesn't read as a notification light.
use pai_msgs::{Claim, FeltKind, Light, LightPattern, LightRequest, PatternKind, Priority};

/// The asker's name in its claim. It names no feeling: the bus is read by
/// others, and what the lamp feels stays with Mood (#1671).
pub const SOURCE: &str = "expression";
/// One ask holds this long: as long as the head takes to go back.
pub const HOLDS_US: u64 = crate::feeling::OUT_US;
/// It is renewed this often.
pub const RENEW_US: u64 = 500_000;
/// The ring eases into it over the time the head takes to come in.
pub const FADE_MS: u32 = (crate::feeling::IN_US / 1_000) as u32;
/// No glow from 21:00 until 08:00, in minutes since local midnight: the
/// skill's own quiet hours. With no time of day known, none either.
pub const QUIET: (u16, u16) = (21 * 60, 8 * 60);

/// At most this many glows in any hour, all feelings together.
pub const AN_HOUR: usize = 2;
/// And this many in any 24 hours.
pub const A_DAY: usize = 6;
const HOUR_US: u64 = 3_600_000_000;
const DAY_US: u64 = 24 * HOUR_US;

/// How long after a glow of a feeling began the same one may glow again.
pub fn rests_us(kind: FeltKind) -> u64 {
    match kind {
        FeltKind::Glad => 20 * 60_000_000,
        FeltKind::Lively | FeltKind::Low => 30 * 60_000_000,
    }
}

/// How long the glow of a feeling lasts.
pub fn lasts_us(kind: FeltKind) -> u64 {
    match kind {
        FeltKind::Glad => 12_000_000,
        FeltKind::Lively => 8_000_000,
        FeltKind::Low => 20_000_000,
    }
}

/// Whether the ring may glow at this minute of the local day.
pub fn by_day(minute: Option<u16>) -> bool {
    minute.is_some_and(|minute| minute >= QUIET.1 && minute < QUIET.0)
}

/// The light of a feeling over the person's: `None` where there is none to
/// see, their light off or already at its dimmest and warmest.
pub fn over(kind: FeltKind, person: &Light) -> Option<(Light, Option<LightPattern>)> {
    if !person.on {
        return None;
    }
    // White has one step warmer; any other colour is one the person chose.
    let colour = if person.colour == "white" {
        "warm"
    } else {
        person.colour.as_str()
    };
    let light = |level| Light {
        on: true,
        colour: colour.to_owned(),
        level,
    };
    let breath = |period_ms| match person.level {
        // No level under it to breathe down to: the warmth alone.
        0 | 1 => (colour != person.colour).then(|| (light(person.level), None)),
        level => Some((
            light(level),
            Some(LightPattern {
                kind: PatternKind::Breathe,
                period_ms,
                low: level - 1,
            }),
        )),
    };
    match kind {
        FeltKind::Glad => breath(6_000),
        FeltKind::Lively => breath(4_000),
        FeltKind::Low => (person.level > 1).then(|| (light(person.level - 1), None)),
    }
}

/// What the planner allows the ring this tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct May {
    /// The lamp rests and the head shows the feeling.
    pub begin: bool,
    /// The head may go on showing it.
    pub go_on: bool,
}

#[derive(Clone, Debug)]
struct Lit {
    /// The person's light it was made over.
    person: Light,
    light: Light,
    pattern: Option<LightPattern>,
    until_us: u64,
    /// When it is next asked again.
    renew_us: u64,
}

/// The feeling the ring follows, and its glow while it lasts.
#[derive(Clone, Debug, Default)]
pub struct Glow {
    felt: Option<FeltKind>,
    lit: Option<Lit>,
    /// This feeling has had its glow, or had none to show.
    spent: bool,
    /// The glows of the last 24 hours, each when it began: [`A_DAY`] at most.
    /// A restart forgets them.
    began: Vec<(FeltKind, u64)>,
}

impl Glow {
    /// Whether the limits leave room for a glow of `kind` now.
    fn has_room(&mut self, kind: FeltKind, now_us: u64) -> bool {
        self.began
            .retain(|(_, at_us)| now_us.saturating_sub(*at_us) < DAY_US);
        let since = |at_us: u64| now_us.saturating_sub(at_us);
        let this_hour = self
            .began
            .iter()
            .filter(|(_, at_us)| since(*at_us) < HOUR_US)
            .count();
        self.began.len() < A_DAY
            && this_hour < AN_HOUR
            && !self
                .began
                .iter()
                .any(|(shown, at_us)| *shown == kind && since(*at_us) < rests_us(kind))
    }

    /// The request to publish at `now_us`, if one is due. `person` is the
    /// person's own light, `None` while it isn't known.
    pub fn step(
        &mut self,
        now_us: u64,
        clock_id: &str,
        felt: Option<FeltKind>,
        may: May,
        person: Option<&Light>,
    ) -> Option<LightRequest> {
        if felt != self.felt {
            self.felt = felt;
            self.lit = None;
            self.spent = false;
        }
        let kind = felt.filter(|_| !self.spent)?;
        let person = person?;
        if self.lit.is_none() {
            if !(may.begin && may.go_on) {
                return None;
            }
            let Some((light, pattern)) = over(kind, person) else {
                self.spent = true;
                return None;
            };
            // One felt too soon is passed over, never shown late.
            if !self.has_room(kind, now_us) {
                self.spent = true;
                return None;
            }
            self.began.push((kind, now_us));
            self.lit = Some(Lit {
                person: person.clone(),
                light,
                pattern,
                until_us: now_us + lasts_us(kind),
                renew_us: now_us,
            });
        }
        let lit = self.lit.as_mut()?;
        if !may.go_on || *person != lit.person || now_us >= lit.until_us {
            self.lit = None;
            self.spent = true;
            return None;
        }
        if now_us < lit.renew_us {
            return None;
        }
        lit.renew_us = now_us + RENEW_US;
        Some(LightRequest {
            claim: Claim {
                source: SOURCE.to_owned(),
                priority: Priority::Idle,
                clock_id: clock_id.to_owned(),
                until_us: (now_us + HOLDS_US).min(lit.until_us),
            },
            light: lit.light.clone(),
            pattern: lit.pattern,
            fade_ms: Some(FADE_MS),
            pixels: None,
            id: None,
            cause: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: u64 = 1_000_000;
    const YES: May = May {
        begin: true,
        go_on: true,
    };
    const ON_ONLY: May = May {
        begin: false,
        go_on: true,
    };
    const NO: May = May {
        begin: false,
        go_on: false,
    };

    fn light(colour: &str, level: u8) -> Light {
        Light::new(true, colour, level).unwrap()
    }

    /// Steps of 20 ms, as the planner's, over `[from, to)`: when each ask
    /// was made, and the ask.
    fn run(
        glow: &mut Glow,
        from: u64,
        to: u64,
        felt: Option<FeltKind>,
        may: May,
        person: &Light,
    ) -> Vec<(u64, LightRequest)> {
        (from..to)
            .step_by(20_000)
            .filter_map(|now| {
                glow.step(now, "boot", felt, may, Some(person))
                    .map(|ask| (now, ask))
            })
            .collect()
    }

    /// The skill `feelings`' own lights, for every colour and level: never
    /// brighter than the person's, never a colour they didn't have but
    /// white's one step to warm, and each one a request the ring takes.
    #[test]
    fn each_feeling_is_warmer_and_never_brighter_than_the_persons_light() {
        for colour in ["white", "warm", "blue", "orange"] {
            for level in 1..=5 {
                for kind in [FeltKind::Glad, FeltKind::Lively, FeltKind::Low] {
                    let person = light(colour, level);
                    let warmed = if colour == "white" { "warm" } else { colour };
                    let shown = over(kind, &person);
                    let mut glow = Glow::default();
                    let asks = run(&mut glow, 0, S, Some(kind), YES, &person);
                    assert_eq!(asks.is_empty(), shown.is_none(), "{kind:?} {person:?}");
                    for (_, ask) in &asks {
                        ask.check().unwrap();
                    }
                    let Some((made, pattern)) = shown else {
                        assert!(level == 1 && (kind == FeltKind::Low || colour != "white"));
                        continue;
                    };
                    assert!(made.on && made.level <= level, "{kind:?} {person:?}");
                    assert_eq!(made.colour, warmed);
                    let breath = pattern.map(|breath| (breath.period_ms, breath.low));
                    match (kind, level) {
                        (FeltKind::Low, _) => assert_eq!((made.level, breath), (level - 1, None)),
                        (_, 1) => assert_eq!((made.level, breath), (1, None)),
                        (FeltKind::Glad, _) => assert_eq!(breath, Some((6_000, level - 1))),
                        (FeltKind::Lively, _) => assert_eq!(breath, Some((4_000, level - 1))),
                    }
                }
            }
        }
        let off = Light {
            on: false,
            ..light("white", 3)
        };
        for kind in [FeltKind::Glad, FeltKind::Lively, FeltKind::Low] {
            assert_eq!(over(kind, &off), None);
        }
    }

    /// Asked at once, renewed without a gap, never past its end, and once
    /// for a feeling Mood goes on feeling. Felt again after its rest, it
    /// glows again.
    #[test]
    fn a_feeling_glows_once_renewed_without_a_gap_until_its_end() {
        let person = light("white", 3);
        let mut glow = Glow::default();
        let asks = run(&mut glow, 0, 90 * S, Some(FeltKind::Glad), YES, &person);
        assert_eq!(asks[0].0, 0);
        for pair in asks.windows(2) {
            assert!(pair[1].0 < pair[0].1.claim.until_us, "a gap: {pair:?}");
        }
        let end = lasts_us(FeltKind::Glad);
        assert!(asks.iter().all(|(_, ask)| ask.claim.until_us <= end));
        assert_eq!(asks.last().unwrap().1.claim.until_us, end);
        assert!(asks.iter().all(|(_, ask)| {
            ask.claim.priority == Priority::Idle && ask.claim.source == SOURCE
        }));
        // Mood stops, then feels it again.
        assert!(run(&mut glow, 90 * S, 91 * S, None, YES, &person).is_empty());
        let later = rests_us(FeltKind::Glad);
        let glad = Some(FeltKind::Glad);
        let again = run(&mut glow, later, later + S, glad, YES, &person);
        assert_eq!(again[0].0, later);
    }

    /// One feeling, felt for 90 s from `at`: whether the ring showed it.
    fn felt_at(glow: &mut Glow, at: u64, kind: FeltKind) -> bool {
        let person = light("white", 3);
        let shown = run(glow, at, at + 90 * S, Some(kind), YES, &person);
        assert!(run(glow, at + 90 * S, at + 91 * S, None, YES, &person).is_empty());
        !shown.is_empty()
    }

    /// The skill's limits: glad five minutes after glad is passed over, and
    /// not shown late when its rest ends; the third in an hour is too,
    /// whatever it is.
    #[test]
    fn a_feeling_felt_again_too_soon_is_passed_over() {
        const MIN: u64 = 60 * S;
        use FeltKind::{Glad, Lively, Low};
        let mut glow = Glow::default();
        assert!(felt_at(&mut glow, 0, Glad));
        assert!(!felt_at(&mut glow, 5 * MIN, Glad));
        // Felt from just before its rest ends until after it.
        assert!(!felt_at(&mut glow, 19 * MIN + 30 * S, Glad));
        assert!(felt_at(&mut glow, 25 * MIN, Low));
        assert!(
            !felt_at(&mut glow, 40 * MIN, Lively),
            "the third in an hour"
        );
        assert!(!felt_at(&mut glow, 58 * MIN, Glad), "still the third");
        assert!(felt_at(&mut glow, 60 * MIN, Lively));
        // What was passed over is not counted: low's hour is over at 85.
        assert!(felt_at(&mut glow, 85 * MIN, Glad));
        for kind in [Lively, Low] {
            let mut glow = Glow::default();
            assert!(felt_at(&mut glow, 0, kind));
            assert!(!felt_at(&mut glow, 28 * MIN, kind), "{kind:?}");
            assert!(felt_at(&mut glow, 30 * MIN, kind), "{kind:?}");
        }
    }

    /// A lamp that feels something every ten minutes, two days long.
    #[test]
    fn a_lively_day_has_six_glows_at_most() {
        const EVERY: u64 = 600 * S;
        let mut glow = Glow::default();
        let person = light("white", 3);
        let mut began = Vec::new();
        for (at, kind) in (0..288).map(|turn| turn * EVERY).zip(
            [FeltKind::Glad, FeltKind::Low, FeltKind::Lively]
                .into_iter()
                .cycle(),
        ) {
            if glow
                .step(at, "boot", Some(kind), YES, Some(&person))
                .is_some()
            {
                began.push(at);
            }
            glow.step(at + 90 * S, "boot", None, YES, Some(&person));
        }
        assert_eq!(began.len(), 2 * A_DAY);
        for day in began.windows(A_DAY + 1) {
            assert!(day[A_DAY] - day[0] >= DAY_US, "{day:?}");
        }
        for hour in began.windows(AN_HOUR + 1) {
            assert!(hour[AN_HOUR] - hour[0] >= HOUR_US, "{hour:?}");
        }
    }

    /// It waits for the head to begin, goes on through a nod, and once the
    /// head may not go on it is asked no more: what was asked has lapsed
    /// within the head's own way back, and it doesn't come back.
    #[test]
    fn the_ring_begins_with_the_head_and_ends_with_it() {
        let person = light("white", 3);
        let glad = Some(FeltKind::Glad);
        let mut glow = Glow::default();
        assert!(run(&mut glow, 0, 5 * S, glad, ON_ONLY, &person).is_empty());
        assert_eq!(run(&mut glow, 5 * S, 6 * S, glad, YES, &person)[0].0, 5 * S);
        let nod = run(&mut glow, 6 * S, 8 * S, glad, ON_ONLY, &person);
        assert!(nod.len() >= 4, "{nod:?}");
        assert!(nod.last().unwrap().1.claim.until_us <= 8 * S + HOLDS_US);
        assert!(run(&mut glow, 8 * S, 9 * S, glad, NO, &person).is_empty());
        assert!(run(&mut glow, 9 * S, 30 * S, glad, YES, &person).is_empty());
    }

    /// The person's own change of light ends it, and a light put on after a
    /// feeling found it off is left as they set it.
    #[test]
    fn a_light_the_person_changes_is_left_alone() {
        let glad = Some(FeltKind::Glad);
        let mut glow = Glow::default();
        assert!(!run(&mut glow, 0, 2 * S, glad, YES, &light("white", 3)).is_empty());
        assert!(run(&mut glow, 2 * S, 9 * S, glad, YES, &light("blue", 5)).is_empty());
        assert!(run(&mut glow, 9 * S, 12 * S, glad, YES, &light("white", 3)).is_empty());
        let mut dark = Glow::default();
        let off = Light {
            on: false,
            ..light("white", 3)
        };
        assert!(run(&mut dark, 0, S, glad, YES, &off).is_empty());
        assert!(run(&mut dark, S, 9 * S, glad, YES, &light("white", 3)).is_empty());
    }

    #[test]
    fn no_glow_at_night_or_with_no_time_known() {
        for (minute, may) in [
            (None, false),
            (Some(0), false),
            (Some(8 * 60 - 1), false),
            (Some(8 * 60), true),
            (Some(21 * 60 - 1), true),
            (Some(21 * 60), false),
        ] {
            assert_eq!(by_day(minute), may, "{minute:?}");
        }
    }
}
