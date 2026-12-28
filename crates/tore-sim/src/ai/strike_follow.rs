//! A fixed-wing striker's follow-through (docs/spec/ai-strike.md, "Update
//! FOLLOW-THROUGH"; T.O.R.E opinionated change requested by John on
//! 2026-12-27): "The plane should continue its attack monitoring success,
//! and if it is safe to continue the attacking do so. If it is successful
//! and doesn't have any other targets to destroy then head back to base."
//!
//! - **Only what the target needs.** A guided round leaves only while the
//!   rounds already flying at the target (its own and its wing mates') would
//!   not destroy it if they hit ([`super::InFlight::covered`]); a pass with a
//!   fire-and-forget guided store goes on releasing at the store's cadence
//!   until they would, so a ship that takes two hits gets two.
//! - **Watch** ([`Phase::Assess`]): with enough rounds away and stores
//!   left, it holds off the target, outside known rings, until they land
//!   (their time of flight plus [`standoff::ROUND_MARGIN_S`] at most). Another
//!   target that needs rounds may be attacked meanwhile.
//! - **Then** the target alive: attack again; destroyed: the next target;
//!   none left: home. Each only while it is safe to go on
//!   ([`Strike::continue_safe`]); else it leaves at once.
//! - **Winchester** (John, 2026-12-27: "if they need to guide the weapon
//!   they stay in target, but if the weapon is fire and forget and the plane
//!   is winchester they egress then head home"): a laser weapon on its own
//!   spot is still guided to impact (the hold, slice ST-L) and it egresses
//!   after; a fire-and-forget last round sends it out at once.
//! - **Egress** ([`Phase::Egress`]): out of every known threat ring by the
//!   shortest way, then home, so the landing starts clear of the rings. With
//!   no ring about it, home at once.
//! - **The wing goes home together** (the plan John approved on
//!   2026-12-27, A6; the waiting is an agent decision): a striker that is
//!   done while a wing mate is still on the strike waits for it outside the
//!   rings, circling, and goes home with the last one.
//!
//! Helicopters fly the same rules with their own shapes
//! ([`super::helicopter::follow`], 2026-12-27); the gunship and a human's
//! takeover keep their own rules. A target a known SAM covers (the SAM check
//! of 2026-12-27): a heavy's ingress chooses before a known ring over the
//! target ([`Strike::ring_ahead`]), a heavy's unguided pass there is a
//! defended target unless it can bomb from outside the rings or above the
//! site's launch ceiling (`standoff`), the watch's and the wait's circles
//! bend round the rings ([`clear_of`]), and a finished striker's way to its
//! leader or home goes round the rings it knows ([`Strike::way_home`]).
use super::*;

/// The watch is not judged over before this long (fitted, agent): a round
/// released this tick is in the host's list only from the next one.
pub const ASSESS_SETTLE_TICKS: u64 = 2 * 120;
/// How often the egress works its way out again, ticks (fitted, agent).
pub const EGRESS_REPLAN_TICKS: u64 = 60;
/// The egress looks for the way out every this many degrees (fitted).
pub const EGRESS_STEP_DEG: f64 = 10.;
/// The egress walks each way out in steps of this many feet, out to
/// [`EGRESS_LOOK_FT`] (fitted).
pub const EGRESS_WALK_FT: f64 = 1_000.;
pub const EGRESS_LOOK_FT: f64 = 300_000.;
/// Waiting outside the rings for its wing, it circles by asking for this
/// much turn ahead of its heading, degrees (fitted, agent).
pub const WAIT_TURN_DEG: f64 = 30.;
/// A new way out replaces the one being flown only when it is shorter by
/// more than this, feet (fitted: no dithering between two near equals).
pub const EGRESS_KEEP_FT: f64 = 2_000.;
/// How far above a site's launch ceiling a heavy must fly for the site not
/// to count against its unguided pass, feet (SAM check, 2026-12-27; fitted,
/// agent): the rings' own margin ([`threat::RING_MARGIN_FT`]), for the
/// launcher's height over its ground point, the level pass's height
/// keeping and a defence's sink.
pub const CEILING_MARGIN_FT: f64 = threat::RING_MARGIN_FT;

impl Strike {
    /// Still on the strike, for its wing mates ([`WingFacts::busy`]): not
    /// home, and not done and waiting outside the rings.
    pub fn on_strike(&self) -> bool {
        !matches!(self.phase, Phase::Home | Phase::Egress)
    }

    /// A fixed-wing striker flown by the AI's own strike rules: the
    /// follow-through applies.
    pub(super) fn follows_through(&self, cx: &Context<'_>) -> bool {
        self.takeover.is_none()
            && matches!(
                cx.inputs.class,
                StrikeClass::Fighter | StrikeClass::Attack | StrikeClass::Heavy
            )
    }

    /// The selected store is a guided one that needs nothing more from the
    /// aircraft once it has left: a seeker missile, a JDAM, or a laser store
    /// on a spot that is not its own.
    pub(super) fn fire_and_forget(&self, cx: &Context<'_>) -> bool {
        match self.kind {
            Some(kind) if kind.seeker() => true,
            Some(StoreKind::Coordinate) => true,
            Some(StoreKind::Laser) => cx.inputs.lase.sensor.is_none(),
            _ => false,
        }
    }

    /// A pass of `pass` with the store in hand stays on after a release to
    /// see whether the target needs another round.
    pub(super) fn follows_up(&self, cx: &Context<'_>, pass: Pass) -> bool {
        pass != Pass::Dive && self.follows_through(cx) && self.fire_and_forget(cx)
    }

    /// No store it could use on a target has rounds left: winchester.
    pub(super) fn winchester(&self, cx: &Context<'_>) -> bool {
        let spot = cx.inputs.designator
            || cx.wing.designator
            || !cx.inputs.lase.spot_targets.is_empty()
            || self.manual_on(cx);
        !has_usable_store(&cx.inputs.stores, spot, cx.inputs.class)
    }

    /// Safe to go on attacking the target at `point` (John, 2026-12-27):
    /// the spec's safe test, no warning in 10 s and no hostile fighter
    /// inside 15 nm, and no known missile site covering the target unless
    /// the store in hand stands off (its pass plans a release outside the
    /// rings, or finds the target defended and leaves it). Damage and fuel
    /// send it home through the mission as before.
    pub(super) fn continue_safe(&self, cx: &Context<'_>, point: Option<Vector>) -> bool {
        self.quiet(cx)
            && !cx
                .picture
                .threats()
                .fighters
                .iter()
                .any(|f| f.distance_ft <= SAFE_FIGHTER_FT)
            && (self.stand_off_store(cx)
                || point.is_none_or(|t| {
                    // A heavy over a site that cannot fire that high
                    // attacks from outside its reach (SAM check,
                    // 2026-12-27).
                    let heavy = cx.inputs.class == StrikeClass::Heavy;
                    !cx.picture
                        .threats()
                        .hostile_defenses(cx.side)
                        .filter(|d| {
                            !heavy || d.missiles_reach_height(cx.own.position[1], CEILING_MARGIN_FT)
                        })
                        .any(|d| d.covers_with_missiles_for(t, cx.picture.echo()))
                }))
    }

    /// The strike is done: home, by way of the egress when a known ring is
    /// about it (John, 2026-12-27). Helicopters, the gunship and a
    /// takeover go home as before.
    pub(super) fn go_home(&mut self, cx: &Context<'_>) {
        self.target = None;
        self.assess_until = None;
        self.assess_ft = None;
        if !self.follows_through(cx) {
            self.enter(Phase::Home, cx.tick);
            return;
        }
        let rings = threat::jet_rings(cx.picture, cx.side);
        let out = escape_heading(&rings, cx.own.position, cx.own.heading_deg, None);
        if out.is_none() && !cx.wing.busy {
            self.enter(Phase::Home, cx.tick);
            return;
        }
        self.exit_heading_deg = out.map_or(cx.own.heading_deg, |(heading, _)| heading);
        self.holding = None;
        self.retargeted = false;
        self.enter(Phase::Egress, cx.tick);
    }

    /// The egress this step: home once it stands outside every known ring
    /// and no wing mate is still on the strike (it waits for them there);
    /// inside a ring the way out is worked again every half second.
    pub(super) fn step_egress(&mut self, cx: &Context<'_>) {
        let rings = threat::jet_rings(cx.picture, cx.side);
        if threat::inside(&rings, cx.own.position).is_none() {
            if !cx.wing.busy {
                self.enter(Phase::Home, cx.tick);
            }
            return;
        }
        if !cx
            .tick
            .saturating_sub(self.since)
            .is_multiple_of(EGRESS_REPLAN_TICKS)
        {
            return;
        }
        if let Some((heading, _)) = escape_heading(
            &rings,
            cx.own.position,
            cx.own.heading_deg,
            Some(self.exit_heading_deg),
        ) {
            self.exit_heading_deg = heading;
        }
    }

    /// The egress's steer: the way out at maximum speed, climbing as the
    /// exit does; clear of the rings and waiting for its wing, a level
    /// left-hand circle where it is, at its cruise speed.
    pub(super) fn egress_steer(&self, cx: &Context<'_>) -> Steer {
        let own = cx.own;
        let rings = threat::jet_rings(cx.picture, cx.side);
        if threat::inside(&rings, own.position).is_none() {
            return Steer::plain(
                clear_of(
                    &rings,
                    own.position,
                    wrap_deg(own.heading_deg - WAIT_TURN_DEG),
                    ring_look_ft(cx),
                ),
                hold_pitch_deg(own.position[1], self.cruise_altitude(cx)),
                level_speed(cx),
                false,
            );
        }
        let cap = self.cruise_ft.unwrap_or(own.position[1]) + EXIT_CLIMB_ABOVE_FT;
        Steer::plain(
            self.exit_heading_deg,
            if own.position[1] < cap {
                EXIT_CLIMB_DEG
            } else {
                hold_pitch_deg(own.position[1], cap)
            },
            SpeedRequest::Maximum,
            true,
        )
    }

    /// Starts watching the rounds flying at `target` land, for `seconds`
    /// (their time of flight) plus the margin at most, holding off it where
    /// it stands now (at least past its stand-off plan's turn away, and two
    /// turn radii).
    pub(super) fn enter_assess(&mut self, cx: &Context<'_>, target: u32, seconds: Option<f64>) {
        let at = known_position(cx.picture, target)
            .or_else(|| cx.inputs.solution.map(|s| s.target_position));
        let distance = at.map_or(0., |p| horizontal(cx.own.position, p));
        let plan = self
            .release_plan
            .map_or(0., |plan| plan.range_ft + plan.advance_ft);
        let turns = 2. * turn_radius_ft(cx.own.speed.0, cx.own.g_limit);
        self.target = Some(target);
        self.assess_ft = Some(distance.max(plan).max(turns));
        // With no time of flight known (a wing mate's round), the round is
        // taken to fly from here at the fallback speed.
        let seconds = seconds.unwrap_or(distance / standoff::ROUND_FALLBACK_FPS);
        let ticks = ((seconds.max(0.) + standoff::ROUND_MARGIN_S) * 120.).ceil() as u64;
        self.assess_until = Some(cx.tick + ticks);
        self.holding = None;
        self.retargeted = false;
        self.enter(Phase::Assess, cx.tick);
    }

    /// A pass whose fire-and-forget round has left: enough now flies at the
    /// target, or the store is empty. Winchester, it egresses at once; else
    /// it watches the rounds land.
    pub(super) fn after_release(&mut self, cx: &Context<'_>, target: u32, distance_ft: f64) {
        if self.winchester(cx) {
            self.go_home(cx);
            return;
        }
        let seconds = self
            .release_plan
            .map(|plan| plan.seconds)
            .or_else(|| {
                self.store(cx)
                    .and_then(|s| s.flight)
                    .map(|f| f.seconds_to(distance_ft))
            })
            .unwrap_or(distance_ft / standoff::ROUND_FALLBACK_FPS);
        self.enter_assess(cx, target, Some(seconds));
    }

    /// The watch this step (see the module notes). Another target that
    /// needs rounds is taken at once, if it is safe to go on; with none, it
    /// holds while its rounds fly, and goes home when nothing is left to
    /// watch or the watch has run out.
    pub(super) fn step_assess(&mut self, cx: &Context<'_>) {
        let watched = self.target;
        let dead = watched.filter(|id| match cx.inputs.solution.filter(|s| s.target == *id) {
            Some(s) => !s.target_alive,
            None => !standing(cx.picture, *id),
        });
        let next = match dead {
            Some(dead) => self
                .pick_target_where(cx, &|id| id != dead)
                .filter(|id| *id != dead),
            None => self.pick_target(cx),
        };
        if let Some(next) = next {
            self.follow_on(cx, next);
            return;
        }
        let settled = cx.tick.saturating_sub(self.since) >= ASSESS_SETTLE_TICKS;
        let flying = cx
            .inputs
            .in_flight
            .iter()
            .any(|f| f.own > 0 || (f.covered && standing(cx.picture, f.target)));
        let over = self.assess_until.is_some_and(|until| cx.tick >= until);
        if self.winchester(cx) || (settled && (!flying || over)) {
            self.go_home(cx);
        }
    }

    /// Goes on to `target` after a watch: toward it to choose its pass, or,
    /// when it is not safe to go on, home now (John, 2026-12-27).
    fn follow_on(&mut self, cx: &Context<'_>, target: u32) {
        let at = known_position(cx.picture, target);
        if !self.continue_safe(cx, at) {
            self.go_home(cx);
            return;
        }
        if self.target != Some(target) {
            self.pass_number = 0;
        }
        self.target = Some(target);
        self.assess_until = None;
        self.assess_ft = None;
        self.retargeted = false;
        self.enter(Phase::TurnBack, cx.tick);
    }

    /// The watch's steer: out from the target to the hold's radius, then a
    /// circle about it (the takeover's stand-off shape), at its cruise height
    /// and the speed it cruises at; inside a known ring, the shortest way out
    /// of it first.
    pub(super) fn assess_steer(&self, cx: &Context<'_>, target_at: Option<Vector>) -> Steer {
        let own = cx.own;
        let rings = threat::jet_rings(cx.picture, cx.side);
        let pitch = hold_pitch_deg(own.position[1], self.cruise_altitude(cx));
        if let Some((heading, _)) = escape_heading(&rings, own.position, own.heading_deg, None) {
            return Steer::plain(heading, pitch, SpeedRequest::Maximum, true);
        }
        let Some(point) = target_at else {
            return Steer::plain(own.heading_deg, pitch, level_speed(cx), false);
        };
        let radius = self.assess_ft.unwrap_or(0.).max(1.);
        let distance = horizontal(own.position, point);
        let inward = bearing_deg(own.position, point);
        let heading = if distance < radius {
            wrap_deg(inward + 180.)
        } else {
            let off = (90. - 45. * (distance - radius) / radius).clamp(45., 135.);
            wrap_deg(inward + off)
        };
        // The circle bends round a ring it would run into (SAM check of
        // 2026-12-27: it does not enter a ring after a stand-off release).
        let heading = clear_of(&rings, own.position, heading, ring_look_ft(cx));
        Steer::plain(heading, pitch, level_speed(cx), false)
    }

    /// In the ingress, the edge of a known land ring that covers the target
    /// at `target` is within [`ring_look_ft`] (or it is inside it already):
    /// the striker chooses now, before it flies in, so its stand-off plan
    /// or the defended-target rule decides outside the ring (SAM check of
    /// 2026-12-27, John: "If something can't be attacked due to SAM
    /// coverage and the bomber is aware of it, it should try to escape at a
    /// safe distance"). Otherwise the choice waits for
    /// [`CHOICE_DISTANCE_FT`], inside a ring that outreaches it. Heavies
    /// only (the coordinator's correction of 2026-12-27): fighters and attack
    /// aircraft choose as they did.
    pub(super) fn ring_ahead(&self, cx: &Context<'_>, target: Vector) -> bool {
        if self.takeover.is_some() || cx.inputs.class != StrikeClass::Heavy {
            return false;
        }
        let look = ring_look_ft(cx);
        let own = cx.own.position;
        let ship = |id: u32| {
            cx.picture
                .threats()
                .defenses
                .iter()
                .any(|d| d.id == id && d.facts.ship)
        };
        threat::jet_rings(cx.picture, cx.side).iter().any(|r| {
            !ship(r.id)
                && horizontal(r.centre, target) < r.radius_ft - threat::RING_MARGIN_FT
                && horizontal(r.centre, own) - r.radius_ft <= look
        })
    }
}

impl Strike {
    /// A finished striker's way to its leader or home, when the mission
    /// flies it by formation or its return to base (SAM check, 2026-12-27,
    /// John: "it should try to escape at a safe distance"): round the rings
    /// it knows, by the airfield sequence's own detour
    /// ([`crate::ai::threat_route::detour`]); inside a ring, the shortest
    /// way out first. With its leader (or home) inside a ring it knows, it
    /// waits outside on a level circle that bends round the rings. With the
    /// way clear the mission flies it as before (no steer). Fixed-wing AI
    /// strikers and AI helicopters only, not a takeover or the gunship
    /// (agent decisions).
    pub(super) fn way_home(&self, cx: &Context<'_>, mut order: Order) -> Order {
        let Some(dest) = cx.wing.rejoin else {
            return order;
        };
        let rotor = helicopter::follow::follows(self, cx);
        if !rotor && !self.follows_through(cx) {
            return order;
        }
        let rings = if rotor {
            threat::known_rings(cx.picture, cx.side)
        } else {
            threat::jet_rings(cx.picture, cx.side)
        };
        let own = cx.own;
        let heading = if threat::inside(&rings, dest).is_some() {
            match escape_heading(&rings, own.position, own.heading_deg, None) {
                Some((out, _)) => out,
                None => clear_of(
                    &rings,
                    own.position,
                    wrap_deg(own.heading_deg - WAIT_TURN_DEG),
                    ring_look_ft(cx),
                ),
            }
        } else {
            match crate::ai::threat_route::detour(&rings, own.position, dest) {
                Some([x, z]) => bearing_deg(own.position, [x, own.position[1], z]),
                None => return order,
            }
        };
        order.steer = Some(if rotor {
            helicopter::follow::home_steer(cx, heading)
        } else {
            Steer::plain(
                heading,
                hold_pitch_deg(own.position[1], self.cruise_altitude(cx)),
                level_speed(cx),
                false,
            )
        });
        order.activity = Some(Activity::ReturningToBase);
        order.homeward = true;
        order
    }
}

/// How far ahead the watch's circle, the wait outside the rings and the
/// ingress look for a ring: the stand-off plan's turn away, two turn radii
/// at its speed (fitted, agent).
pub fn ring_look_ft(cx: &Context<'_>) -> f64 {
    standoff::ADVANCE_TURNS * turn_radius_ft(cx.own.speed.0, cx.own.g_limit)
}

/// The heading nearest `heading`, on an [`EGRESS_STEP_DEG`] grid either
/// side (right first), whose next `look_ft` stays outside every ring;
/// `heading` itself when it does, or when none does (agent).
pub fn clear_of(rings: &[threat::Ring], own: Vector, heading: f64, look_ft: f64) -> f64 {
    let ahead = |h: f64| {
        let (s, c) = h.to_radians().sin_cos();
        [own[0] + s * look_ft, own[1], own[2] + c * look_ft]
    };
    if threat::clear(rings, own, ahead(heading)) {
        return heading;
    }
    let steps = (180. / EGRESS_STEP_DEG).round() as u32;
    for k in 1..=steps {
        for side in [1., -1.] {
            let h = wrap_deg(heading + side * f64::from(k) * EGRESS_STEP_DEG);
            if threat::clear(rings, own, ahead(h)) {
                return h;
            }
        }
    }
    heading
}

/// The way out of the rings `rings` from `own` (John, 2026-12-27: "leave
/// every known ring by the shortest safe way"): the heading, on a
/// [`EGRESS_STEP_DEG`] grid, whose straight line first stands outside every
/// ring soonest, and how far that is. Of equals, the one nearest the
/// present heading; `keep`, the way being flown, is kept unless another is
/// shorter by more than [`EGRESS_KEEP_FT`]. `None` outside every ring.
pub fn escape_heading(
    rings: &[threat::Ring],
    own: Vector,
    heading_deg: f64,
    keep: Option<f64>,
) -> Option<(f64, f64)> {
    threat::inside(rings, own)?;
    let out = |heading: f64| -> f64 {
        let (s, c) = heading.to_radians().sin_cos();
        let mut d = 0.;
        while d <= EGRESS_LOOK_FT {
            let p = [own[0] + s * d, own[1], own[2] + c * d];
            if threat::inside(rings, p).is_none() {
                return d;
            }
            d += EGRESS_WALK_FT;
        }
        f64::INFINITY
    };
    let steps = (360. / EGRESS_STEP_DEG).round() as u32;
    let mut best: Option<(f64, f64, f64)> = None;
    for k in 0..steps {
        let heading = f64::from(k) * EGRESS_STEP_DEG;
        let distance = out(heading);
        let turn = angle_difference(heading_deg, heading).abs();
        let better = best.is_none_or(|(_, d, t)| {
            distance < d - 1e-6 || ((distance - d).abs() <= 1e-6 && turn < t)
        });
        if better {
            best = Some((heading, distance, turn));
        }
    }
    let (heading, distance, _) = best?;
    if let Some(kept) = keep {
        let kept_distance = out(kept);
        if kept_distance <= distance + EGRESS_KEEP_FT {
            return Some((kept, kept_distance));
        }
    }
    Some((heading, distance))
}

#[cfg(test)]
#[path = "strike_follow_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "strike_follow_sam_tests.rs"]
mod sam_tests;
