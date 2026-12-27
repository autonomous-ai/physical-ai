use super::Talks;
use crate::for_me::NoAnswer;
use crate::model::Unset;
use std::future::{Ready, pending, ready};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use tokio::sync::oneshot;

type Said = Result<&'static str, NoAnswer>;

fn none(why: &str) -> Said {
    Err(NoAnswer(why.into()))
}

fn nobody_asks() -> Ready<Said> {
    panic!("the judge's own was asked")
}

/// One that gave no answer to the question before.
async fn away() -> Talks {
    let talks = Talks::new(Arc::new(Unset));
    let own = || ready(Ok("own"));
    let said = talks.first(|_| ready(none("status 402")), own).await;
    assert_eq!(said, Ok("own"));
    talks
}

#[tokio::test]
async fn while_it_answers_nobody_else_is_asked() {
    let talks = Talks::new(Arc::new(Unset));
    // A word that can't be used is an answer too: it is in reach.
    for said in [Ok("theirs"), none("another word"), Ok("theirs")] {
        let theirs = said.clone();
        let heard = talks.first(|_| ready(theirs), nobody_asks).await;
        assert_eq!(heard, said);
    }
}

/// Nobody waits for one that is away: it hangs here, and the judge's own has the word.
#[tokio::test]
async fn once_it_gave_no_answer_nobody_waits_for_it() {
    let talks = away().await;
    let own = || ready(Ok("own"));
    let said = talks.first(|_| pending::<Said>(), own).await;
    assert_eq!(said, Ok("own"));
}

/// It answers after the judge's own did. Nobody uses that any more, but it is back, and the next is asked of it alone.
#[tokio::test]
async fn its_own_late_answer_tells_that_it_is_back() {
    let talks = away().await;
    let (answer, late) = oneshot::channel::<Said>();
    let theirs = |_| async { late.await.unwrap_or_else(|_| none("cut")) };
    let said = talks.first(theirs, || ready(Ok("own"))).await;
    assert_eq!(said, Ok("own"));
    assert!(answer.send(Ok("theirs")).is_ok());
    while talks.away.load(Ordering::Relaxed) {
        tokio::task::yield_now().await;
    }
    let said = talks.first(|_| ready(Ok("theirs")), nobody_asks).await;
    assert_eq!(said, Ok("theirs"));
}

/// Whichever of the two gives none, the other is waited for.
#[tokio::test]
async fn beside_each_other_one_answer_is_enough() {
    let talks = away().await;
    let (answer, slow) = oneshot::channel::<Said>();
    let theirs = |_| async { slow.await.unwrap_or_else(|_| none("cut")) };
    let own = || async {
        let _ = answer.send(Ok("theirs"));
        none("no answer in time")
    };
    let said = talks.first(theirs, own).await;
    assert_eq!(said, Ok("theirs"));

    let talks = away().await;
    let own = || async {
        tokio::task::yield_now().await;
        Said::Ok("own")
    };
    let said = talks.first(|_| ready(none("status 402")), own).await;
    assert_eq!(said, Ok("own"));
}

/// With no answer from either, the judge's own reason is told.
#[tokio::test]
async fn with_none_from_both_there_is_none() {
    let talks = away().await;
    let own = || ready(none("no answer in time"));
    let said = talks.first(|_| ready(none("status 402")), own).await;
    assert_eq!(said, none("no answer in time"));
}
