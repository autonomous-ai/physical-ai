//! Whether the wall clock is set (#830, `docs/offline.md`). The lamp has no
//! battery clock: after power it starts at its last saved time until a time
//! client sets it, and with no internet it stays wrong.

/// Whether the kernel's clock is kept by a network time client, read as
/// systemd's `ntp_synced()` reads it for `timedatectl`: `adjtimex` with
/// nothing to change, unsynchronised status off and a maximum error under
/// 16 s. Reading needs no privilege. The only unsafe call here: the
/// standard library and rustix do not wrap `adjtimex`, and with `modes`
/// zero it only reads into the struct it is given.
#[cfg(target_os = "linux")]
#[allow(unsafe_code)]
pub fn clock_synced() -> Option<bool> {
    // SAFETY: an all-zero `timex` is valid; with `modes` zero the call only
    // fills it in and changes nothing.
    let mut timex: libc::timex = unsafe { std::mem::zeroed() };
    // SAFETY: `timex` is a valid, exclusively borrowed `struct timex`.
    let state = unsafe { libc::adjtimex(&mut timex) };
    if state < 0 {
        return None;
    }
    Some(timex.status & libc::STA_UNSYNC == 0 && timex.maxerror < 16_000_000)
}

/// Whether the kernel's clock is kept right, as systemd's `ntp_synced()` answers it for
/// `timedatectl`'s `NTPSynchronized`: by the maximum error alone. It passes over `STA_UNSYNC`,
/// which a time client may leave on to keep the kernel off the RTC, so a clock that chrony keeps
/// answers yes. [`clock_synced`] asks for that flag off too.
#[cfg(target_os = "linux")]
#[allow(unsafe_code)]
pub fn ntp_synced() -> Option<bool> {
    // SAFETY: an all-zero `timex` is valid; with `modes` zero the call only
    // fills it in and changes nothing.
    let mut timex: libc::timex = unsafe { std::mem::zeroed() };
    // SAFETY: `timex` is a valid, exclusively borrowed `struct timex`.
    let state = unsafe { libc::adjtimex(&mut timex) };
    (state >= 0).then(|| error_is_bounded(timex.maxerror))
}

/// Under 16 s: the kernel starts there, and grows back to it once nothing sets the clock.
#[cfg(target_os = "linux")]
fn error_is_bounded(maxerror_us: libc::c_long) -> bool {
    maxerror_us < 16_000_000
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    #[test]
    fn a_clock_is_kept_while_its_greatest_error_is_under_sixteen_seconds() {
        assert!(super::error_is_bounded(0));
        assert!(super::error_is_bounded(15_999_999));
        assert!(!super::error_is_bounded(16_000_000));
    }
}

/// Elsewhere the kernel cannot be asked.
#[cfg(not(target_os = "linux"))]
pub fn ntp_synced() -> Option<bool> {
    None
}

/// Elsewhere the kernel cannot be asked.
#[cfg(not(target_os = "linux"))]
pub fn clock_synced() -> Option<bool> {
    None
}
