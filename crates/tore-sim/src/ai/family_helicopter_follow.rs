//! A helicopter's follow-through (docs/spec/ai-strike.md, "Update
//! HELICOPTER FOLLOW-THROUGH"; John, 2026-12-27: "Yes lets make the same
//! changes for helicopters as well"). The fixed-wing rules
//! ([`super::super::follow`]) flown with the helicopter's own shapes:
//!
//! - **Its own rounds are seen.** A seeker round under `Rules::Energy` has
//!   no guidance of its own, so the host's guidance test never saw it; the
//!   host's count of the rounds flying at each target
//!   ([`super::super::InFlight`]) does.
//! - **Only what the target needs.** A guided round leaves only while the
//!   rounds already flying at the target (its own and its wing mates')
//!   would not destroy it if they hit. With a fire-and-forget store the
//!   pass goes on releasing at the store's cadence until they would, then
//!   ends; a store it guides (the AT-2's command link, a laser on its own
//!   spot) still leaves one round a pass and holds the line to impact.
//! - **Watch** ([`Phase::Assess`]): with stores left and enough rounds away
//!   at everything it could attack, it circles masked outside the rings it
//!   knows, at the hold-off's circle, until they land; then the target
//!   alive is attacked again, destroyed the next one is, none left it goes
//!   home. Safe to go on means its own threat rules as before: a threat
//!   sends it to its break and the masked run, and it resumes once quiet;
//!   a ring it knows decides the pass or the hold-off.
//! - **Winchester.** A round it guides is held to impact (the guide
//!   segment), then it leaves on its own exit; a fire-and-forget last round
//!   ends the pass at once and it leaves the same way. At the exit's end it
//!   goes home without turning back.
//! - **Home** ([`Phase::Egress`]): out of every ring it knows by the
//!   shortest way, masked, then home; with a wing mate still on the strike
//!   it waits for it outside the rings on the hold-off's circle, and goes
//!   home with the last one.
//!
//! The gunship and a human's takeover keep their own rules.
use super::*;
use crate::models::strike_class::StrikeClass;

/// The follow-through applies: the AI's own helicopter.
pub(crate) fn follows(s: &Strike, cx: &Context<'_>) -> bool {
    s.takeover.is_none() && cx.inputs.class == StrikeClass::Helicopter
}

/// A store the helicopter guides to impact: the AT-2's command link, or a
/// laser weapon on its own designator's spot.
pub(super) fn must_guide(kind: StoreKind, cx: &Context<'_>) -> bool {
    kind == StoreKind::Command || (kind == StoreKind::Laser && cx.inputs.designator)
}

/// A guided store that needs nothing more from it once it has left.
pub(super) fn fire_and_forget(s: &Strike, cx: &Context<'_>, kind: StoreKind) -> bool {
    follows(s, cx) && !kind.unguided() && !must_guide(kind, cx)
}

/// One of its own guided rounds flies at the target: the host's guidance
/// test, or the host's count of its rounds (which sees a seeker round under
/// `Rules::Energy`).
pub(super) fn round_flying(s: &Strike, cx: &Context<'_>, solution: Option<Solution>) -> bool {
    solution.is_some_and(|sol| sol.guided_in_flight)
        || (follows(s, cx) && s.target.is_some_and(|t| cx.inputs.own_flying(t) > 0))
}

/// Enough rounds fly at its target to destroy it if they hit.
pub(super) fn covered(s: &Strike, cx: &Context<'_>) -> bool {
    follows(s, cx) && s.target.is_some_and(|t| cx.inputs.covered(t))
}

/// Nothing left it would attack with (its forced station, else the store
/// [`choose_store`] would take).
pub(super) fn winchester(s: &Strike, cx: &Context<'_>) -> bool {
    match s.forced_station {
        Some(station) => !cx
            .inputs
            .stores
            .iter()
            .any(|st| st.station == station && st.rounds > 0),
        None => choose_store(&cx.inputs.stores, cx.inputs.designator).is_none(),
    }
}

/// The strike is done: home, by way of the egress while a ring it knows is
/// about it or a wing mate is still on the strike.
pub(super) fn go_home(s: &mut Strike, cx: &Context<'_>) {
    s.target = None;
    s.assess_until = None;
    s.assess_ft = None;
    s.heli.hold = None;
    s.heli.ahead = None;
    s.heli.approach = None;
    s.heli.standoff_ft = None;
    s.holding = None;
    let inside = threat::inside(&rings(s, cx), cx.own.position).is_some();
    if !follows(s, cx) || (!inside && !cx.wing.busy) {
        s.enter(Phase::Home, cx.tick);
        return;
    }
    s.exit_heading_deg = cx.own.heading_deg;
    s.enter(Phase::Egress, cx.tick);
}

/// The egress this step: home once outside every ring it knows with no
/// wing mate on the strike; outside them and waiting, it takes the
/// hold-off's circle there.
pub(super) fn step_egress(s: &mut Strike, cx: &Context<'_>) {
    let rings = rings(s, cx);
    if threat::inside(&rings, cx.own.position).is_some() {
        s.heli.hold = None;
        return;
    }
    if !cx.wing.busy {
        s.heli.hold = None;
        s.enter(Phase::Home, cx.tick);
        return;
    }
    if s.heli.hold.is_none() {
        let centre = threat::hold_centre(cx.own.position, &rings, cx.terrain);
        s.heli.hold = Some((centre, cx.tick));
    }
}

/// The egress's steer: inside a ring, straight out of it masked at its
/// strike speed (the exit's shape); outside, the hold-off's circle.
pub(super) fn egress_steer(s: &Strike, cx: &Context<'_>) -> Steer {
    let rings = rings(s, cx);
    match s.heli.hold {
        Some((centre, _)) if threat::inside(&rings, cx.own.position).is_none() => {
            hold_steer(cx, centre, &rings)
        }
        _ => {
            let own = cx.own;
            let ground = (own.position[1] - own.agl_ft).max(own.terrain_ahead_ft);
            Steer {
                heading_deg: clear_heading(&rings, own.position, own.heading_deg),
                pitch_deg: hold_pitch_deg(own.position[1], ground + MASK_AGL_FT),
                speed: strike_speed(cx),
                afterburner: false,
                bank_deg: None,
                handling: Handling::PLAIN,
            }
        }
    }
}

/// A finished helicopter's way home on `heading` ([`Strike::way_home`]):
/// masked, at its strike speed, as its egress flies.
pub(crate) fn home_steer(cx: &Context<'_>, heading: f64) -> Steer {
    let own = cx.own;
    let ground = (own.position[1] - own.agl_ft).max(own.terrain_ahead_ft);
    Steer {
        heading_deg: heading,
        pitch_deg: hold_pitch_deg(own.position[1], ground + MASK_AGL_FT),
        speed: strike_speed(cx),
        afterburner: false,
        bank_deg: None,
        handling: Handling::PLAIN,
    }
}

/// Nothing it could attack needs a round now: the target whose rounds it
/// should watch land, if any flies at a target still standing.
pub(super) fn watched(cx: &Context<'_>) -> Option<u32> {
    cx.inputs
        .in_flight
        .iter()
        .find(|f| f.covered && standing(cx.picture, f.target))
        .map(|f| f.target)
}

/// Starts watching the rounds at `target` land: their time of flight from
/// here (the store's table, else the fallback speed) plus the margin at
/// most, on the hold-off's circle where it is.
pub(super) fn enter_watch(s: &mut Strike, cx: &Context<'_>, target: u32) {
    let own = cx.own.position;
    let distance = known_position(cx.picture, target).map_or(0., |p| horizontal(own, p));
    let seconds = s
        .store(cx)
        .and_then(|st| st.flight)
        .map(|f| f.seconds_to(distance))
        .unwrap_or(distance / super::super::standoff::ROUND_FALLBACK_FPS);
    let ticks = ((seconds.max(0.) + super::super::standoff::ROUND_MARGIN_S) * 120.).ceil() as u64;
    s.target = Some(target);
    s.assess_until = Some(cx.tick + ticks);
    s.assess_ft = None;
    s.heli.ahead = None;
    s.heli.approach = None;
    s.heli.standoff_ft = None;
    s.heli.announced = false;
    s.heli.hold = Some((threat::hold_centre(own, &rings(s, cx), cx.terrain), cx.tick));
    s.holding = None;
    s.enter(Phase::Assess, cx.tick);
}

/// The watch this step: a target that needs rounds is chosen at once;
/// with none, it holds while its rounds fly and goes home when nothing is
/// left to watch or the watch has run out.
pub(super) fn step_watch(s: &mut Strike, cx: &Context<'_>) {
    if pick(s, cx).is_some() {
        // The circle is the watch's, not a hold-off's: the choice starts its
        // own.
        s.heli.hold = None;
        choose(s, cx);
        return;
    }
    let settled = cx.tick.saturating_sub(s.since) >= super::super::follow::ASSESS_SETTLE_TICKS;
    let flying = cx
        .inputs
        .in_flight
        .iter()
        .any(|f| f.own > 0 || (f.covered && standing(cx.picture, f.target)));
    let over = s.assess_until.is_some_and(|until| cx.tick >= until);
    if winchester(s, cx) || (settled && (!flying || over)) {
        go_home(s, cx);
    }
}

/// The watch's steer: the hold-off's circle (round any ring on the way, and
/// out of one first).
pub(super) fn watch_steer(s: &Strike, cx: &Context<'_>) -> Option<Steer> {
    s.heli
        .hold
        .map(|(centre, _)| hold_steer(cx, centre, &rings(s, cx)))
}

#[cfg(test)]
#[path = "family_helicopter_follow_tests.rs"]
mod tests;
