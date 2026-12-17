# 0001 / Single writer, multiple clients

Accepted for the initial slice. Keep the domain together until its interfaces stabilize. A flat roster allows direct lookup while ECS identities remain transient. Ordered completions avoid polling sleepers. Parallel proposals read the same state and indexed collection keeps tie-breaking independent of scheduling. Sequential evaluation stays the default because tiny batches often cost more to dispatch than to score.

Keep history outside the decision context. Avoid database IO on individual actions. A renderer may discard an obsolete presentation frame but never drive authoritative movement, contact or needs. Bevy and eframe remain client dependencies.
