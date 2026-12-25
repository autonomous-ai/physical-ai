use super::*;

struct Has(&'static str);

impl Catalog for Has {
    fn version(&self, a: &LampsAct) -> Result<String, &'static str> {
        (a.what == "nod" || a.what == "warm")
            .then(|| self.0.to_string())
            .ok_or("unknown_action")
    }
}

const V1: Has = Has("v1");
/// The tests' times are written for a start 12 s on.
const LONG: Option<u64> = Some(12_000);

fn at(s: f64) -> Now {
    Now {
        mono_us: (s * 1e6) as u64,
        wall_s: 1000.0 + s,
        synced: true,
    }
}

fn nod() -> Vec<LampsAct> {
    serde_json::from_value(json!([{"kind": "body", "what": "nod"}])).unwrap()
}

struct Lamp {
    name: &'static str,
    inv: Invitations,
    out: Vec<Out>,
}

fn lamp(name: &'static str) -> Lamp {
    Lamp {
        name,
        inv: Invitations::new(name),
        out: Vec::new(),
    }
}

impl Lamp {
    fn plan(&self) -> Option<&LampsPlan> {
        self.out.iter().rev().find_map(|o| match o {
            Out::Plan(p) => Some(p),
            _ => None,
        })
    }
    /// How an ask ended: done, why, and the other lamp.
    fn ended(&self, id: &str) -> Option<(bool, Option<String>, Option<String>)> {
        self.out.iter().find_map(|o| match o {
            Out::Ended {
                ask,
                did,
                why,
                by,
                what,
                ..
            } if ask == id => {
                assert!(pai_msgs::is_code(what), "{what}");
                Some((*did, why.clone(), by.clone()))
            }
            _ => None,
        })
    }
    fn why_not(&self) -> Option<Option<String>> {
        self.out.iter().find_map(|o| match o {
            Out::Invited(i) => Some(i.why_not.clone()),
            _ => None,
        })
    }
}

/// Carries every message of `out` from lamp `from` to the others, and on.
fn deliver(lamps: &mut [Lamp], from: usize, out: Vec<Out>, now: Now) {
    for o in &out {
        match o {
            Out::Plan(p) => p.check().unwrap(),
            Out::Invited(i) => i.check().unwrap(),
            _ => {}
        }
    }
    lamps[from].out.extend(out.clone());
    let name = lamps[from].name;
    for o in out {
        let Out::Send { to, data, .. } = o else {
            continue;
        };
        for i in (0..lamps.len()).filter(|i| *i != from) {
            let mine = to.is_empty() || to == lamps[i].name;
            let next = lamps[i].inv.hear(name, mine, Some(0.01), &data, now, &V1);
            deliver(lamps, i, next, now);
        }
    }
}

fn invite(lamps: &mut [Lamp], who: usize, ask: &str, code: &str, to: &str) {
    let out = lamps[who]
        .inv
        .invite(ask, code, nod(), to, LONG, at(0.0), &V1)
        .unwrap();
    deliver(lamps, who, out, at(0.0));
}

fn join(lamps: &mut [Lamp], who: usize, ask: &str, code: &str) {
    let out = lamps[who].inv.join(ask, code, at(2.0)).unwrap();
    deliver(lamps, who, out, at(2.0));
}

fn pair() -> [Lamp; 2] {
    [lamp("a"), lamp("b")]
}

#[test]
fn two_agree_on_one_start() {
    let mut l = pair();
    invite(&mut l, 0, "i", "c1", "b");
    assert_eq!(l[1].why_not(), Some(None));
    join(&mut l, 1, "j", "c1");
    assert_eq!(l[0].ended("i"), Some((true, None, None)));
    assert_eq!(l[1].ended("j"), Some((true, None, None)));
    let (a, b) = (l[0].plan().unwrap(), l[1].plan().unwrap());
    assert_eq!((a.index, a.of, b.index, b.of), (0, 2, 1, 2));
    assert_eq!((a.start_us, b.start_us), (12_000_000, 12_000_000));
    assert_eq!(a.state, LampsPlanState::Agreed);
    let over = l[0].inv.played("c1", true, "");
    assert!(matches!(&over[..], [Out::Plan(p)] if p.state == LampsPlanState::Over));
}

#[test]
fn an_invitation_to_all_closes_before_the_start() {
    let mut l = [lamp("a"), lamp("b"), lamp("c")];
    invite(&mut l, 0, "i", "c1", "");
    join(&mut l, 1, "j", "c1");
    join(&mut l, 2, "k", "c1");
    assert_eq!(l[0].ended("i"), None);
    let out = l[0].inv.tick(at(11.0));
    assert!(matches!(&out[..], [Out::Ended { did: true, joined, .. }] if joined.len() == 2));
    for (i, x) in l.iter().enumerate() {
        let p = x.plan().unwrap();
        assert_eq!((p.index, p.of), (i as u32, 3));
    }
}

#[test]
fn nobody_answers_or_they_say_no() {
    let mut l = pair();
    invite(&mut l, 0, "i", "c1", "");
    let out = l[0].inv.tick(at(11.0));
    assert_eq!(
        out,
        vec![ended(
            "i",
            "invite.c1".into(),
            false,
            Some("nobody_answered"),
            None
        )]
    );
    let mut l = pair();
    invite(&mut l, 0, "i", "c1", "b");
    let out = l[1].inv.decline("d", "c1", "busy\nnow").unwrap();
    deliver(&mut l, 1, out, at(2.0));
    assert_eq!(
        l[0].ended("i"),
        Some((false, Some("said_no".into()), Some("b".into())))
    );
    assert!(l[0].plan().is_none());
}

#[test]
fn both_invite_at_once_and_the_lower_code_stays() {
    let mut l = pair();
    let a = l[0]
        .inv
        .invite("i", "bbbb", nod(), "", LONG, at(0.0), &V1)
        .unwrap();
    let b = l[1]
        .inv
        .invite("k", "aaaa", nod(), "", LONG, at(0.0), &V1)
        .unwrap();
    deliver(&mut l, 0, a, at(0.0));
    deliver(&mut l, 1, b, at(0.0));
    assert_eq!(
        l[0].ended("i"),
        Some((false, Some("both_invited".into()), Some("b".into())))
    );
    assert_eq!(l[0].why_not(), Some(None));
    assert_eq!(l[1].why_not(), None);
    join(&mut l, 0, "j", "aaaa");
    assert_eq!(l[0].plan().unwrap().code, "aaaa");
}

/// The second lamp has heard the first's invitation when it makes its own: whichever code is the
/// lower, one of the two can still be joined.
#[test]
fn an_invitation_made_over_one_heard_leaves_one_to_join() {
    for (first, second) in [("aaaa", "bbbb"), ("bbbb", "aaaa")] {
        let mut l = pair();
        invite(&mut l, 0, "i", first, "b");
        let own = l[1].inv.invite("k", second, nod(), "a", LONG, at(0.5), &V1);
        if let Ok(out) = own {
            deliver(&mut l, 1, out, at(0.5));
        }
        let joiner = usize::from(first == "aaaa");
        join(&mut l, joiner, "j", "aaaa");
        for one in &l {
            assert_eq!(one.plan().unwrap().code, "aaaa", "{}", one.name);
        }
    }
}

#[test]
fn a_moves_version_is_its_recordings_digest() {
    let acts = ActLibrary::default();
    let have = Named { acts: &acts };
    let act = |value: Value| have.version(&serde_json::from_value(value).unwrap());
    let nod = act(json!({"kind": "body", "what": "nod"})).unwrap();
    assert_eq!(nod.len(), 8);
    assert_eq!(BodyMoveRequest::digest("nod"), Some(nod.as_str()));
    // No frames of its own, and a light: nothing to compare.
    for one in [
        json!({"kind": "body", "what": "stand"}),
        json!({"kind": "light", "what": "warm"}),
    ] {
        assert_eq!(act(one), Ok("1".into()));
    }
    assert_eq!(
        act(json!({"kind": "body", "what": "jump"})),
        Err("unknown_action")
    );
}

/// An act is done with other lamps when its file opens it to them, here and there, and both have the
/// same one: asked for or heard, one that isn't is refused with why, which the lamp that asked is told.
#[test]
fn an_act_goes_together_only_when_open_and_the_same_on_both() {
    let library = |digest: &str, open: bool| -> ActLibrary {
        serde_json::from_value(json!({"acts": [{"name": "nod", "line": "Nods.",
            "digest": digest.repeat(32), "open": open}]}))
        .unwrap()
    };
    let (same, other, closed) = (
        library("0a", true),
        library("0b", true),
        library("0a", false),
    );
    let mut a = Invitations::new("lamp-a");
    let refused = a.invite(
        "i",
        "aaaa",
        nod(),
        "",
        LONG,
        at(0.0),
        &Named { acts: &closed },
    );
    assert_eq!(refused, Err("not_open"));
    let have = Named { acts: &same };
    let out = a
        .invite("i", "aaaa", nod(), "", LONG, at(0.0), &have)
        .unwrap();
    let Some(Out::Send { data, .. }) = out.first() else {
        panic!("{out:?}");
    };
    assert_eq!(data["version"], "0a".repeat(32));
    for (acts, why) in [
        (&same, None),
        (&other, Some("other_version")),
        (&closed, Some("not_open")),
    ] {
        let mut b = Invitations::new("lamp-b");
        b.gate(GateHold {
            scopes: Vec::new(),
            why: None,
        });
        let out = b.hear("lamp-a", true, Some(0.0), data, at(0.0), &Named { acts });
        let Some(Out::Invited(told)) = out.first() else {
            panic!("{out:?}");
        };
        assert_eq!((told.can, told.why_not.as_deref()), (why.is_none(), why));
        assert_eq!(told.check(), Ok(()));
        if let Some(why) = why {
            assert_eq!(b.join("j", "aaaa", at(1.0)), Err(why));
            // Its no says the same, with no words of its own.
            let no = b.decline("d", "aaaa", "").unwrap();
            assert!(
                matches!(&no[0], Out::Send { data, .. } if data["why"] == why),
                "{no:?}"
            );
        } else {
            b.join("j", "aaaa", at(1.0)).unwrap();
            assert_eq!(b.mine.as_ref().unwrap().digest, Some("0a".repeat(32)));
        }
    }
}

#[test]
fn unknown_actions_and_other_versions_are_told_and_cannot_be_joined() {
    let mut l = pair();
    let jump: Vec<LampsAct> =
        serde_json::from_value(json!([{"kind": "body", "what": "jump"}])).unwrap();
    let refused = l[0].inv.invite("i", "c1", jump, "", LONG, at(0.0), &V1);
    assert_eq!(refused, Err("unknown_action"));
    let heard = |data: Value, late, now, have: &dyn Catalog| {
        let mut b = lamp("b");
        b.out = b.inv.hear("a", true, late, &data, now, have);
        let why = b.why_not().flatten();
        assert_eq!(b.inv.join("j", "c1", now).err(), why.as_deref());
        why
    };
    let data = |what: &str, kind: &str| {
        json!({"act": "invite", "code": "c1", "version": "v1", "start": 1012.0,
            "actions": [{"kind": kind, "what": what}]})
    };
    assert_eq!(
        heard(data("jump", "body"), Some(0.0), at(0.0), &V1),
        Some("unknown_action".into())
    );
    assert_eq!(
        heard(data("nod", "talk"), Some(0.0), at(0.0), &V1),
        Some("bad_actions".into())
    );
    assert_eq!(
        heard(data("nod", "body"), Some(0.0), at(0.0), &Has("v2")),
        Some("other_version".into())
    );
    assert_eq!(
        heard(data("nod", "body"), Some(3.0), at(0.0), &V1),
        Some("clocks_apart".into())
    );
    assert_eq!(
        heard(data("nod", "body"), None, at(0.0), &V1),
        Some("clocks_apart".into())
    );
    let unset = Now {
        synced: false,
        ..at(0.0)
    };
    assert_eq!(
        heard(data("nod", "body"), Some(0.0), unset, &V1),
        Some("clock_not_set".into())
    );
    assert_eq!(
        heard(data("nod", "body"), Some(0.0), at(11.5), &V1),
        Some("too_late".into())
    );
}

#[test]
fn a_yes_from_a_lamp_with_another_clock_is_not_counted() {
    let mut l = pair();
    invite(&mut l, 0, "i", "c1", "b");
    let yes = json!({"act": "yes", "code": "c1", "late": 1.0});
    assert!(
        l[0].inv
            .hear("b", true, Some(-0.9), &yes, at(2.0), &V1)
            .is_empty()
    );
    let out = l[0].inv.tick(at(11.0));
    assert!(
        matches!(&out[..], [Out::Ended { did: false, why: Some(why), declined, .. }]
        if why == "said_no" && declined[0].name == "b" && declined[0].why == "clocks_apart")
    );
}

#[test]
fn stop_from_either_of_two_calls_it_off() {
    for who in 0..2 {
        let mut l = pair();
        invite(&mut l, 0, "i", "c1", "b");
        join(&mut l, 1, "j", "c1");
        let out = l[who].inv.stop("s", "c1").unwrap();
        deliver(&mut l, who, out, at(3.0));
        assert_eq!(l[who].ended("s"), Some((true, None, None)));
        for x in &l {
            assert_eq!(x.plan().unwrap().state, LampsPlanState::Off);
        }
    }
}

#[test]
fn three_go_on_without_one_but_not_without_the_inviter() {
    let mut l = [lamp("a"), lamp("b"), lamp("c")];
    invite(&mut l, 0, "i", "c1", "");
    join(&mut l, 1, "j", "c1");
    join(&mut l, 2, "k", "c1");
    let out = l[1].inv.stop_all("person_stop");
    deliver(&mut l, 1, out, at(3.0));
    assert_eq!(l[1].plan().unwrap().state, LampsPlanState::Off);
    let c = l[2].plan().unwrap();
    assert_eq!((c.state, c.index, c.of), (LampsPlanState::Agreed, 1, 2));
    let out = l[0].inv.played("c1", false, "busy");
    deliver(&mut l, 0, out, at(4.0));
    assert_eq!(l[2].plan().unwrap().state, LampsPlanState::Off);
}

#[test]
fn a_join_nobody_counts_ends_at_the_start() {
    let mut l = pair();
    invite(&mut l, 0, "i", "c1", "");
    l[1].inv.join("j", "c1", at(2.0)).unwrap();
    // It says its yes again meanwhile, and ends nothing.
    let again = l[1].inv.tick(at(11.9));
    assert!(matches!(&again[..], [Out::Send { data, .. }] if data["act"] == "yes"));
    let out = l[1].inv.tick(at(12.0));
    assert_eq!(
        out,
        vec![ended(
            "j",
            "join.c1".into(),
            false,
            Some("not_counted"),
            None
        )]
    );
}

#[test]
fn strangers_cannot_stop_or_count_and_invitations_are_bounded() {
    let mut l = pair();
    invite(&mut l, 0, "i", "c1", "b");
    join(&mut l, 1, "j", "c1");
    for data in [
        json!({"act": "stop", "code": "c1"}),
        json!({"act": "index", "code": "c1", "who": "x", "index": 2}),
    ] {
        assert!(
            l[1].inv
                .hear("x", true, Some(0.0), &data, at(3.0), &V1)
                .is_empty()
        );
    }
}

/// An invitation from `from` to lamp b, starting `start` seconds of the wall.
fn told(b: &mut Lamp, from: &str, code: &str, start: f64) -> usize {
    let data = json!({"act": "invite", "code": code, "version": "v1", "start": start,
        "actions": [{"kind": "body", "what": "nod"}]});
    b.inv.hear(from, true, Some(0.0), &data, at(0.0), &V1).len()
}

#[test]
fn strangers_never_shut_out_the_next_invitation() {
    let mut b = lamp("b");
    let heard: usize = (0..300)
        .map(|n| told(&mut b, &format!("s{n}"), &format!("c{n}"), 4000.0))
        .sum();
    assert_eq!(heard, 300);
    assert_eq!(b.inv.heard.len(), MOST_OPEN);
    assert_eq!(told(&mut b, "a", "real", 1012.0), 1);
    b.inv.join("j", "real", at(2.0)).unwrap();
}

#[test]
fn when_full_the_one_furthest_ahead_goes_and_a_sender_has_one() {
    let mut b = lamp("b");
    told(&mut b, "soon", "soon", 1012.0);
    for n in 0..20 {
        told(
            &mut b,
            &format!("s{n}"),
            &format!("c{n}"),
            2000.0 + f64::from(n),
        );
    }
    // The nearest ones stay, however many came after.
    assert!(b.inv.heard.contains_key("soon") && b.inv.heard.contains_key("c0"));
    // A sender's newer one takes the place of its older one.
    told(&mut b, "soon", "newer", 1013.0);
    assert!(b.inv.heard.contains_key("newer") && !b.inv.heard.contains_key("soon"));
    assert_eq!(b.inv.heard.len(), MOST_OPEN);
}

fn late_yes(code: &str) -> Value {
    json!({"act": "yes", "code": code, "late": 0.01})
}

#[test]
fn a_yes_after_the_start_tells_both_and_counts_nobody() {
    let mut l = pair();
    invite(&mut l, 0, "i", "c1", "b");
    let joined = l[1].inv.join("j", "c1", at(2.0)).unwrap();
    // The yes is under way until after the start.
    let closed = l[0].inv.tick(at(11.0));
    deliver(&mut l, 0, closed, at(11.0));
    assert_eq!(
        l[0].ended("i"),
        Some((false, Some("nobody_answered".into()), None))
    );
    deliver(&mut l, 1, joined, at(12.5));
    let late = Out::Late {
        code: "c1".into(),
        from: "b".into(),
    };
    assert!(l[0].out.contains(&late));
    assert_eq!(l[1].ended("j"), Some((false, Some("closed".into()), None)));
    assert!(l.iter().all(|x| x.plan().is_none()));
}

#[test]
fn a_late_yes_leaves_the_plan_of_those_in_time() {
    let mut l = [lamp("a"), lamp("b"), lamp("c")];
    invite(&mut l, 0, "i", "c1", "");
    join(&mut l, 1, "j", "c1");
    l[0].inv.tick(at(11.0));
    let out = l[0]
        .inv
        .hear("c", true, Some(0.01), &late_yes("c1"), at(12.5), &V1);
    assert!(matches!(&out[..], [Out::Send { to, .. }, Out::Late { .. }] if to == "c"));
    // A code never made here.
    let out = l[0]
        .inv
        .hear("c", true, Some(0.01), &late_yes("c9"), at(12.5), &V1);
    assert!(out.is_empty());
    let over = l[0].inv.played("c1", true, "");
    assert!(matches!(&over[..], [Out::Plan(p)] if p.of == 2 && p.state == LampsPlanState::Over));
}

#[test]
fn the_other_lamps_name_is_told_as_a_code() {
    let mut l = pair();
    l[1].inv.join("j", "c1", at(0.0)).unwrap_err();
    let data = json!({"act": "invite", "code": "c1", "version": "v1", "start": 1012.0,
        "actions": [{"kind": "body", "what": "nod"}]});
    l[1].inv
        .hear("Lamp-3C4D", true, Some(0.0), &data, at(0.0), &V1);
    l[1].inv.join("j", "c1", at(2.0)).unwrap();
    let stop = json!({"act": "stop", "code": "c1"});
    let out = l[1]
        .inv
        .hear("Lamp-3C4D", true, Some(0.0), &stop, at(3.0), &V1);
    let want = ended(
        "j",
        "join.c1".into(),
        false,
        Some("stopped"),
        Some("Lamp-3C4D"),
    );
    assert_eq!(out, vec![want]);
    assert!(matches!(&out[0], Out::Ended { by: Some(by), .. } if by == "lamp-3c4d"));
}

#[test]
fn a_lost_index_is_asked_for_again_and_told_again() {
    let mut l = pair();
    invite(&mut l, 0, "i", "c1", "b");
    let yes = l[1].inv.join("j", "c1", at(2.0)).unwrap();
    // The inviter counts it, and its index is lost on the way.
    let Out::Send { data, .. } = &yes[0] else {
        panic!("a yes")
    };
    let out = l[0].inv.hear("b", true, Some(0.01), data, at(2.0), &V1);
    l[0].out.extend(out);
    assert!(l[1].inv.tick(at(3.0)).is_empty());
    let again = l[1].inv.tick(at(3.6));
    deliver(&mut l, 1, again, at(3.6));
    assert_eq!(l[1].ended("j"), Some((true, None, None)));
    assert_eq!(l[0].plan().unwrap().of, 2);
    assert_eq!(l[1].plan().unwrap().of, 2);
    assert!(l[1].inv.tick(at(6.0)).is_empty());
}

#[test]
fn an_invitation_with_no_time_starts_in_the_default() {
    assert_eq!(LampsAsk::IN_MS, 11_000);
    let mut a = lamp("a");
    a.inv
        .invite("i", "c1", nod(), "", None, at(0.0), &V1)
        .unwrap();
    // It takes no more a second before the start.
    assert!(a.inv.tick(at(9.9)).is_empty());
    assert!(matches!(
        &a.inv.tick(at(10.0))[..],
        [Out::Ended { did: false, .. }]
    ));
}

#[test]
fn a_plan_that_hears_no_end_is_closed_once_every_claim_has_lapsed() {
    let mut l = pair();
    invite(&mut l, 0, "i", "c1", "b");
    join(&mut l, 1, "j", "c1");
    // The start is at 12 s; the longest claim an act can have is 30 s.
    for (i, x) in l.iter_mut().enumerate() {
        assert!(x.inv.tick(at(41.9)).is_empty(), "lamp {i}");
        let out = x.inv.tick(at(42.0));
        assert!(
            matches!(&out[..], [Out::Plan(p)] if p.state == LampsPlanState::Off
                && p.why.as_deref() == Some("no_outcome")),
            "lamp {i}: {out:?}"
        );
        assert!(x.inv.played("c1", true, "").is_empty());
    }
    // Free for the next one.
    invite(&mut l, 0, "i2", "c2", "b");
    assert!(l[1].inv.join("j2", "c2", at(2.0)).is_ok());
}

#[test]
fn a_plan_left_by_the_run_before_is_off_and_the_other_is_told() {
    let mut l = pair();
    invite(&mut l, 0, "i", "c1", "b");
    join(&mut l, 1, "j", "c1");
    let plan = l[1]
        .out
        .iter()
        .rev()
        .find_map(|o| match o {
            Out::Plan(p) => Some(p.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(plan.state, LampsPlanState::Agreed);
    let again = lamp("b");
    let out = again.inv.left_behind(&plan, at(3.0));
    assert!(
        matches!(&out[..], [Out::Send { to, data, .. }, Out::Plan(off)]
        if to.is_empty() && data["act"] == "stop" && data["code"] == "c1"
            && off.state == LampsPlanState::Off && off.why.as_deref() == Some("restarted"))
    );
    let Out::Plan(off) = &out[1] else {
        unreachable!()
    };
    off.check().unwrap();
    // Said once: what is off already stays as it is.
    assert!(again.inv.left_behind(off, at(4.0)).is_empty());
}

fn holds(scope: &str) -> pai_msgs::GateHold {
    pai_msgs::GateHold {
        scopes: vec![scope.into()],
        why: Some("stop".into()),
    }
}

/// A lamp the gate holds is not told it can, its join is refused, and its no says why. Once the
/// hold is over, as when a person speaks to it, the same invitation is joined.
#[test]
fn a_held_lamp_is_told_it_cant_until_the_hold_is_over() {
    let mut l = pair();
    l[1].inv.gate(holds("all"));
    invite(&mut l, 0, "i", "c1", "b");
    assert_eq!(l[1].why_not(), Some(Some("held".into())));
    assert_eq!(l[1].inv.join("j", "c1", at(1.0)), Err("held"));
    l[1].inv.gate(pai_msgs::GateHold {
        scopes: Vec::new(),
        why: None,
    });
    join(&mut l, 1, "j", "c1");
    assert_eq!(l[0].ended("i"), Some((true, None, None)));

    let mut l = pair();
    l[1].inv.gate(holds("own"));
    invite(&mut l, 0, "i", "c1", "b");
    let out = l[1].inv.decline("d", "c1", "").unwrap();
    deliver(&mut l, 1, out, at(2.0));
    assert!(matches!(
        &l[0].out[..],
        [.., Out::Ended { declined, .. }] if declined.len() == 1 && declined[0].why == "held"
    ));
}

/// Only what the invitation would do is weighed: a hold on the light leaves a move alone, and a
/// hold that comes after the invitation is heard refuses its join.
#[test]
fn a_hold_is_weighed_by_what_the_invitation_would_do() {
    let mut l = pair();
    l[1].inv.gate(holds("light"));
    invite(&mut l, 0, "i", "c1", "b");
    assert_eq!(l[1].why_not(), Some(None));
    l[1].inv.gate(holds("move"));
    assert_eq!(l[1].inv.join("j", "c1", at(1.0)), Err("held"));
}
