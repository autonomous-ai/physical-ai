//! Audit the opening tag against a second Seat on the same bus inputs.
//! Only the second one receives an activity clock and a drink.
use super::*;
use pai_msgs::{Doing, DoingSeen};
use serde_json::json;

const S: u64 = 1_000_000;
const RETURN: u64 = 600 * S;

#[derive(Clone, Copy, Debug)]
enum Return {
    Same,
    Different,
    AwaitSame,
    AwaitOther,
    Restore,
    Correct,
    Unconfirmed,
    Saved,
}

fn inputs(kind: Return, at: u64, delay: u64) -> Batch {
    let mut batch = Batch {
        presence: Some((
            serde_json::from_value(json!({"someone":true,"nobody_s":0})).unwrap(),
            at,
        )),
        ..Batch::default()
    };
    let (id, number) = if matches!(kind, Return::Saved) && (594 * S..599 * S).contains(&at) {
        ("f3", "f3")
    } else if at < 599 * S {
        ("f1", "f1")
    } else if at < RETURN {
        ("", "")
    } else {
        let late = at >= RETURN + delay;
        let n = match (kind, late) {
            (Return::AwaitSame | Return::AwaitOther, false) => "",
            (Return::Same | Return::AwaitSame | Return::Saved, _)
            | (Return::Restore, true)
            | (Return::Correct, false) => "f1",
            _ => "f2",
        };
        ("f2", n)
    };
    let faces = if id.is_empty() {
        json!([])
    } else {
        json!([{"id":id,"xmin":0.3,"xmax":0.5,"ymin":0.3,"ymax":0.6,"confidence":0.95}])
    };
    let mut picture: FacesAged = serde_json::from_value(json!({"faces":faces})).unwrap();
    if id == "f2"
        && number == "f2"
        && matches!(
            kind,
            Return::Different | Return::AwaitOther | Return::Correct
        )
    {
        picture.unlike.insert("f2".into(), vec!["f1".into()]);
    }
    if id == "f2" && number == "f1" && !matches!(kind, Return::Correct) {
        picture.again.insert("f2".into(), "f1".into());
    }
    let people = if number.is_empty() {
        json!([])
    } else {
        json!([{"track":number,"ids":[id],"near":true}])
    };
    batch.faces = Some(picture);
    batch.world = Some(serde_json::from_value(json!({"people":people})).unwrap());
    batch
}

fn case(kind: Return, delay: u64, offset: u64) -> (Counts, usize, u32, u32, bool) {
    let mut replay = Replay {
        next: 590 * S + offset,
        ..Replay::default()
    };
    let mut direct = Seat::default();
    let mut held = 0;
    let mut sample = 590 * S;
    while replay.next <= 606 * S + offset {
        let at = replay.next;
        if at >= sample {
            replay.batch = inputs(kind, sample, delay);
            sample += S / 4;
        }
        assert_eq!(direct.whose(), replay.seat.whose());
        assert_eq!(direct.face(), replay.seat.face());
        replay.tick();
        let inputs = replay.read.inputs(true, true, at);
        let desk = gate::may_request(&gate::Inputs {
            privacy_open: Some(true),
            asleep: Some(false),
            ..inputs
        });
        let plan = direct.step(
            &Now {
                now_us: at,
                inputs: &inputs,
                seen: &replay.read.on_track(at),
                stood_up: false,
                forgot: false,
                posture_gate: desk,
                desk,
                watching: false,
            },
            &[],
            &Begin {
                arrived_us: 0,
                more: false,
                break_is_standing: false,
                stood_up_us: None,
            },
        );
        if at == 590 * S + offset {
            direct.sitting_mut().unwrap().saw(
                &[DoingSeen {
                    what: Doing::Drinking,
                    confidence: 1.,
                }],
                at,
            );
        }
        if at >= RETURN && plan.sitting.holds() {
            held += 1;
        }
        if at == 606 * S + offset {
            assert!(desk.is_ok() && !plan.sitting.holds());
        }
    }
    let now = direct.sitting().unwrap().doing(606 * S + offset);
    assert_eq!(now.break_s_ago, now.ate_s_ago);
    (
        replay.count,
        held,
        now.break_s_ago,
        now.drank_s_ago,
        now.seen.is_some_and(|s| s.drank),
    )
}

#[test]
fn opening_and_settled_clock() {
    use Return::*;
    let delayed = [S / 4, S / 2, S, 2 * S, 4 * S];
    for kind in [
        Same,
        Different,
        AwaitSame,
        AwaitOther,
        Restore,
        Correct,
        Unconfirmed,
        Saved,
    ] {
        let delays: &[u64] = match kind {
            AwaitSame | AwaitOther | Restore | Correct => &delayed,
            _ => &[0],
        };
        for &delay in delays {
            for offset in [0, 25_000, 50_000, 75_000] {
                let (counts, held, age, drink, mark) = case(kind, delay, offset);
                let tags = (counts.same, counts.saved, counts.fresh, counts.later_back);
                let clocks = (age, drink, mark);
                println!("{kind:?} {delay} {offset} {tags:?} {held} {clocks:?}");
                assert_eq!(held > 0, matches!(kind, AwaitSame | AwaitOther));
                let expected = match kind {
                    Same | AwaitSame | Correct => (1, 0, 0, 0),
                    Saved => (0, 1, 0, 0),
                    Restore => (0, 0, 1, 1),
                    Different | AwaitOther | Unconfirmed => (0, 0, 1, 0),
                };
                assert_eq!(tags, expected);
                let expected = match kind {
                    Same | AwaitSame | Saved | Restore => (606, 16, true),
                    Different | Correct | AwaitOther => (6, 6, false),
                    Unconfirmed => (606, 606, false),
                };
                assert_eq!(clocks, expected);
            }
        }
    }
}
