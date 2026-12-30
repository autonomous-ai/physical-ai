//! Who was here, and when, as the talk is told it: one line for each stay, with whose it was.
//!
//! The world tells single events: somebody arrived, a face came into view, everyone left. Of a visitor who had gone
//! again the talk read just that, and nothing that it had been somebody else: "Did anybody come by while I was out?"
//! was answered "Nope, just you" with the visit in its own list, 33 of 36 not right. Told as stays, 32 of 36
//! (our Qwen, 27 Dec, #13006; `os/tools/brain-counts/hour/visits.py`).
//!
//! - **Whose** is by the very face or by memory's id for it, as `pai-world` wrote it with the event. A face the lamp
//!   didn't know is somebody it didn't recognise, which may be the one speaking, badly seen: never "somebody else".
//! - **A name** only as memory has it, and only to somebody whom the lamp knows: to a stranger who asks it is somebody.
//! - **What it didn't see** is told as that: the slide shut in the middle of a stay ends what is known of it.
//! - **Behind a new start of `pai-world`** the stays begin anew. The faces before it are on the list without whose they were, so whoever
//!   sat there all the while would be told of a stranger who was themselves (Mirror PM, 30 Dec, #13196).
use crate::lately::Told;
use crate::now::for_how_long;
use crate::{Mind, Sayer, number_of, person_with};
use pai_msgs::{Happened, WorldEventKind, WorldHappened};
use std::collections::HashMap;

/// The names memory has, by its ids.
pub type Names = HashMap<String, String>;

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

/// One face in a stay, from when to when it was in view: once more each time it comes back.
#[derive(Clone, Debug)]
struct Seen {
    n: u64,
    person: Option<String>,
    from_us: Option<u64>,
    to_us: Option<u64>,
    /// Back after so long that the world says how long they had been away.
    back: bool,
    /// The numbers of those it is plainly not.
    unlike: Vec<u64>,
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

/// The entries since `pai-world` last began.
fn since_its_start(list: &WorldHappened) -> &[Happened] {
    let anew = |entry: &Happened| entry.kind == WorldEventKind::Anew;
    let begins = list.entries.iter().rposition(anew).map_or(0, |at| at + 1);
    &list.entries[begins..]
}

fn stays(list: &WorldHappened, told: &Told<'_>) -> Vec<Stay> {
    use WorldEventKind as K;
    let mut all: Vec<Stay> = Vec::new();
    let mut open = false;
    for entry in (since_its_start(list).iter()).filter(|entry| entry.at_us > told.forgot_us) {
        let of_a_face = is_of_a_stay(entry.kind) && !matches!(entry.kind, K::Arrived | K::Left);
        // Its number; from an older world by its passing id, while it is in view.
        let n = (entry.face.map(|face| face.n))
            .or_else(|| number_of(entry.r#ref.as_deref(), told.world))
            .filter(|_| of_a_face);
        let seen_in = |stay: &Stay| stay.faces.iter().rposition(|seen| Some(seen.n) == n);
        let begins = matches!(entry.kind, K::Arrived | K::FaceCame);
        // A face told as gone after everybody has left belongs to that stay, and what comes to its end behind shut eyes to
        // the one they cut.
        let late = all.last().is_some_and(|stay| match entry.kind {
            K::FaceGone => seen_in(stay).is_some(),
            K::Left => matches!(stay.until, Until::Shut(_)),
            _ => false,
        });
        if !open && is_of_a_stay(entry.kind) && !late {
            all.push(Stay {
                from_us: begins.then_some(entry.since_us),
                until: Until::Here,
                faces: Vec::new(),
                some_face: false,
            });
            open = true;
        }
        if let (Some(n), Some(stay)) = (n, all.last_mut()) {
            let last = seen_in(stay);
            // One that comes after it had gone is in view once more.
            let last =
                last.filter(|at| entry.kind != K::FaceCame || stay.faces[*at].to_us.is_none());
            let at = last.unwrap_or_else(|| {
                stay.faces.push(Seen {
                    n,
                    person: None,
                    from_us: (entry.kind != K::FaceGone).then_some(entry.since_us),
                    to_us: None,
                    back: false,
                    unlike: Vec::new(),
                });
                stay.faces.len() - 1
            });
            let seen = &mut stay.faces[at];
            seen.person = seen.person.take().or_else(|| entry.person.clone());
            seen.unlike.clone_from(&entry.unlike);
            seen.to_us = (entry.kind == K::FaceGone).then_some(entry.since_us);
            seen.back |=
                entry.kind == K::Known && entry.face.is_some_and(|face| face.away_s.is_some());
            // The world may still have held somebody to be there meanwhile. With nobody else in view, that is over.
            let others = (stay.faces.iter().enumerate()).filter(|(other, _)| *other != at);
            let gone: Option<Vec<u64>> = others.map(|(_, seen)| seen.to_us).collect();
            if stay.faces[at].back
                && let Some(last) = gone.and_then(|gone| gone.into_iter().max())
            {
                let came = stay.faces.remove(at);
                stay.until = Until::Gone(last);
                all.push(Stay {
                    from_us: came.from_us.or(Some(entry.since_us)),
                    until: Until::Here,
                    faces: vec![came],
                    some_face: false,
                });
                open = true;
            } else if stay.faces[at].back && stay.from_us.is_none() {
                stay.from_us = Some(entry.since_us);
            }
        }
        let Some(stay) = all.last_mut() else { continue };
        stay.some_face |= of_a_face && n.is_none();
        match entry.kind {
            K::Left if open => {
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
        // The list says that a face went only once it hasn't been found again for a while. When it was last seen is known
        // at once, and somebody the lamp doesn't know isn't told as here after that.
        let last_seen = |n: u64| {
            let gone = told.world?.pointer("/signals/gone")?.as_array()?;
            gone.iter().find(|one| one["n"] == n)?["last_us"].as_u64()
        };
        // A face lost and found again is known a moment later. A stranger, where somebody known was there too, is one who
        // was in view beside them, or whom the eyes read as somebody else than each of them.
        let known: Vec<Vec<&Seen>> = (all.iter().filter(|(whose, _)| *whose != Whose::Unknown))
            .map(|(_, faces)| faces.clone())
            .collect();
        let beside = |one: &Seen| {
            known
                .iter()
                .flatten()
                .any(|other| together(one, other, last_seen))
        };
        let none_of_them = |one: &Seen| {
            // The eyes compare a face with those before it, so of two the later one says it.
            let apart =
                |other: &&Seen| one.unlike.contains(&other.n) || other.unlike.contains(&one.n);
            let isnt = |them: &Vec<&Seen>| them.iter().any(apart);
            known.iter().all(isnt)
        };
        for (whose, faces) in &mut all {
            if *whose == Whose::Unknown {
                let sure = |one: &&&Seen| beside(one) || none_of_them(one);
                let theirs: Vec<u64> = faces.iter().filter(sure).map(|one| one.n).collect();
                faces.retain(|one| theirs.contains(&one.n));
            }
        }
        all.retain(|(_, faces)| !faces.is_empty());
        if all.is_empty() {
            let whose = if self.some_face {
                Whose::Unknown
            } else {
                Whose::Unseen
            };
            return vec![(whose, self.from_us, self.until)];
        }
        let alone = all.len() == 1;
        let own = |whose: &Whose, faces: &[&Seen]| {
            let from = faces.iter().filter_map(|seen| seen.from_us).min();
            let unknown = *whose == Whose::Unknown;
            let gone = faces
                .iter()
                .map(|seen| (seen.to_us).or_else(|| last_seen(seen.n).filter(|_| unknown)));
            // Still in view, or in view as the eyes were shut.
            let until = match gone.collect::<Option<Vec<u64>>>() {
                Some(gone) => gone.into_iter().max().map_or(self.until, Until::Gone),
                None => self.until,
            };
            (from, until)
        };
        let mut times = Vec::new();
        for (whose, faces) in all {
            if alone {
                // The stay is theirs, a look aside in it too.
                times.push((whose, self.from_us, self.until));
                continue;
            }
            // Out of sight for a moment is one time there; back after long is another.
            for faces in faces.chunk_by(|_, next| !next.back) {
                let (from, until) = own(&whose, faces);
                times.push((whose.clone(), from.or(self.from_us), until));
            }
        }
        times
    }
}

/// Whether both were in view at one time. One whose going isn't told yet was there till it was `last_seen`.
fn together(one: &Seen, other: &Seen, last_seen: impl Fn(u64) -> Option<u64>) -> bool {
    let from = |seen: &Seen| seen.from_us.unwrap_or(0);
    let to = |seen: &Seen| {
        (seen.to_us)
            .or_else(|| last_seen(seen.n))
            .unwrap_or(u64::MAX)
    };
    from(one) < to(other) && from(other) < to(one)
}

/// The stays in `list`, each as a line of its own with when it began: the oldest first.
pub(crate) fn told(list: &WorldHappened, told: &Told<'_>) -> Vec<(u64, String)> {
    // One whose beginning the list no longer has stands where it ended.
    let ended = |until: Until| match until {
        Until::Gone(at) | Until::Shut(at) => at,
        Until::Here => u64::MAX,
    };
    let began = |from_us: Option<u64>, until: Until| {
        from_us.unwrap_or(if until == Until::Here {
            0
        } else {
            ended(until)
        })
    };
    let mut all: Vec<_> = (stays(list, told).iter())
        .flat_map(|stay| stay.who(told))
        .collect();
    all.sort_by_key(|(_, from_us, until)| began(*from_us, *until));
    // For how long the eyes were shut between two times: nobody can say who was there then.
    let shut = |from: u64, to: u64| {
        use WorldEventKind::{Muted, SlideOpen, SlideShut, Unmuted};
        let (mut since, mut whole) = (None, 0);
        for entry in (since_its_start(list).iter()).filter(|entry| entry.at_us < to) {
            match entry.kind {
                SlideShut | Muted => since = since.or(Some(entry.at_us)),
                SlideOpen | Unmuted => {
                    let shut = since.take().unwrap_or(entry.at_us).max(from);
                    whole += entry.at_us.saturating_sub(shut);
                }
                _ => {}
            }
        }
        whole + since.map_or(0, |shut| to - shut.clamp(from, to))
    };
    let mut lines = Vec::new();
    // When the one speaking now was last seen before.
    let mut theirs: Option<Until> = None;
    for (whose, from_us, until) in &all {
        let from = began(*from_us, *until);
        let is = if *until == Until::Here { "is" } else { "was" };
        let who = match whose {
            Whose::Theirs => {
                let others = |gone: u64| {
                    (all.iter().filter(|(whose, ..)| *whose != Whose::Theirs))
                        .any(|(_, came, until)| began(*came, *until) < from && ended(*until) > gone)
                };
                if let Some(Until::Gone(gone)) = theirs
                    && gone < from
                    && !others(gone)
                {
                    let span = span(Some(gone), Until::Gone(from), told.now_us);
                    let blind = match shut(gone, from) {
                        0 => String::new(),
                        shut => format!(
                            ", and your eyes were shut for {} of that",
                            for_how_long(shut)
                        ),
                    };
                    lines.push((gone, format!("{span}, nobody was here that you saw{blind}")));
                }
                let again = if theirs.is_some() { " again" } else { "" };
                theirs = Some(*until);
                format!("{THEM} {is} here{again}")
            }
            // While the lamp doesn't know who speaks, it may be their own stay. Two it knows are told apart.
            Whose::Known(id) if !told.now.is_some_and(|now| knows(now, told)) => {
                let mut known = (all.iter()).filter_map(|(whose, ..)| match whose {
                    Whose::Known(id) => Some(id),
                    _ => None,
                });
                let first = known.next() == Some(id);
                let who = if first {
                    "somebody you know"
                } else {
                    "somebody else you know"
                };
                format!("{who} {is} here; you can't tell whether it was {THEM}")
            }
            Whose::Known(id) => format!("{} {is} here", named(id, told)),
            Whose::Another => format!("somebody else, a stranger to you, {is} here"),
            Whose::Unseen => format!("somebody {is} here, whose face you didn't see"),
            // Whom it knows it would mostly have recognised. With nobody known there is nothing to go by.
            Whose::Unknown if told.now.is_some_and(|now| knows(now, told)) => {
                format!("somebody you didn't recognise {is} here")
            }
            Whose::Unknown => format!("somebody {is} here; you can't tell whether it was {THEM}"),
        };
        lines.push((
            from,
            format!("{}, {who}", span(*from_us, *until, told.now_us)),
        ));
    }
    lines
}

fn knows(now: &Sayer, told: &Told<'_>) -> bool {
    now.person.is_some() || person_with(now.face_n, told.world).is_some()
}

fn named(id: &str, told: &Told<'_>) -> String {
    let may = told.now.is_some_and(|now| knows(now, told));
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
            // A face whose id begins with x is read as somebody else than everybody before, from its third second on.
            let mut unlike = serde_json::Map::new();
            for (face, _) in &faces {
                let there = |s: &u64| in_view(*s).iter().any(|(id, _)| id == face);
                if face.starts_with('x') && (0..=s).filter(there).count() > 2 {
                    let others = (0..s).flat_map(&in_view).map(|(id, _)| id);
                    let others: std::collections::BTreeSet<_> =
                        others.filter(|id| id != face).collect();
                    unlike.insert((*face).into(), json!(others));
                }
            }
            let look = json!({"faces": boxes, "unlike": unlike});
            lamp.look(serde_json::from_value(look).unwrap(), at);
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
        let away = "from 14 to 13 min ago, ";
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

    /// Nobody was seen saying it, or the lamp hasn't recognised them yet: a stay may be their own, so no visitor is made
    /// of it. Two whom it knows are two.
    #[test]
    fn who_asks_unseen_is_made_no_visitor_of() {
        let cannot = "; you can't tell whether it was the one speaking to you now";
        let unseen = |visitor| day(1_800, "", while_away(Some(ANA), visitor), nothing);
        let first = format!("from 29 to 25 min ago, somebody you know was here{cannot}");
        let now = format!("since 59 s ago, somebody you know is here{cannot}");
        assert_eq!(unseen(None), [first.clone(), now.clone()]);
        let ben = format!("from 14 to 13 min ago, somebody else you know was here{cannot}");
        assert_eq!(unseen(Some(("f5", Some(BEN)))), [first.clone(), ben, now]);
        let late = |s: u64| match s {
            5..300 => vec![("f1", Some(ANA))],
            1_740.. => vec![("f9", None)],
            _ => vec![],
        };
        let known_later = day(1_800, "f9", late, nothing);
        assert_eq!(known_later[0], first);
    }

    /// Somebody the lamp doesn't know asks: it gives them no name, in a private room neither.
    #[test]
    fn a_stranger_is_told_no_name() {
        let in_view = |s: u64| match s {
            5..300 => vec![("f1", Some(BEN))],
            900.. => vec![("f9", None)],
            _ => vec![],
        };
        for private in [false, true] {
            let told = day_told(1_000, "f9", in_view, nothing, private, 0);
            assert_eq!(
                told[0],
                "from 16 to 11 min ago, somebody you know was here; you can't tell whether it was the one speaking to you now"
            );
        }
    }

    /// Leaning out of sight for some seconds, five times, is one stay.
    #[test]
    fn a_look_aside_ends_no_stay() {
        let aside = |s: u64| (300..1_500).contains(&s) && s % 240 < 15;
        let in_view = |s: u64| match s {
            5.. if !aside(s) => vec![("f1", Some(ANA))],
            _ => vec![],
        };
        let told = day(1_800, "f1", in_view, nothing);
        assert_eq!(
            told,
            ["since 29 min ago, the one speaking to you now is here"]
        );
    }

    /// Ana sits there all the while, and `pai-world` begins anew in the middle: the list it takes up again has her face without her
    /// name, and she is told of no stranger.
    #[test]
    fn who_sat_there_over_a_new_start_is_no_stranger() {
        let in_view = |s: u64| match s {
            5.. => vec![("f1", Some(ANA))],
            _ => vec![],
        };
        let anew = |s: u64, lamp: &mut pai_world::World| {
            if s == 900 {
                let at = BEGUN + s * S;
                let left = lamp.view(at, false);
                let faces = left.happened.as_ref().map(|list| {
                    let of_a_stay = |entry: &&Happened| is_of_a_stay(entry.kind);
                    list.entries.iter().filter(of_a_stay).count()
                });
                assert!(faces > Some(0), "nothing to take up: {faces:?}");
                *lamp = pai_world::World::new();
                lamp.happened_after(at);
                lamp.takes_up(left, at);
            }
        };
        let told = day(1_800, "f1", in_view, anew);
        assert_eq!(
            told,
            ["since 14 min ago, the one speaking to you now is here"]
        );
    }

    /// Ben comes while Ana is there, and stays on without her: the times overlap, and nobody is said to have been away.
    #[test]
    fn who_stayed_on_was_there_meanwhile() {
        let in_view = |s: u64| match s {
            5..300 => vec![("f1", Some(ANA))],
            300..420 => vec![("f1", Some(ANA)), ("f2", Some(BEN))],
            420..1_200 => vec![("f2", Some(BEN))],
            1_200..1_300 => vec![("f2", Some(BEN)), ("f9", Some(ANA))],
            1_300.. => vec![("f9", Some(ANA))],
            _ => vec![],
        };
        assert_eq!(
            day(1_800, "f9", in_view, nothing),
            [
                "from 29 to 22 min ago, the one speaking to you now was here",
                "from 24 to 8 min ago, Ben was here",
                "since 9 min ago, the one speaking to you now is here again",
            ]
        );
    }

    /// They go, and the slide is shut only then: that nobody came isn't known for that time.
    #[test]
    fn a_slide_shut_after_they_left_leaves_open_who_came() {
        let in_view = |s: u64| match s {
            5..300 | 900.. => vec![("f1", Some(ANA))],
            _ => vec![],
        };
        let slide = |s: u64, lamp: &mut pai_world::World| {
            let shut = (500..880).contains(&s);
            let shut = json!({"open": !shut, "why": shut.then_some("slide")});
            lamp.senses(&serde_json::from_value(shut).unwrap(), BEGUN + s * S);
        };
        let told = day(1_200, "f1", in_view, slide);
        assert_eq!(
            told[1],
            "from 15 to 4 min ago, nobody was here that you saw, and your eyes were shut for 6 min of that"
        );
    }

    /// The slide shut in the middle: what is known of the stay ends there.
    #[test]
    fn a_shut_slide_ends_what_is_known() {
        let in_view = |s: u64| match s {
            5..600 | 900.. => vec![("f1", Some(ANA))],
            _ => vec![],
        };
        let slide = |s: u64, lamp: &mut pai_world::World| {
            // The gate says it again and again.
            let shut = (600..880).contains(&s);
            let shut = json!({"open": !shut, "why": shut.then_some("slide")});
            lamp.senses(&serde_json::from_value(shut).unwrap(), BEGUN + s * S);
        };
        let told = day(1_200, "f1", in_view, slide);
        assert!(
            told[0].contains("until your eyes were shut 9 min ago, the one"),
            "{told:?}"
        );
        assert!(
            !told.iter().any(|line| line.contains("nobody was here")),
            "{told:?}"
        );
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

    /// Somebody comes while Ana is out, less than a minute after she went and less than a minute before she is back: the eyes
    /// read them as somebody else, and that is told, with how long Ana herself was away. Not read well enough, they are
    /// nobody's visitor and nobody's absence, as a face lost and found again.
    #[test]
    fn whoever_came_between_is_told_when_the_eyes_read_them_as_another() {
        let day_with = |visitor: &'static str, gap: u64| {
            day(
                600,
                "f9",
                move |s| match s {
                    5..200 => vec![("f1", Some(ANA))],
                    s if (200 + gap..260 + gap).contains(&s) => vec![(visitor, None)],
                    s if s >= 260 + 2 * gap => vec![("f9", Some(ANA))],
                    _ => vec![],
                },
                nothing,
            )
        };
        for gap in [2, 10, 45, 59, 90] {
            let told = day_with("x5", gap);
            let visits: Vec<_> = told
                .iter()
                .filter(|one| one.contains("you didn't recognise"))
                .collect();
            assert_eq!(visits.len(), 1, "{gap}: {told:?}");
            // One who comes at once is read as another some seconds later, and by then Ana's minute isn't over.
            assert!(
                gap == 2
                    || told
                        .last()
                        .unwrap()
                        .ends_with("the one speaking to you now is here again"),
                "{gap}: {told:?}"
            );
        }
        assert_eq!(
            day_with("f5", 45),
            ["since 9 min ago, the one speaking to you now is here"]
        );
        // Somebody known who came only later: the visitor's face was read before theirs, so it is theirs that says so
        // (Reviewer 5).
        let ben_later = day(
            600,
            "f9",
            |s| match s {
                5..100 => vec![("f1", Some(ANA))],
                130..190 => vec![("x5", None)],
                220..300 => vec![("f7", Some(ANA))],
                310..400 => vec![("x8", Some(BEN))],
                410.. => vec![("f9", Some(ANA))],
                _ => vec![],
            },
            nothing,
        );
        let visits = ben_later
            .iter()
            .filter(|one| one.contains("you didn't recognise"));
        assert_eq!(visits.count(), 1, "{ben_later:?}");
    }

    /// The other way round: a visitor goes, and then Ana comes and asks, known at once, a second later or four. One visit that is
    /// over, and Ana here since she came, also asked just after the visitor left (Rooms 16).
    #[test]
    fn a_visitor_before_somebody_known_is_a_visit_that_is_over() {
        for (gap, known_after, asked_after) in [5, 10, 15]
            .into_iter()
            .flat_map(|gap| [0, 1, 4].map(|known| (gap, known)))
            .flat_map(|(gap, known)| [12, 40, 110].map(|asked| (gap, known, asked)))
        {
            let came = 80 + gap;
            let told = day(
                came + asked_after,
                "x2",
                |s| match s {
                    5..80 => vec![("f1", None)],
                    s if s >= came => vec![("x2", (s >= came + known_after).then_some(ANA))],
                    _ => vec![],
                },
                nothing,
            );
            let case =
                format!("{gap} s, known after {known_after}, asked after {asked_after}: {told:?}");
            assert_eq!(told.len(), 2, "{case}");
            assert!(
                told[0].ends_with("somebody you didn't recognise was here"),
                "{case}"
            );
            assert!(
                told[1].ends_with("the one speaking to you now is here"),
                "{case}"
            );
            // Since she came, or since the eyes had read her as another, some two seconds later.
            let since = [1, 2, 3, 4].map(|s| {
                let ago = crate::now::for_how_long((asked_after - s) * S);
                format!("since {ago} ago")
            });
            assert!(
                since.iter().any(|since| told[1].starts_with(since)),
                "{case}"
            );
        }
        // Not read as another: it may be Ana herself, whom it knew only later. Nobody's visit.
        let one = day(
            200,
            "f2",
            |s| match s {
                5..80 => vec![("f1", None)],
                90.. => vec![("f2", (s >= 94).then_some(ANA))],
                _ => vec![],
            },
            nothing,
        );
        assert_eq!(
            one,
            ["since 3 min ago, the one speaking to you now is here"]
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
