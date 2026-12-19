//! The coders of an AI gunner's state (docs/formats/checkpoint.md): its
//! target, barrel, reaction time, burst cycle, burst count and phase are all
//! read on the next tick, so all of them are coded.

use super::{Gunner, GunnerPhase};

crate::checkpoint_enum!(GunnerPhase {
    Idle = 0,
    Acquiring = 1,
    Tracking = 2,
    Firing = 3,
    Recovery = 4,
});

crate::checkpoint_struct!(Gunner {
    station,
    target,
    barrel,
    ready_at,
    cycle,
    bursts,
    in_burst,
    rounds,
    phase,
    last_tick,
});
