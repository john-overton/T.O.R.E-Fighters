//! The coders of an AI aircraft's takeoff and landing sequence and its
//! ground start (docs/formats/checkpoint.md, stage H slice H4).
//!
//! `RunwayView`, `AirfieldAnchors`, `Phase`, `LandingReason` and
//! `LandingOrder` are leaf types coded in `checkpoint_shared.rs`. The runway
//! view a sequence or a ground start holds is a copied record, so it is
//! coded as a shared record: an aircraft's departure and every other
//! aircraft's sequence on the same runway cost one coding. `Situation`,
//! `Control`, `AirGuidance`, `Command` and `Step` are per-tick inputs and
//! outputs of `Sequence::step`, never held between ticks.

use super::pattern::{Leg, Pattern};
use super::{FuelHold, GroundStart, Kind, Lift, Sequence};
use crate::checkpoint::{Checkpoint, CheckpointError, Loader, Saver, invalid};

crate::checkpoint_struct!(GroundStart { end, order } shared { runway });

impl Checkpoint for Kind {
    fn save(&self, s: &mut Saver, _: Option<&Self>) -> Result<(), CheckpointError> {
        match self {
            Self::Departure => s.writer().write_varint(0),
            Self::Landing(reason) => {
                s.writer().write_varint(1);
                reason.save(s, None)?;
            }
        }
        Ok(())
    }
    fn load(l: &mut Loader<'_>, _: Option<&Self>) -> Result<Self, CheckpointError> {
        Ok(match l.reader().read_varint()? {
            0 => Self::Departure,
            1 => Self::Landing(Checkpoint::load(l, None)?),
            other => return invalid(format!("airfield Kind has no variant {other}")),
        })
    }
}

crate::checkpoint_struct!(Sequence {
    kind,
    phase,
    end,
    order,
    leg,
    queue_leg,
    leg_origin,
    stopping,
    spot,
    timer,
    next_check,
    liftoff_tick,
    slot,
    route,
    marshal_target,
    park,
    flaps_up,
    go_arounds,
    climb_away,
    abort,
    ground_trim,
    lift,
    hover_heading,
    pattern,
    landing_fuel,
    next_runway_check,
    fuel_hold,
    dumped_lbs,
} shared { runway });

crate::checkpoint_struct!(FuelHold {
    landing_fuel_lbs,
    centre,
});

crate::checkpoint_struct!(Pattern {
    leg,
    side,
    offset_ft,
    radius_ft,
    height_ft,
    cross_height_ft,
    base_along_ft,
    turn_along_ft,
    bank_deg,
    heavy,
    gate_ft,
    gate_judged,
    runway_ft,
    upwind_heading_deg,
});

crate::checkpoint_enum!(Leg {
    Join = 0,
    Entry = 1,
    Crossover = 2,
    Outbound = 3,
    Downwind = 4,
    Base = 5,
    Intercept = 6,
    Upwind = 7,
    Crosswind = 8,
});

crate::checkpoint_enum!(Lift {
    Conventional = 0,
    Rotor = 1,
    Jet = 2,
    ShortJet = 3,
});
