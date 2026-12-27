//! Who was here, and when, as the talk is told it: one line for each stay, with whose it was.
//!
//! The world tells single events: somebody arrived, a face came into view, everyone left. Of a visitor who had gone
//! again the talk read just that, and nothing that it had been somebody else: "Did anybody come by while I was out?"
//! was answered "Nope, just you" with the visit in its own list, 33 of 36 not right. Told as stays, 32 of 36
//! (our Qwen, 27 Dec, #13006; `os/tools/brain-counts/hour/visits.py`).
//!
//! - **Whose** is by the very face or by memory's id for it, as `pai-world` wrote it with the event. A face the lamp
//!   didn't know is somebody it didn't recognise, which may be the one speaking, badly seen: never "somebody else".
//! - **A name** only as memory has it, and only to somebody whom the lamp knows, or in a private room.
//! - **What it didn't see** is told as that: the slide shut in the middle of a stay ends what is known of it.
use crate::lately::Told;
use crate::now::for_how_long;
use crate::{Mind, Sayer, number_of, person_with};
use pai_msgs::{WorldEventKind, WorldHappened};
use std::collections::HashMap;

/// The names memory has, by its ids.
pub(crate) type Names = HashMap<String, String>;

const THEM: &str = "the one speaking to you now";

/// Which events are told as stays, and not once more by themselves.
pub(crate) fn is_of_a_stay(kind: WorldEventKind) -> bool {
    use WorldEventKind::{Arrived, FaceCame, FaceGone, Known, Left};
    matches!(kind, Arrived | FaceCame | FaceGone | Known | Left)
}

/// How a stay ended, as far as it was seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Until {
    Here,
    Gone(u64),
    /// The eyes were shut then.
    Shut(u64),
}

/// One face in a stay, from when to when it was in view.
#[derive(Clone, Debug)]
struct Seen {
    n: u64,
    person: Option<String>,
    from_us: Option<u64>,
    to_us: Option<u64>,
}

/// Somebody at the lamp, from their coming to their leaving, with every face seen meanwhile.
#[derive(Clone, Debug)]
struct Stay {
    /// None when the list no longer has their coming.
    from_us: Option<u64>,
    until: Until,
    faces: Vec<Seen>,
    /// A face was seen of which nobody says which one it was.
    some_face: bool,
}

/// Whom a line of a stay is about.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Whose {
    Theirs,
    Known(String),
    /// Nobody the lamp knows, or nobody it can tell.
    Unknown,
    /// The same, in view beside the one speaking now.
    Another,
    /// Heard or felt, and no face seen.
    Unseen,
}

fn stays(list: &WorldHappened, told: &Told<'_>) -> Vec<Stay> {
    use WorldEventKind as K;
    let mut all: Vec<Stay> = Vec::new();
    let mut open = false;
    for entry in (list.entries.iter()).filter(|entry| entry.at_us > told.forgot_us) {
        let of_a_face = is_of_a_stay(entry.kind) && !matches!(entry.kind, K::Arrived | K::Left);
        // Its number; from an older world by its passing id, while it is in view.
        let n = (entry.face.map(|face| face.n))
            .or_else(|| number_of(entry.r#ref.as_deref(), told.world))
            .filter(|_| of_a_face);
        let seen_in = |stay: &Stay| stay.faces.iter().position(|seen| Some(seen.n) == n);
        let begins = matches!(entry.kind, K::Arrived | K::FaceCame);
        // A face that is told as gone after everybody has left belongs to that stay.
        let late =
            entry.kind == K::FaceGone && all.last().is_some_and(|stay| seen_in(stay).is_some());
        if !open && is_of_a_stay(entry.kind) && !late {
            all.push(Stay {
                from_us: begins.then_some(entry.since_us),
                until: Until::Here,
                faces: Vec::new(),
                some_face: false,
            });
            open = true;
        }
        // Back after so long that the world counts it as another stay, though it held somebody to be there meanwhile.
        let back = entry.kind == K::Known && entry.face.is_some_and(|face| face.away_s.is_some());
        if back && let Some(stay) = all.last_mut() {
            let at = seen_in(stay);
            let others = stay.faces.iter().filter(|seen| Some(seen.n) != n);
            let gone: Option<Vec<u64>> = others.map(|seen| seen.to_us).collect();
            match gone.and_then(|gone| gone.into_iter().max()) {
                Some(last) => {
                    let came = at.map(|at| stay.faces.remove(at));
                    stay.until = Until::Gone(last);
                    let from_us = came.as_ref().and_then(|came| came.from_us);
                    all.push(Stay {
                        from_us: from_us.or(Some(entry.since_us)),
                        until: Until::Here,
                        faces: came.into_iter().collect(),
                        some_face: false,
                    });
                }
                None if stay.from_us.is_none() => stay.from_us = Some(entry.since_us),
                None => {}
            }
        }
        let Some(stay) = all.last_mut() else { continue };
        if let Some(n) = n {
            let at = stay.faces.iter().position(|seen| seen.n == n);
            let at = at.unwrap_or_else(|| {
                stay.faces.push(Seen {
                    n,
                    person: None,
                    from_us: (entry.kind != K::FaceGone).then_some(entry.since_us),
                    to_us: None,
                });
                stay.faces.len() - 1
            });
            let seen = &mut stay.faces[at];
            seen.person = seen.person.take().or_else(|| entry.person.clone());
            seen.to_us = (entry.kind == K::FaceGone).then_some(entry.since_us);
        } else if of_a_face {
            stay.some_face = true;
        }
        match entry.kind {
            K::Left => {
                stay.until = Until::Gone(entry.since_us);
                open = false;
            }
            K::SlideShut | K::Muted if open => {
                stay.until = Until::Shut(entry.at_us);
                open = false;
            }
            _ => {}
        }
    }
    all
}

impl Stay {
    /// Who was there: the one speaking now, each person the lamp knows, and somebody it doesn't, once.
    fn who(&self, told: &Told<'_>) -> Vec<(Whose, Option<u64>, Until)> {
        let mut all: Vec<(Whose, Vec<&Seen>)> = Vec::new();
        for seen in &self.faces {
            let person = seen
                .person
                .clone()
                .or_else(|| person_with(Some(seen.n), told.world));
            let them = Sayer {
                face: None,
                face_n: Some(seen.n),
                person: person.clone(),
            };
            let whose = match told.now.and_then(|now| them.is(now, told.world)) {
                Some(true) => Whose::Theirs,
                Some(false) if person.is_none() => Whose::Another,
                _ => person.map_or(Whose::Unknown, Whose::Known),
            };
            match all.iter_mut().find(|(of, _)| *of == whose) {
                Some((_, faces)) => faces.push(seen),
                None => all.push((whose, vec![seen])),
            }
        }
        // A face lost and found again is known a moment later: a stranger beside somebody known was one only while both
        // were in view.
        let sure: Vec<&Seen> = (all.iter().filter(|(whose, _)| *whose != Whose::Unknown))
            .flat_map(|(_, faces)| faces.iter().copied())
            .collect();
        let beside = |one: &Seen| sure.iter().any(|other| together(one, other));
        all.retain(|(whose, faces)| {
            *whose != Whose::Unknown || sure.is_empty() || faces.iter().any(|one| beside(one))
        });
        if all.is_empty() {
            let whose = if self.some_face {
                Whose::Unknown
            } else {
                Whose::Unseen
            };
            return vec![(whose, self.from_us, self.until)];
        }
        let alone = all.len() == 1;
        let own = |faces: &[&Seen]| {
            let from = faces.iter().filter_map(|seen| seen.from_us).min();
            let gone = faces.iter().map(|seen| seen.to_us);
            // Still in view, or in view as the eyes were shut.
            let until = match gone.collect::<Option<Vec<u64>>>() {
                Some(gone) => gone.into_iter().max().map_or(self.until, Until::Gone),
                None => self.until,
            };
            (from, until)
        };
        all.into_iter()
            .map(|(whose, faces)| match alone {
                // The stay is theirs, a look aside in it too.
                true => (whose, self.from_us, self.until),
                false => {
                    let (from, until) = own(&faces);
                    (whose, from.or(self.from_us), until)
                }
            })
            .collect()
    }
}

/// Whether both were in view at one time.
fn together(one: &Seen, other: &Seen) -> bool {
    let from = |seen: &Seen| seen.from_us.unwrap_or(0);
    let to = |seen: &Seen| seen.to_us.unwrap_or(u64::MAX);
    from(one) < to(other) && from(other) < to(one)
}

/// The stays in `list`, each as a line of its own with when it began: the oldest first.
pub(crate) fn told(list: &WorldHappened, told: &Told<'_>) -> Vec<(u64, String)> {
    let mut lines = Vec::new();
    // When the one speaking now was last seen before, and whether anybody came between.
    let mut theirs: Option<Until> = None;
    let mut between = false;
    let all: Vec<_> = (stays(list, told).iter())
        .flat_map(|stay| stay.who(told))
        .collect();
    let last_theirs = all.iter().rposition(|(whose, ..)| *whose == Whose::Theirs);
    for (at, (whose, from_us, until)) in all.iter().enumerate() {
        // One whose beginning the list no longer has stands where it ended.
        let from = from_us.unwrap_or(match until {
            Until::Gone(at) | Until::Shut(at) => *at,
            Until::Here => 0,
        });
        if *whose == Whose::Theirs {
            if let (Some(Until::Gone(gone)), false) = (theirs, between)
                && gone < from
            {
                let span = span(Some(gone), Until::Gone(from), told.now_us);
                lines.push((gone, format!("{span}, nobody was here that you saw")));
            }
            let again = if theirs.is_some() { " again" } else { "" };
            let words = match until {
                Until::Here => format!(
                    "{}, {THEM} is here{again}",
                    span(*from_us, *until, told.now_us)
                ),
                _ => format!(
                    "{}, {THEM} was here{again}",
                    span(*from_us, *until, told.now_us)
                ),
            };
            lines.push((from, words));
            (theirs, between) = (Some(*until), false);
            continue;
        }
        between = true;
        let away = matches!(theirs, Some(Until::Gone(gone)) if gone <= from)
            && last_theirs.is_some_and(|last| last > at);
        let while_ = if away {
            format!("while {THEM} was away, ")
        } else {
            String::new()
        };
        let is = if *until == Until::Here { "is" } else { "was" };
        let who = match whose {
            Whose::Known(id) => format!("{} {is} here", named(id, told)),
            Whose::Another => format!("somebody else {is} here, whom you don't know"),
            Whose::Unseen => format!("somebody {is} here, whose face you didn't see"),
            // Whom it knows it would mostly have recognised. With nobody known there is nothing to go by.
            _ if told.now.is_some_and(|now| knows(now, told)) => {
                format!("somebody you didn't recognise {is} here")
            }
            _ => format!("somebody {is} here; you can't tell whether it was {THEM}"),
        };
        lines.push((
            from,
            format!("{}, {while_}{who}", span(*from_us, *until, told.now_us)),
        ));
    }
    lines
}

fn knows(now: &Sayer, told: &Told<'_>) -> bool {
    now.person.is_some() || person_with(now.face_n, told.world).is_some()
}

fn named(id: &str, told: &Told<'_>) -> String {
    let may = told.private_room || told.now.is_some_and(|now| knows(now, told));
    let name = told.names.filter(|_| may).and_then(|names| names.get(id));
    name.map_or_else(|| "somebody you know".to_owned(), Clone::clone)
}

/// From when to when, at `now_us`: "from 14 to 12 min ago", "since 59 s ago".
fn span(from_us: Option<u64>, until: Until, now_us: u64) -> String {
    let ago = |at_us: u64| for_how_long(now_us.saturating_sub(at_us));
    match (from_us, until) {
        (Some(from), Until::Here) => format!("since {} ago", ago(from)),
        (None, Until::Here) => "since before this list begins".to_owned(),
        (Some(from), Until::Gone(to)) if ago(from) == ago(to) => format!("{} ago", ago(from)),
        (Some(from), Until::Gone(to)) => {
            let (from, to) = (ago(from), ago(to));
            // "from 14 to 12 min ago", as one says it.
            let unit = to.rsplit_once(' ').map(|(_, unit)| format!(" {unit}"));
            let short = unit
                .and_then(|unit| from.strip_suffix(&unit))
                .filter(|from| !from.contains(' '));
            format!("from {} to {to} ago", short.unwrap_or(&from))
        }
        (None, Until::Gone(to)) => format!("until {} ago", ago(to)),
        (Some(from), Until::Shut(at)) => format!(
            "from {} ago until your eyes were shut {} ago",
            ago(from),
            ago(at)
        ),
        (None, Until::Shut(at)) => format!("until your eyes were shut {} ago", ago(at)),
    }
}

/// Whom the list tells of beside `person`, by memory's ids: their names are to be read.
pub(crate) fn whose(world: Option<&serde_json::Value>, person: Option<&str>) -> Vec<String> {
    let list = world.and_then(|world| world["happened"]["entries"].as_array());
    let mut all: Vec<String> = (list.into_iter().flatten())
        .filter_map(|entry| entry["person"].as_str())
        .filter(|id| Some(*id) != person)
        .map(str::to_owned)
        .collect();
    all.sort();
    all.dedup();
    all
}

impl Mind {
    /// The names memory has for whoever the list in `world` tells of beside `person`: read from its pages, which are
    /// held once asked for. Nobody came: nothing is asked.
    pub(crate) async fn names_of(
        &self,
        world: Option<&serde_json::Value>,
        person: Option<&str>,
    ) -> Names {
        let mut names = Names::new();
        for id in whose(world, person) {
            let page = self.remembered(Some(id.clone())).await.person;
            let name = page.and_then(|page| page.name);
            if let Some(name) = name.filter(|name| !name.trim().is_empty()) {
                names.insert(id, name.trim().to_owned());
            }
        }
        names
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    const S: u64 = 1_000_000;
    const ANA: &str = "p-0123456789abcdef";
    const BEN: &str = "p-0000000000000013";
    const BEGUN: u64 = 10_000 * S;

    type Face = (&'static str, Option<&'static str>);

    /// A day through `pai-world` itself, a look each second: who is in view at each, and what else happens. The one who
    /// speaks at its end is `asker`'s face.
    fn day(
        long_s: u64,
        asker: &str,
        in_view: impl Fn(u64) -> Vec<Face>,
        more: impl Fn(u64, &mut pai_world::World),
    ) -> Vec<String> {
        day_told(long_s, asker, in_view, more, true, 0)
    }

    fn day_told(
        long_s: u64,
        asker: &str,
        in_view: impl Fn(u64) -> Vec<Face>,
        more: impl Fn(u64, &mut pai_world::World),
        private_room: bool,
        forgot_us: u64,
    ) -> Vec<String> {
        let mut lamp = pai_world::World::new();
        let (mut last, mut world) = (0, Value::Null);
        for s in 0..long_s {
            let at = BEGUN + s * S;
            let faces = in_view(s);
            if !faces.is_empty() {
                last = s;
            }
            let presence =
                json!({"someone": !faces.is_empty() || s - last < 20, "nobody_s": s - last});
            lamp.presence(&serde_json::from_value(presence).unwrap(), at);
            let boxes: Vec<Value> = (faces.iter().enumerate())
                .map(|(n, (id, _))| {
                    let left = 0.1 + 0.4 * n as f64;
                    json!({"id": id, "xmin": left, "ymin": 0.1, "xmax": left + 0.2, "ymax": 0.4, "confidence": 0.9, "facing": true})
                })
                .collect();
            lamp.look(serde_json::from_value(json!({"faces": boxes})).unwrap(), at);
            let known = faces.iter().filter_map(|(face, person)| {
                Some(pai_world::known::KnownFace {
                    face: (*face).into(),
                    person: (*person)?.into(),
                })
            });
            lamp.known_faces(known.collect());
            more(s, &mut lamp);
            let view = lamp.view(at, false);
            view.check().unwrap();
            world = serde_json::to_value(view).unwrap();
        }
        let list: WorldHappened = serde_json::from_value(world["happened"].clone()).unwrap();
        let names = Names::from([
            (ANA.to_owned(), "Ana".to_owned()),
            (BEN.to_owned(), "Ben".to_owned()),
        ]);
        let told = Told {
            now: Some(&Sayer::seen(Some(asker), Some(&world))),
            world: Some(&world),
            private_room,
            forgot_us,
            now_us: BEGUN + (long_s - 1) * S,
            names: Some(&names),
            ..Told::default()
        };
        super::told(&list, &told)
            .into_iter()
            .map(|(_, words)| words)
            .collect()
    }

    fn nothing(_: u64, _: &mut pai_world::World) {}

    /// Ana sits there, goes out, somebody is there for a minute, and Ana is back and asks.
    fn while_away(ana: Option<&'static str>, visitor: Option<Face>) -> impl Fn(u64) -> Vec<Face> {
        move |s| match s {
            5..300 => vec![("f1", ana)],
            900..1_020 => visitor.into_iter().collect(),
            1_740.. => vec![("f9", ana)],
            _ => vec![],
        }
    }

    #[test]
    fn a_visit_is_told_as_one_with_whose_it_was() {
        let first = "from 29 to 25 min ago, the one speaking to you now was here";
        let back = "since 59 s ago, the one speaking to you now is here again";
        let ben = day(
            1_800,
            "f9",
            while_away(Some(ANA), Some(("f5", Some(BEN)))),
            nothing,
        );
        let away = "from 14 to 13 min ago, while the one speaking to you now was away, ";
        assert_eq!(ben, [first, &format!("{away}Ben was here"), back]);
        let stranger = day(
            1_800,
            "f9",
            while_away(Some(ANA), Some(("f5", None))),
            nothing,
        );
        assert_eq!(
            stranger,
            [
                first,
                &format!("{away}somebody you didn't recognise was here"),
                back
            ]
        );
        let nobody = day(1_800, "f9", while_away(Some(ANA), None), nothing);
        assert_eq!(
            nobody,
            [
                first,
                "from 25 min to 59 s ago, nobody was here that you saw",
                back
            ]
        );
        // With nobody known, whose any of it was can't be told.
        let unknown = day(1_800, "f9", while_away(None, Some(("f5", None))), nothing);
        let who = "somebody was here; you can't tell whether it was the one speaking to you now";
        assert_eq!(
            unknown,
            [
                &format!("from 29 to 25 min ago, {who}"),
                &format!("from 14 to 13 min ago, {who}"),
                "since 59 s ago, the one speaking to you now is here"
            ]
        );
    }

    /// Somebody the lamp doesn't know asks: it doesn't give them the names of those it does.
    #[test]
    fn a_stranger_is_told_no_name_but_in_a_private_room() {
        let in_view = |s: u64| match s {
            5..300 => vec![("f1", Some(BEN))],
            900.. => vec![("f9", None)],
            _ => vec![],
        };
        let told = |private| day_told(1_000, "f9", in_view, nothing, private, 0).remove(0);
        assert_eq!(
            told(false),
            "from 16 to 11 min ago, somebody you know was here"
        );
        assert_eq!(told(true), "from 16 to 11 min ago, Ben was here");
    }

    /// Two at once are two. A face lost and found again under a new id, and known a moment later, is no visitor.
    #[test]
    fn two_together_are_two_and_one_lost_and_found_is_one() {
        let both = day(
            600,
            "f1",
            |s| match s {
                100..200 => vec![("f1", Some(ANA)), ("f2", None)],
                5.. => vec![("f1", Some(ANA))],
                _ => vec![],
            },
            nothing,
        );
        assert_eq!(both.len(), 2, "{both:?}");
        assert_eq!(
            both[0],
            "since 9 min ago, the one speaking to you now is here"
        );
        assert!(
            both[1].ends_with("ago, somebody you didn't recognise was here"),
            "{both:?}"
        );
        let found = day(
            600,
            "f3",
            |s| match s {
                5..200 => vec![("f1", Some(ANA))],
                206..215 => vec![("f3", None)],
                215.. => vec![("f3", Some(ANA))],
                _ => vec![],
            },
            nothing,
        );
        assert_eq!(
            found,
            ["since 9 min ago, the one speaking to you now is here"]
        );
    }

    /// What was there before a forget is told no more, and the world holds nobody's id for it either.
    #[test]
    fn nothing_from_before_a_forget_is_told() {
        let in_view = while_away(Some(ANA), Some(("f5", Some(BEN))));
        let told = day_told(1_800, "f9", in_view, nothing, true, BEGUN + 1_100 * S);
        assert_eq!(
            told,
            ["since 59 s ago, the one speaking to you now is here"]
        );
    }
}
