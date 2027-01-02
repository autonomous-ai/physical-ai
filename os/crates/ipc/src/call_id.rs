//! An id for one ask, which no other ask has.
use std::{
    sync::{
        OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

/// A call id no other call has, this process's or an earlier one's with
/// the same pid: a part keeps its last answers by caller and id, and a
/// reused id would be given the old answer.
pub fn call_id(prefix: &str) -> String {
    static CALLS: AtomicU64 = AtomicU64::new(0);
    static STARTED: OnceLock<u128> = OnceLock::new();
    let started = STARTED.get_or_init(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos())
    });
    format!(
        "{prefix}.{}.{started}.{}",
        std::process::id(),
        CALLS.fetch_add(1, Ordering::Relaxed)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_two_calls_share_an_id() {
        let first = call_id("skills");
        let second = call_id("skills");
        assert_ne!(first, second);
        assert!(first.starts_with(&format!("skills.{}.", std::process::id())));
    }
}
