//! Exclusive claims over a resource selected by the caller. The owning
//! subsystem saves the holder in its existing record. Callers claim in
//! simulation commit order, which uses resident ID to break same-minute ties.

/// First successful claimant wins. Write the returned holder before offering
/// the resource again.
pub(super) fn reserve<H>(current: Option<H>, holder: H) -> Option<H> {
    current.is_none().then_some(holder)
}

/// Run a handoff only for the current holder. The handoff must validate its
/// destination before making any writes and leave the claim intact on failure.
pub(super) fn commit<H: Eq, T>(
    current: Option<H>,
    holder: H,
    handoff: impl FnOnce() -> Option<T>,
) -> Option<T> {
    (current == Some(holder)).then(handoff).flatten()
}

/// Clear only the claim record. Any unloading or return is a separate handoff.
pub(super) fn release<H: Eq>(current: Option<H>, holder: H, clear: impl FnOnce()) {
    let _ = commit(current, holder, || Some(clear()));
}
