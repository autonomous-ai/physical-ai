//! The feeling in the ring, beside the head's (Brain v3, `docs/brain-v3.md`,
//! the amygdala's row: "The feeling shows at once in the light and the
//! head"). One planner has two outputs: what `feeling.rs` shows in the head,
//! this asks of the ring in the same tick, on `light/request`.
//!
//! The ring never shows a feeling alone. A glow begins only while the head
//! shows the feeling and
//! is renewed only while the head may go on. After a nod or a thought it
//! comes back with the head. Each ask holds for
//! [`HOLDS_US`], the time the head takes to go back, so a glow no longer
//! renewed is gone about when the head is, with nothing to take back.
//!
//! The ring reads the same dials as the head and the breath ([`over`]; the
//! living lamp, #12872): as bright as the feeling is tall, as quick as it has
//! energy, and from cool white to warm amber with its warmth.
//!
//! **The person's light comes first.** Their work light is theirs: a feeling
//! may lift or warm it for one ask's time ([`HOLDS_US`]), and never dims it, breathes in it
//! or gives it another colour. A low light is the lamp's own: there the glow
//! lasts as long as the feeling does. Nothing shows over a light they put
//! out, and a person who changes their light has it back until the lamp feels
//! something anew. It asks at `idle`, under every app's light.
use pai_msgs::{Claim, Dials, Light, LightPattern, LightRequest, PatternKind, Priority};

/// The asker's name in its claim. It names no feeling: the bus is read by
/// others, and what the lamp feels stays with Mood (#1671).
pub const SOURCE: &str = "expression";
/// One ask holds this long: as long as the head takes to go back.
pub const HOLDS_US: u64 = crate::feeling::OUT_US;
/// It is renewed this often.
pub const RENEW_US: u64 = 500_000;
/// The brightest a person's light is and still the lamp's own to breathe in; above it they work by
/// it.
pub const LOW: u8 = 2;
/// The levels a feeling adds to a low light, sunk, at rest and at its tallest.
const LEVELS: [f32; 3] = [-2.0, 0.0, 2.0];
/// One breath of the ring with no energy, at rest and with all of it, in ms. The quickest is the
/// quickest a breath may be (`LightPattern::BREATHE_MS`).
const BREATH_MS: [f32; 3] = [12_000.0, 5_200.0, 4_000.0];

/// The light of a feeling made of `felt` over the person's: `None` where there is none to
/// see, or their light is off.
pub fn over(felt: Dials, person: &Light) -> Option<(Light, Option<LightPattern>)> {
    if !person.on {
        return None;
    }
    let own = person.level <= LOW;
    let more = Dials::along(felt.height(), LEVELS).round() as i8;
    let level = person
        .level
        .saturating_add_signed(if own { more } else { more.clamp(0, 1) })
        .clamp(1, Light::BRIGHTEST);
    // White and warm are nobody's choice of a colour: any other stays.
    let colour = match person.colour.as_str() {
        "white" if felt.warmth > 0.0 => "warm",
        "warm" if own && felt.warmth < 0.0 => "white",
        chosen => chosen,
    };
    let light = Light {
        on: true,
        colour: colour.to_owned(),
        level,
    };
    // Down to their own level, or one under what it glows at where that is no higher.
    let pattern = (own && level > 1).then(|| LightPattern {
        kind: PatternKind::Breathe,
        period_ms: Dials::along(felt.energy, BREATH_MS) as u32,
        low: person.level.min(level - 1),
    });
    (light != *person || pattern.is_some()).then_some((light, pattern))
}

/// The ring eases into it over the time the head takes to come in, from the least a fade may be.
/// Over a light they work by it takes that least: one ask is all, and a slower ease would be let go
/// before anybody saw it.
fn fade_ms(felt: Dials, person: &Light) -> u32 {
    let least = *LightRequest::FADE_MS.start();
    if person.level > LOW {
        return least;
    }
    let in_ms = (crate::feeling::look(felt).in_us / 1_000) as u32;
    in_ms.max(least)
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
    /// When it is next asked again.
    renew_us: u64,
}

/// The feeling the ring follows, and its glow while it lasts.
#[derive(Clone, Debug, Default)]
pub struct Glow {
    felt: Option<Dials>,
    lit: Option<Lit>,
    /// The person changed their light while it glowed, or it had none to show:
    /// nothing more until another feeling.
    spent: bool,
    /// It has lifted a light they work by, and has gone on feeling something since.
    lifted: bool,
}

impl Glow {
    /// The request to publish at `now_us`, if one is due. `person` is the
    /// person's own light, `None` before anyone set one.
    pub fn step(
        &mut self,
        now_us: u64,
        clock_id: &str,
        felt: Option<Dials>,
        may: May,
        person: Option<&Light>,
    ) -> Option<LightRequest> {
        if felt != self.felt {
            self.felt = felt;
            self.lit = None;
            self.spent = false;
            self.lifted &= felt.is_some();
        }
        let felt = felt.filter(|_| !self.spent)?;
        // Before anyone set one, the light a new lamp's ring rests in.
        let first = crate::notice::at_first();
        let person = person.unwrap_or(&first);
        if self.lit.is_none() {
            if !(may.begin && may.go_on) {
                return None;
            }
            // In a lively talk one feeling follows another: their work light is lifted for the first.
            let shown = over(felt, person).filter(|_| !(self.lifted && person.level > LOW));
            let Some((light, pattern)) = shown else {
                self.spent = true;
                return None;
            };
            self.lit = Some(Lit {
                person: person.clone(),
                light,
                pattern,
                renew_us: now_us,
            });
        }
        let lit = self.lit.as_mut()?;
        if *person != lit.person {
            self.lit = None;
            self.spent = true;
            return None;
        }
        if !may.go_on {
            self.lit = None;
            return None;
        }
        if now_us < lit.renew_us {
            return None;
        }
        lit.renew_us = now_us + RENEW_US;
        // Over a light they work by, this one ask is all.
        self.spent = person.level > LOW;
        self.lifted |= self.spent;
        Some(LightRequest {
            claim: Claim {
                source: SOURCE.to_owned(),
                priority: Priority::Idle,
                clock_id: clock_id.to_owned(),
                until_us: now_us + HOLDS_US,
            },
            light: lit.light.clone(),
            pattern: lit.pattern,
            fade_ms: Some(fade_ms(felt, person)),
            pixels: None,
            id: None,
            cause: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::FeltKind;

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
        felt: Option<Dials>,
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

    /// Over every light a person may have: each is a request the ring takes, a colour they chose
    /// stays, and the ring is brighter where the head is up and dimmer where it hangs.
    #[test]
    fn every_feeling_has_a_light_that_goes_with_the_head() {
        for colour in Light::COLOURS {
            for level in 1..=Light::BRIGHTEST {
                let person = light(colour, level);
                for (kind, name) in FeltKind::NAMED {
                    let felt = kind.dials();
                    let shown = over(felt, &person);
                    let asks = run(&mut Glow::default(), 0, S, Some(felt), YES, &person);
                    assert_eq!(asks.is_empty(), shown.is_none(), "{name} {person:?}");
                    for (_, ask) in &asks {
                        ask.check().unwrap();
                    }
                    let Some((made, pattern)) = shown else {
                        continue;
                    };
                    if !["white", "warm"].contains(&colour) {
                        assert_eq!(made.colour, colour, "{name}");
                    }
                    let up = -crate::feeling::look(felt).pose.head_pitch;
                    let brighter = f64::from(made.level) - f64::from(level);
                    assert!(up * brighter >= 0.0, "{name}: {up} and {brighter}");
                    if level > LOW {
                        assert!(brighter >= 0.0 && pattern.is_none(), "{name} at work");
                        assert_eq!(asks.len(), 1, "{name}: once, for a moment");
                    }
                }
            }
        }
        let off = Light {
            on: false,
            ..light("white", 2)
        };
        for (kind, _) in FeltKind::NAMED {
            assert_eq!(over(kind.dials(), &off), None);
        }
    }

    /// Whatever shows over their work light is in well before it is let go, a slow feeling too; and a
    /// low light breathes no further down than they set it, or one level where it is dimmed.
    #[test]
    fn a_glow_is_seen_and_breathes_by_no_more_than_it_rose() {
        for (kind, name) in FeltKind::NAMED {
            let asks = |level| {
                let person = light("white", level);
                run(&mut Glow::default(), 0, S, Some(kind.dials()), YES, &person)
            };
            for (_, ask) in asks(LOW + 1) {
                assert!(
                    u64::from(ask.fade_ms.unwrap()) * 2_000 <= HOLDS_US,
                    "{name}"
                );
            }
            for (_, ask) in asks(LOW) {
                let deep = ask.pattern.map_or(0, |made| ask.light.level - made.low);
                assert!(
                    deep <= ask.light.level.abs_diff(LOW).max(1),
                    "{name}: {deep}"
                );
            }
        }
    }

    /// Over their work light a glad lamp warms it once, and leaves it alone for as long as it goes on
    /// feeling so. A sad one leaves it alone altogether.
    #[test]
    fn a_work_light_is_warmed_for_a_moment_and_never_dimmed() {
        let work = light("white", 4);
        let mut glow = Glow::default();
        let asks = run(
            &mut glow,
            0,
            60 * S,
            Some(FeltKind::Happy.dials()),
            YES,
            &work,
        );
        assert_eq!(asks.len(), 1);
        assert_eq!(asks[0].1.light, light("warm", 5));
        assert_eq!(asks[0].1.claim.until_us, HOLDS_US);
        // Another feeling straight after lifts it no more; one after a calm does.
        let amused = Some(FeltKind::Amused.dials());
        assert!(run(&mut glow, 60 * S, 70 * S, amused, YES, &work).is_empty());
        assert!(run(&mut glow, 70 * S, 71 * S, None, YES, &work).is_empty());
        assert_eq!(run(&mut glow, 71 * S, 80 * S, amused, YES, &work).len(), 1);
        let sad = Some(FeltKind::Sad.dials());
        assert!(run(&mut glow, 80 * S, 90 * S, sad, YES, &work).is_empty());
        assert_eq!(run(&mut Glow::default(), 0, S, sad, YES, &work), []);
    }

    /// Asked at once and renewed without a gap for as long as it is felt; not
    /// asked again once it isn't.
    #[test]
    fn a_feeling_glows_without_a_gap_for_as_long_as_it_is_felt() {
        let person = light("white", 2);
        let mut glow = Glow::default();
        let asks = run(
            &mut glow,
            0,
            90 * S,
            Some(FeltKind::Happy.dials()),
            YES,
            &person,
        );
        assert_eq!(asks[0].0, 0);
        for pair in asks.windows(2) {
            assert!(pair[1].0 < pair[0].1.claim.until_us, "a gap: {pair:?}");
        }
        assert!(asks.last().unwrap().1.claim.until_us > 90 * S);
        assert!(asks.iter().all(|(_, ask)| {
            ask.claim.priority == Priority::Idle && ask.claim.source == SOURCE
        }));
        assert!(run(&mut glow, 90 * S, 91 * S, None, YES, &person).is_empty());
    }

    /// It waits for the head to begin, goes on through a nod, and once the
    /// head may not go on it is asked no more: what was asked has lapsed
    /// within the head's own way back. It comes back with the head.
    #[test]
    fn the_ring_begins_with_the_head_and_ends_with_it() {
        let person = light("white", 2);
        let glad = Some(FeltKind::Happy.dials());
        let mut glow = Glow::default();
        assert!(run(&mut glow, 0, 5 * S, glad, ON_ONLY, &person).is_empty());
        assert_eq!(run(&mut glow, 5 * S, 6 * S, glad, YES, &person)[0].0, 5 * S);
        let nod = run(&mut glow, 6 * S, 8 * S, glad, ON_ONLY, &person);
        assert!(nod.len() >= 4, "{nod:?}");
        assert!(nod.last().unwrap().1.claim.until_us <= 8 * S + HOLDS_US);
        assert!(run(&mut glow, 8 * S, 9 * S, glad, NO, &person).is_empty());
        assert_eq!(
            run(&mut glow, 9 * S, 10 * S, glad, YES, &person)[0].0,
            9 * S
        );
    }

    /// The person's own change of light ends it, and a light put on after a
    /// feeling found it off is left as they set it.
    #[test]
    fn a_light_the_person_changes_is_left_alone() {
        let glad = Some(FeltKind::Happy.dials());
        let mut glow = Glow::default();
        assert!(!run(&mut glow, 0, 2 * S, glad, YES, &light("white", 2)).is_empty());
        assert!(run(&mut glow, 2 * S, 9 * S, glad, YES, &light("blue", 5)).is_empty());
        assert!(run(&mut glow, 9 * S, 12 * S, glad, YES, &light("white", 2)).is_empty());
        let mut dark = Glow::default();
        let off = Light {
            on: false,
            ..light("white", 2)
        };
        assert!(run(&mut dark, 0, S, glad, YES, &off).is_empty());
        assert!(run(&mut dark, S, 9 * S, glad, YES, &light("white", 2)).is_empty());
    }
}
