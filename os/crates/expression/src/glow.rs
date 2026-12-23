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
//! Glad and lively brighten it: the light breathes between the person's own
//! level and one above, quicker when lively. Low takes it one level down and
//! holds it still. Curious leaves it: that one is the head's. White goes one
//! step warmer with each; any other colour is one the person chose. Nothing
//! shows over a light they put out, and a person who changes their light ends
//! it. Each feeling glows once each time it is felt anew, at any hour and as
//! often as the stream feels something (the PM's rulings 2 and 5 on #12464,
//! 23 Dec: no rule of the lamp's own but the servos' limits).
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
/// How long the glow of a feeling lasts.
pub fn lasts_us(kind: FeltKind) -> u64 {
    match kind {
        FeltKind::Glad => 12_000_000,
        FeltKind::Lively => 8_000_000,
        FeltKind::Curious => 0,
        FeltKind::Low => 20_000_000,
    }
}

/// The light of a feeling over the person's: `None` where there is none to
/// see: their light off, low over the dimmest light, or curious.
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
    let brighter = |period_ms| {
        let high = (person.level + 1).clamp(2, Light::BRIGHTEST);
        Some((
            light(high),
            Some(LightPattern {
                kind: PatternKind::Breathe,
                period_ms,
                low: high - 1,
            }),
        ))
    };
    match kind {
        FeltKind::Glad => brighter(6_000),
        FeltKind::Lively => brighter(4_000),
        FeltKind::Curious => None,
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
}

impl Glow {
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
    const ALL: [FeltKind; 4] = [
        FeltKind::Glad,
        FeltKind::Lively,
        FeltKind::Curious,
        FeltKind::Low,
    ];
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

    /// Glad and lively brighten every light by a level, but the brightest,
    /// which breathes down from itself; low takes one off; curious leaves
    /// it. Never a colour the person didn't have but white's one step to
    /// warm, and each one a request the ring takes.
    #[test]
    fn glad_and_lively_brighten_the_light_and_low_dims_it() {
        for colour in ["white", "warm", "blue", "orange"] {
            for level in 1..=5 {
                for kind in ALL {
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
                        assert!(kind == FeltKind::Curious || (kind == FeltKind::Low && level == 1));
                        continue;
                    };
                    assert!(made.on);
                    assert_eq!(made.colour, warmed);
                    let breath = pattern.map(|breath| (breath.period_ms, breath.low));
                    let high = (level + 1).min(5);
                    match kind {
                        FeltKind::Low => assert_eq!((made.level, breath), (level - 1, None)),
                        FeltKind::Glad => {
                            assert_eq!((made.level, breath), (high, Some((6_000, high - 1))));
                        }
                        FeltKind::Lively => {
                            assert_eq!((made.level, breath), (high, Some((4_000, high - 1))));
                        }
                        FeltKind::Curious => unreachable!("it has no light"),
                    }
                }
            }
        }
        let off = Light {
            on: false,
            ..light("white", 3)
        };
        for kind in ALL {
            assert_eq!(over(kind, &off), None);
        }
    }

    /// Asked at once, renewed without a gap, never past its end, and once
    /// for a feeling the lamp goes on feeling. Felt anew, it glows again at
    /// once.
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
        // The lamp stops feeling it, then feels it again.
        assert!(run(&mut glow, 90 * S, 91 * S, None, YES, &person).is_empty());
        let later = 91 * S;
        let glad = Some(FeltKind::Glad);
        let again = run(&mut glow, later, later + S, glad, YES, &person);
        assert_eq!(again[0].0, later);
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
}
