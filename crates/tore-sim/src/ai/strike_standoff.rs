//! A fixed-wing striker's stand-off release outside known rings
//! (docs/spec/ai-strike.md, "Stand-off reach"; T.O.R.E opinionated change,
//! John 2026-10-29: "If an attack aircraft can hit outside of range safely
//! of known threats AI should do that").
//!
//! With a stand-off store selected (a seeker missile, or a guided store
//! released on its sight's bar: a guided bomb, a laser store on a spot
//! that is not its own) and a known defence whose reach covers the target,
//! the striker checks its usual release point: the seeker's fire range, or
//! the sight's bar. When that point and the turn away after it stand outside
//! every known ring ([`threat::jet_rings`]), the plan is that point. Else
//! it looks farther out along its line to the target, on the
//! [`reach::SHOT_STEP_FT`] grid, to the store's reliable reach
//! ([`reach::reliable`], the host's exact-point answers): the nearest range
//! whose release point and turn stand outside every ring is its plan
//! ([`ReleasePlan`]). It releases there once the store reaches
//! ([`super::Solution::reaches`]), turns away from the target and opens to
//! the plan's range plus its turn plus [`STANDOFF_EXIT_FT`] before it turns
//! back. With no defence covering the target the pass is flown as before.
//! The pass types, the line flown and the committed-to-release window are
//! unchanged; the window times the planned release.
//!
//! With a defence covering the target and no such range (the ring outreaches
//! the store), the target is **defended** ([`Planning::Blocked`]): since
//! 0.2.3 the striker does not press into the ring. It takes another target
//! that ring does not cover, or goes home, and says so on the radio
//! (docs/spec/ai-strike.md, "Update SA6-ABORT"; T.O.R.E opinionated change
//! requested by John on 2026-12-19).
use super::reach::{self, ShotLaunch};
use super::{Context, Pass, Solution, StoreKind, Strike, bearing_deg, horizontal, turn_radius_ft};
use crate::ai::helicopter_threat as threat;
use crate::attitude::Vector;
use crate::models::strike_class::StrikeClass;

/// A pass that has closed this far inside its planned range without
/// releasing gives the plan up and is flown as before; or, while its last
/// stand-off round still flies, ends there (fitted, agent).
pub const PLAN_SLACK_FT: f64 = 2_000.;
/// After a stand-off release the exit opens this far past the plan's range
/// and turn before it turns back (fitted, agent, as the helicopter's
/// stand-off exit).
pub const STANDOFF_EXIT_FT: f64 = 6_000.;
/// A stand-off round is taken to fly its time of flight plus this, seconds
/// (fitted, agent).
pub const ROUND_MARGIN_S: f64 = 5.;
/// The turn away after the release carries the striker on toward the target
/// by this many turn radii at its speed (fitted, agent: a level turn's
/// half circle reaches one radius ahead; the input-only adapter turns more
/// gently than the limit).
pub const ADVANCE_TURNS: f64 = 2.;
/// A round's time of flight from a usual release the host gives no answer
/// for is its range at this speed, ft/s (fitted, agent: only the striker's
/// wait for its round reads it).
pub const ROUND_FALLBACK_FPS: f64 = 1_000.;

/// A stand-off release planned outside known rings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReleasePlan {
    /// The release's ground range from the target, feet.
    pub range_ft: f64,
    /// The round's time of flight from there, seconds.
    pub seconds: f64,
    /// How far the turn away carries it on toward the target, feet.
    pub advance_ft: f64,
}

/// What the stand-off planner found for the pass in hand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Planning {
    /// No stand-off applies: not a stand-off store, a takeover, or no known
    /// defence covers the target; or no release clears the rings and only
    /// ships' rings cover the target, or the store is anti-radiation. The
    /// pass is flown as before.
    None,
    /// A release outside every ring.
    Plan(ReleasePlan),
    /// A known land defence covers the target and no reliable range within
    /// the store's reach stands clear of the rings: the target is defended.
    /// The land defence whose ring covers the target, the largest when
    /// several do.
    Blocked { ring: u32 },
}

/// What [`Strike::update_release_plan`] tells the pass this step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum PlanStep {
    /// Fly on (with the plan, if there is one).
    Fly,
    /// Back at its plan while its last stand-off round flies: the pass ends
    /// here.
    EndHere,
    /// The target is defended ([`Planning::Blocked`]).
    Blocked { ring: u32 },
}

/// The point `range_ft` from `target` toward `own`, on the ground.
fn toward(target: Vector, own: Vector, range_ft: f64) -> Vector {
    let b = bearing_deg(target, own).to_radians();
    [
        target[0] + b.sin() * range_ft,
        own[1],
        target[2] + b.cos() * range_ft,
    ]
}

impl Strike {
    /// The stand-off release the pass has planned now, if any (the driver's
    /// `PLAN` line).
    pub fn release_plan(&self) -> Option<ReleasePlan> {
        self.release_plan
    }

    /// The selected store is one a stand-off release is planned for.
    pub(super) fn stand_off_store(&self, cx: &Context<'_>) -> bool {
        match self.kind {
            Some(kind) if kind.seeker() => true,
            Some(StoreKind::Coordinate) => true,
            // A laser store on its own spot holds the spot after the
            // release (slice ST-L): it stays at the target.
            Some(StoreKind::Laser) => cx.inputs.lase.sensor.is_none(),
            _ => false,
        }
    }

    /// The stand-off release for the pass in hand at a target at `target`:
    /// planned, blocked, or none (see the module notes).
    pub(super) fn plan_release(
        &self,
        cx: &Context<'_>,
        target: Vector,
        solution: Option<Solution>,
    ) -> Planning {
        if self.takeover.is_some() {
            return Planning::None;
        }
        if !self.stand_off_store(cx) {
            return self.unguided_cover(cx, target, solution);
        }
        let Some(store) = self.store(cx) else {
            return Planning::None;
        };
        // A store from a bay is released with the doors open: the ring the
        // open bay shows is the one its release point, its turn away and the
        // target's cover are judged by, so the doors open outside it
        // (docs/spec/ai-strike.md, "Stealth against threat rings").
        let rings = threat::jet_rings_bay(cx.picture, cx.side, store.bay);
        // Only a known defence whose own reach covers the target changes the
        // pass.
        if covering(&rings, target).is_none() {
            return Planning::None;
        }
        // Only a land site's ring makes the target defended: a ship's
        // defences come with every anti-ship strike, which presses as
        // before (agent decision, 0.2.3: the AS-16 heavies' anti-ship runs).
        // An anti-radiation store is the SEAD wing's: it goes for the radars
        // as before, whatever outranges it (the Wild Weasel's job).
        let sead = store.kind == StoreKind::AntiRadiation;
        let land: Vec<threat::Ring> = rings
            .iter()
            .filter(|r| {
                !cx.picture
                    .threats()
                    .defenses
                    .iter()
                    .any(|d| d.id == r.id && d.facts.ship)
            })
            .copied()
            .collect();
        let cover = covering(&land, target).filter(|_| !sead);
        let own = cx.own;
        let height = own.position[1] - target[1];
        // A guided bomb's usual point is its sight's bar: with no bar yet
        // there is nothing to judge, and the pass flies on.
        let usual = if store.kind.seeker() {
            reach::ground_reach(store.fire_range_from(height), height)
        } else {
            match solution.and_then(|s| s.bar_ft) {
                Some(bar) => bar,
                None => return Planning::None,
            }
        };
        let advance = ADVANCE_TURNS * turn_radius_ft(own.speed.0, own.g_limit);
        let safe = |range: f64| {
            let point = toward(target, own.position, range);
            let end = toward(target, own.position, (range - advance).max(0.));
            threat::inside(&rings, point).is_none() && threat::clear(&rings, point, end)
        };
        let launch = ShotLaunch {
            target_ft: target[1],
            height_ft: height,
            speed_fps: own.speed.0,
        };
        if safe(usual) {
            // Its usual release already stands outside: it stays where it
            // was, and the plan keeps the turn away after it.
            let seconds = cx
                .inputs
                .shots
                .shot(store.station, launch, reach::on_grid(usual))
                .unwrap_or(usual / ROUND_FALLBACK_FPS);
            return Planning::Plan(ReleasePlan {
                range_ft: usual,
                seconds,
                advance_ft: advance,
            });
        }
        let cap = reach::ground_reach(store.maximum_range_ft, height);
        reach::ranges_beyond(usual, cap)
            .filter(|range| safe(*range))
            .find_map(|range| {
                reach::reliable(&cx.inputs.shots, store.station, launch, range).map(|seconds| {
                    ReleasePlan {
                        range_ft: range,
                        seconds,
                        advance_ft: advance,
                    }
                })
            })
            .map_or(
                cover.map_or(Planning::None, |ring| Planning::Blocked { ring }),
                Planning::Plan,
            )
    }

    /// An unguided store's pass at a target a known land missile site
    /// covers (T.O.R.E opinionated change requested by John on 2026-12-27:
    /// "If something can't be attacked due to SAM coverage and the bomber is
    /// aware of it, it should try to escape at a safe distance. If it can
    /// attack outside attack range that is fine"): the target is defended
    /// ([`Planning::Blocked`]) unless a level pass's release from here (the
    /// host's impact if released now: the bombs' throw ahead of it) and its
    /// turn away after it stand outside every ring; any other pass releases
    /// over the target, inside the ring. Only a site whose missiles reach the
    /// target counts (a gun's ring does not, nor a ship's), and only heavies
    /// (the coordinator's correction of 2026-12-27 on John's "keep the AI as
    /// is" and "the bomber": fighters and attack aircraft keep their pass
    /// choice). A site that cannot fire at the bomber's height (its launch
    /// ceiling over its own ground, [`super::follow::CEILING_MARGIN_FT`]
    /// to spare) neither covers the target nor blocks the release or the
    /// turn: the bomber attacks from outside its reach, which John said is
    /// fine (agent decisions).
    fn unguided_cover(
        &self,
        cx: &Context<'_>,
        target: Vector,
        solution: Option<Solution>,
    ) -> Planning {
        if self.takeover.is_some()
            || cx.inputs.class != StrikeClass::Heavy
            || !self.kind.is_some_and(StoreKind::unguided)
        {
            return Planning::None;
        }
        let Some(store) = self.store(cx) else {
            return Planning::None;
        };
        let height = cx.own.position[1];
        let margin = super::follow::CEILING_MARGIN_FT;
        let reaches = |id: u32| {
            cx.picture
                .threats()
                .hostile_defenses(cx.side)
                .any(|d| d.id == id && d.reaches_height(height, margin))
        };
        let rings: Vec<threat::Ring> = threat::jet_rings_bay(cx.picture, cx.side, store.bay)
            .into_iter()
            .filter(|r| reaches(r.id))
            .collect();
        let echo = cx.picture.echo();
        let sam = |id: u32| {
            cx.picture.threats().hostile_defenses(cx.side).any(|d| {
                d.id == id
                    && !d.facts.ship
                    && d.covers_with_missiles_for(target, echo)
                    && d.missiles_reach_height(height, margin)
            })
        };
        let sams: Vec<threat::Ring> = rings.iter().filter(|r| sam(r.id)).copied().collect();
        let Some(ring) = covering(&sams, target) else {
            return Planning::None;
        };
        let own = cx.own;
        let throw = match self.pass {
            Some(Pass::Level) => solution
                .and_then(|s| s.impact)
                .map_or(0., |i| horizontal(own.position, i)),
            _ => 0.,
        };
        let advance = ADVANCE_TURNS * turn_radius_ft(own.speed.0, own.g_limit);
        let point = toward(target, own.position, throw);
        let end = toward(target, own.position, (throw - advance).max(0.));
        if throw > 0.
            && threat::inside(&rings, point).is_none()
            && threat::clear(&rings, point, end)
        {
            Planning::None
        } else {
            Planning::Blocked { ring }
        }
    }

    /// Plans the pass's stand-off release again this step, before it
    /// releases: a ring learned since, or a new height, may move it. A pass
    /// that has closed [`PLAN_SLACK_FT`] inside its plan without releasing
    /// gives it up (and is flown as before), unless its last stand-off
    /// round still flies: then it ends there ([`PlanStep::EndHere`]). A
    /// target no release outside the rings can reach is reported
    /// ([`PlanStep::Blocked`]).
    pub(super) fn update_release_plan(
        &mut self,
        cx: &Context<'_>,
        target: Vector,
        solution: Option<Solution>,
    ) -> PlanStep {
        if self.released > 0 {
            return PlanStep::Fly;
        }
        if self.plan_dropped {
            self.release_plan = None;
            return PlanStep::Fly;
        }
        let planning = self.plan_release(cx, target, solution);
        self.release_plan = match planning {
            Planning::Plan(plan) => Some(plan),
            Planning::None | Planning::Blocked { .. } => None,
        };
        if let Planning::Blocked { ring } = planning {
            return PlanStep::Blocked { ring };
        }
        let Some(plan) = self.release_plan else {
            return PlanStep::Fly;
        };
        if horizontal(cx.own.position, target) < plan.range_ft - PLAN_SLACK_FT {
            if self.round_flying(cx.tick) {
                return PlanStep::EndHere;
            }
            self.plan_dropped = true;
            self.release_plan = None;
        }
        PlanStep::Fly
    }

    /// The planned release is due: the store reaches from here and the
    /// striker is at or inside the plan's range.
    pub(super) fn planned_due(&self, cx: &Context<'_>, target: Vector, s: &Solution) -> bool {
        self.release_plan
            .is_some_and(|plan| s.reaches && horizontal(cx.own.position, target) <= plan.range_ft)
    }

    /// The pass released on a plan: its round flies for the plan's time.
    pub(super) fn released_on_plan(&mut self, tick: u64) {
        if let Some(plan) = self.release_plan {
            let ticks = ((plan.seconds + ROUND_MARGIN_S) * 120.).ceil() as u64;
            self.standoff_until = Some(tick + ticks);
        }
    }

    /// Its last stand-off round still flies.
    fn round_flying(&self, tick: u64) -> bool {
        self.standoff_until.is_some_and(|until| tick < until)
    }

    /// The pass in hand is a stand-off: it released on its plan, or ended
    /// at the plan while its last round flies. The exit then turns away from
    /// the target.
    pub(super) fn standing_off(&self, tick: u64) -> bool {
        self.release_plan.is_some() && (self.released > 0 || self.round_flying(tick))
    }

    /// The exit distance after a stand-off: the plan's range, its turn and
    /// [`STANDOFF_EXIT_FT`].
    pub(super) fn standoff_exit_ft(&self, tick: u64) -> Option<f64> {
        self.release_plan
            .filter(|_| self.standing_off(tick))
            .map(|plan| plan.range_ft + plan.advance_ft + STANDOFF_EXIT_FT)
    }
}

/// The ring among `rings` whose defence's own reach covers `target` (the
/// ring less its margin), the largest when several do.
pub(super) fn covering(rings: &[threat::Ring], target: Vector) -> Option<u32> {
    rings
        .iter()
        .filter(|r| horizontal(r.centre, target) < r.radius_ft - threat::RING_MARGIN_FT)
        .max_by(|a, b| a.radius_ft.total_cmp(&b.radius_ft).then(b.id.cmp(&a.id)))
        .map(|r| r.id)
}

#[cfg(test)]
#[path = "strike_standoff_tests.rs"]
mod tests;
