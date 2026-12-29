//! The AI gunner: one crew member per turret station (2026-12-19).
//!
//! A slewed gun (the B-52's tail gun, the Tu-26's and Tu-95's turrets;
//! [`crate::combat::slew`]) is worked by its own gunner, not by the pilot.
//! John asked on 2026-12-19 for the bombers' guns to be done right in 0.2.3
//! ("Turrets should pick their own targets"). Retail runs an AI aircraft's
//! weapons in an engine weapons procedure separate from the pilot's script,
//! and a mount with slew limits turns toward its led target inside its arcs
//! (docs/spec/ai-gun-employment.md, "Bomber gunners"). Everything else here
//! is fitted or opinionated:
//!
//! - **Its own target** (opinionated, John 2026-12-19; the rule is an agent
//!   decision): the closest hostile aircraft the aircraft's own sensors hold
//!   whose lead point is inside the turret's arcs and range. A contact just
//!   outside the arcs ([`ENTRY_MARGIN_DEG`]) is tracked so the barrel is
//!   already coming round, but never fired on. The gunner keeps its target
//!   while it stays in reach unless another comes inside
//!   [`SWITCH_RANGE_SHARE`] of its range, or the kept one has left the arcs
//!   while another is in them. The pilot's target plays no part.
//! - **A barrel with state** (fitted): heading and pitch from the mount's
//!   rest direction, inside the arcs. Each tick it closes on the gunner's aim
//!   point with a time constant ([`BARREL_LAG_S`], the tracking lag), helped
//!   by the gunner's share of the lead's own angular rate ([`RATE_AID`]),
//!   both by skill, and no faster than [`BARREL_SLEW_DEG_PER_S`]. A fighter
//!   that sweeps the mount faster than that cannot be followed.
//! - **Reaction and aim by skill** (opinionated, John 2026-12-19: 75 percent
//!   of rounds hit at Ace, 15 points less a level; the realisation is fitted;
//!   since rounds carry the aircraft's velocity, John kept the lower shares
//!   that gives, 2026-12-22, [`REFERENCE_HIT_SHARE`]):
//!   the first burst at a new target waits [`REACTION_S`], and the aim point
//!   is the lead moved by an aim error ([`AIM_ERROR_DEG`], redrawn for every
//!   burst). Each round then leaves with a small scatter of its own
//!   ([`crate::combat::slew::ROUND_SCATTER_DEG`]) and the gun's shared
//!   dispersion.
//! - **Fire** when the barrel is within [`FIRE_TOLERANCE_DEG`] of the aim
//!   point, the lead is inside the arcs and range, nothing is in the way, the
//!   reaction time is over, weapons are free and rounds remain; bursts and
//!   recovery are the forward gun's ([`super::gunnery::Cycle`]).
//!
//! Determinism: every draw is a pure function of the actor, the station and
//! the burst count, which the gunner keeps; all of its state is checkpointed.
use super::Experience;
use super::gunnery::{self, Cycle, Target};
use super::weapon_service::{Phase, StationId};
use crate::attitude::Vector;
use crate::combat::{live, slew::Slew};
use tore_formats::weapons::Weapon;

/// Fitted (2026-12-19, agent): how fast a turret's barrel swings, degrees a
/// second (BMB-AI's swing rate, kept).
pub const BARREL_SLEW_DEG_PER_S: f64 = crate::combat::slew::BARREL_SLEW_DEG_PER_S;
/// Fitted (2026-12-19, agent): the barrel closes on the aim point with this
/// time constant, seconds, Novice to Ace, so it trails a moving lead by this
/// much of the lead's angular rate (BMB-AI's single 0.2 s lag, now by
/// skill: a better gunner tracks a crossing fighter more closely).
pub const BARREL_LAG_S: [f64; 4] = [0.30, 0.20, 0.14, 0.10];
/// Fitted (2026-12-19, agent): the share of the lead's own angular rate the
/// gunner leads the barrel with, Novice to Ace. A gunner tracks a crossing
/// fighter by matching its rate, not only by chasing the sight picture, so
/// against a steady crossing rate the barrel trails the lead by only
/// `(1 - share) * rate * lag`: an Ace stays on a fighter crossing at
/// 10 degrees a second, a Novice falls a degree behind it.
pub const RATE_AID: [f64; 4] = [0.60, 0.75, 0.85, 0.92];
/// Fitted (2026-12-19, agent): the gunner fires while the barrel is this
/// close to his aim point, degrees. A fighter crossing at up to about
/// 10 degrees a second is still fired on, with the lag's error.
pub const FIRE_TOLERANCE_DEG: f64 = 2.0;
/// Opinionated (2026-12-19, agent): a contact this far outside the arcs is
/// tracked (the barrel swings to the arc's edge to meet it) but not fired on.
pub const ENTRY_MARGIN_DEG: f64 = 10.0;
/// Opinionated (2026-12-19, agent): the gunner leaves its target for another
/// in the arcs that is closer than this share of the kept one's range.
pub const SWITCH_RANGE_SHARE: f64 = 0.6;
/// Opinionated (2026-12-19, agent): seconds from a new target to the first
/// burst, Novice, Average, Experienced, Ace.
pub const REACTION_S: [f64; 4] = [1.5, 1.0, 0.6, 0.3];
/// Fitted (2026-12-19, agent, calibrated): one standard deviation of the
/// gunner's aim error on each of two axes, degrees, Novice to Ace, redrawn
/// every burst. Calibrated so a fighter flying steady 1,250 ft dead astern
/// takes John's share of the rounds fired at it (30, 45, 60 and 75 percent),
/// measured with the retail B-52 gun's rounds through the AI bridge and
/// combat (`ai_wings::tail_gun_tests`, docs/spec/ai-gun-employment.md).
/// Since rounds carry the aircraft's velocity (2026-12-22) the same errors
/// give lower shares, which John kept ([`REFERENCE_HIT_SHARE`]).
pub const AIM_ERROR_DEG: [f64; 4] = [1.00, 0.72, 0.52, 0.38];
/// John's hit shares at the reference geometry, Novice to Ace (opinionated,
/// John 2026-12-19: "Start with 75% accuracy at highest skill and scale down
/// 15% per level"), which [`AIM_ERROR_DEG`] was fitted to: 30, 45, 60 and 75
/// percent. Since rounds carry the aircraft's velocity (2026-12-22) a tail
/// gun's rounds close on a fighter astern at the muzzle speed, and the same
/// aim errors give 22, 33, 47 and 62 percent. Opinionated, John, 2026-12-22:
/// keep that ("Keep it as is"), as the more realistic result, rather than
/// refit the aim error.
pub const REFERENCE_HIT_SHARE: [f64; 4] = [0.22, 0.33, 0.47, 0.62];
/// The reference geometry's range, feet: a fighter steady astern at 1,000 to
/// 1,500 ft (agent's choice of the middle).
pub const REFERENCE_RANGE_FT: f64 = 1_250.;

/// What a gunner is doing, for the target-information label, the replay and
/// the AI probe. No pilot decision reads it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GunnerPhase {
    /// No target: the barrel goes back to rest.
    #[default]
    Idle,
    /// A target, but the reaction time is not over or it is not in the arcs.
    Acquiring,
    /// On a target in the arcs, laying the barrel.
    Tracking,
    /// A burst is running.
    Firing,
    /// The half second between bursts.
    Recovery,
}

impl GunnerPhase {
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Acquiring => "acquiring",
            Self::Tracking => "tracking",
            Self::Firing => "firing",
            Self::Recovery => "recovery",
        }
    }
}

/// One turret station as its gunner sees it this tick.
#[derive(Clone, Copy, Debug)]
pub struct Turret<'a> {
    pub station: StationId,
    pub weapon: &'a Weapon,
    pub mount: Vector,
    pub slew: Slew,
    /// Rounds remain and the station is not inhibited.
    pub armed: bool,
    pub minimum_range_ft: f64,
    pub maximum_range_ft: f64,
}

/// A hostile aircraft the aircraft's own sensors hold.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Candidate {
    pub target: Target,
    /// Terrain blocks the line to it.
    pub blocked: bool,
}

/// The rest of one tick's inputs.
#[derive(Clone, Copy)]
pub struct Inputs<'a> {
    pub tick: u64,
    pub actor: u32,
    pub skill: Experience,
    pub launcher: &'a live::Launcher,
    /// Weapons are held (the hold preset, a hold-fire order, a damaged
    /// return): the gunner tracks nothing and fires nothing.
    pub held: bool,
    pub candidates: &'a [Candidate],
}

/// What a gunner reports, for display and tests.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Readout {
    pub station: StationId,
    pub target: Option<u32>,
    pub phase: GunnerPhase,
    /// Barrel heading and pitch from the mount's rest direction, radians.
    pub barrel: [f64; 2],
    pub bursts: u64,
    pub rounds: u64,
}

/// One turret's gunner, kept across ticks and checkpointed.
#[derive(Clone, Debug, PartialEq)]
pub struct Gunner {
    station: StationId,
    target: Option<u32>,
    /// Heading and pitch from the rest direction, radians.
    barrel: [f64; 2],
    /// The first tick a burst may start at the current target.
    ready_at: u64,
    cycle: Cycle,
    /// Bursts finished: the index of the aim error drawn for the next one.
    bursts: u64,
    /// The cycle was in a burst at the last step.
    in_burst: bool,
    /// Rounds asked for.
    rounds: u64,
    phase: GunnerPhase,
    last_tick: Option<u64>,
}

/// One target's geometry from a turret.
#[derive(Clone, Copy, Debug)]
struct Assessed {
    id: u32,
    /// The lead point's heading and pitch from the rest direction, radians.
    lead: [f64; 2],
    /// How fast the lead point moves across the mount, radians a second,
    /// from the target's observed motion relative to this aircraft.
    rate: [f64; 2],
    range_ft: f64,
    in_arc: bool,
    blocked: bool,
}

impl Gunner {
    pub fn new(station: StationId) -> Self {
        Self {
            station,
            target: None,
            barrel: [0.; 2],
            ready_at: 0,
            cycle: Cycle::default(),
            bursts: 0,
            in_burst: false,
            rounds: 0,
            phase: GunnerPhase::Idle,
            last_tick: None,
        }
    }

    pub fn station(&self) -> StationId {
        self.station
    }

    pub fn target(&self) -> Option<u32> {
        self.target
    }

    /// Barrel heading and pitch from the rest direction, radians.
    pub fn barrel(&self) -> [f64; 2] {
        self.barrel
    }

    pub fn readout(&self) -> Readout {
        Readout {
            station: self.station,
            target: self.target,
            phase: self.phase,
            barrel: self.barrel,
            bursts: self.bursts,
            rounds: self.rounds,
        }
    }

    /// The burst whose aim error the barrel is laid with: a round's own
    /// scatter is drawn from it and the round's ordinal.
    pub fn burst(&self) -> u64 {
        self.bursts
    }

    /// One tick. Returns the target of a round to fire now, if one is due.
    /// A tick that does not advance changes nothing and fires nothing.
    pub fn step(&mut self, turret: &Turret<'_>, inputs: &Inputs<'_>) -> Option<u32> {
        let ticks = match self.last_tick {
            Some(last) if inputs.tick <= last => return None,
            Some(last) => (inputs.tick - last).min(12),
            None => 1,
        };
        self.last_tick = Some(inputs.tick);
        let dt = ticks as f64 / super::TICKS_PER_SECOND as f64;
        let skill = inputs.skill as usize;
        let assessed: Vec<Assessed> = if inputs.held || !turret.armed {
            Vec::new()
        } else {
            inputs
                .candidates
                .iter()
                .filter_map(|c| assess(turret, inputs.launcher, c))
                .collect()
        };
        let previous = self.target;
        self.target = choose(previous, &assessed);
        let current = self
            .target
            .and_then(|id| assessed.iter().find(|a| a.id == id));
        if self.target != previous && self.target.is_some() {
            self.ready_at =
                inputs.tick + (REACTION_S[skill] * super::TICKS_PER_SECOND as f64).round() as u64;
        }
        // The gunner's aim point: the lead moved by this burst's aim error,
        // inside the arcs; the rest direction when there is nothing to aim at.
        let limit = turret.slew.limit;
        let aim = current.map_or([0.; 2], |a| {
            let error = aim_error(inputs.actor, self.station, self.bursts, skill);
            [
                (a.lead[0] + error[0]).clamp(-limit[0], limit[0]),
                (a.lead[1] + error[1]).clamp(-limit[1], limit[1]),
            ]
        });
        let rate = current.map_or([0.; 2], |a| a.rate);
        let aided = [
            self.barrel[0] + RATE_AID[skill] * rate[0] * dt,
            self.barrel[1] + RATE_AID[skill] * rate[1] * dt,
        ];
        self.barrel = swing(self.barrel, aided, aim, dt, BARREL_LAG_S[skill], limit);
        let off = (aim[0] - self.barrel[0]).hypot(aim[1] - self.barrel[1]);
        let ready = current.is_some_and(|a| {
            a.in_arc
                && !a.blocked
                && a.range_ft >= turret.minimum_range_ft
                && a.range_ft <= turret.maximum_range_ft
        }) && inputs.tick >= self.ready_at
            && off <= FIRE_TOLERANCE_DEG.to_radians();
        let rounds = u64::from(turret.weapon.burst.actual_rounds_per_game.max(1))
            * u64::from(turret.weapon.burst.game_rounds_in_burst.max(1));
        let period = u64::from(turret.weapon.burst.game_burst_t.max(1)) * 30;
        let fired = self
            .cycle
            .advance(inputs.tick, self.target, ready, rounds, period);
        let phase = self.cycle.phase(inputs.tick);
        let in_burst = phase == Phase::Fire;
        if self.in_burst && !in_burst {
            self.bursts += 1;
        }
        self.in_burst = in_burst;
        self.phase = match (self.target, phase) {
            (None, _) => GunnerPhase::Idle,
            (Some(_), Phase::Fire) => GunnerPhase::Firing,
            (Some(_), Phase::Reload) => GunnerPhase::Recovery,
            (Some(_), _) if inputs.tick < self.ready_at || !current.is_some_and(|a| a.in_arc) => {
                GunnerPhase::Acquiring
            }
            (Some(_), _) => GunnerPhase::Tracking,
        };
        if fired {
            self.rounds += 1;
        }
        fired.then_some(self.target).flatten()
    }
}

/// Where `candidate`'s lead point lies from `turret`, when it is within
/// reach: in range and inside the arcs or [`ENTRY_MARGIN_DEG`] of them.
fn assess(
    turret: &Turret<'_>,
    launcher: &live::Launcher,
    candidate: &Candidate,
) -> Option<Assessed> {
    let target = candidate.target;
    // A cheap range cut before the trajectory solve.
    let straight = crate::combat::missiles::length(crate::combat::missiles::sub(
        target.position,
        launcher.position,
    ));
    if !straight.is_finite() || straight > turret.maximum_range_ft * 1.2 + 200. {
        return None;
    }
    let solution =
        gunnery::solve_mounted(turret.weapon, launcher, turret.mount, turret.slew, target)?;
    if solution.range_ft > turret.maximum_range_ft {
        return None;
    }
    let lead = turret
        .slew
        .barrel_angles(launcher.basis, solution.aim.direction);
    let limit = turret.slew.limit;
    let margin = ENTRY_MARGIN_DEG.to_radians();
    if !(lead[0].abs() <= limit[0] + margin && lead[1].abs() <= limit[1] + margin) {
        return None;
    }
    // The lead point a moment on, moved by the target's motion relative to
    // this aircraft (smooth, unlike differencing two ticks' leads).
    const RATE_SPAN_S: f64 = 0.25;
    let ahead: Vector = std::array::from_fn(|i| {
        solution.aim.direction[i] * solution.range_ft
            + (target.velocity[i] - launcher.velocity[i]) * RATE_SPAN_S
    });
    let later = turret.slew.barrel_angles(launcher.basis, ahead);
    let rate = [
        (later[0] - lead[0]) / RATE_SPAN_S,
        (later[1] - lead[1]) / RATE_SPAN_S,
    ];
    Some(Assessed {
        id: target.id,
        lead,
        rate,
        range_ft: solution.range_ft,
        in_arc: lead[0].abs() <= limit[0] && lead[1].abs() <= limit[1],
        blocked: candidate.blocked,
    })
}

/// The target rule (opinionated, agent, 2026-12-19): the closest in the
/// arcs, else the closest about to enter them; the kept target stays unless
/// it left the arcs while another is in them, or another in the arcs is
/// closer than [`SWITCH_RANGE_SHARE`] of its range. Ties go to the lower id.
fn choose(kept: Option<u32>, assessed: &[Assessed]) -> Option<u32> {
    let best = assessed.iter().min_by(|a, b| {
        (!a.in_arc, a.range_ft, a.id)
            .partial_cmp(&(!b.in_arc, b.range_ft, b.id))
            .unwrap_or(std::cmp::Ordering::Equal)
    })?;
    let Some(kept) = kept.and_then(|id| assessed.iter().find(|a| a.id == id)) else {
        return Some(best.id);
    };
    let switch =
        best.in_arc && (!kept.in_arc || best.range_ft < SWITCH_RANGE_SHARE * kept.range_ft);
    Some(if switch { best.id } else { kept.id })
}

/// The barrel one step on: from `aided` (the barrel moved by the gunner's
/// share of the lead's rate) it closes on `aim` with the lag's time
/// constant; the whole move from `barrel` is no faster than the swing rate,
/// and the barrel stays inside the arcs.
fn swing(
    barrel: [f64; 2],
    aided: [f64; 2],
    aim: [f64; 2],
    dt: f64,
    lag: f64,
    limit: [f64; 2],
) -> [f64; 2] {
    let k = (dt / lag).min(1.);
    let wanted = [
        aided[0] + (aim[0] - aided[0]) * k,
        aided[1] + (aim[1] - aided[1]) * k,
    ];
    let error = [wanted[0] - barrel[0], wanted[1] - barrel[1]];
    let distance = error[0].hypot(error[1]);
    if !distance.is_finite() || distance == 0. {
        return barrel;
    }
    let step = distance.min(BARREL_SLEW_DEG_PER_S.to_radians() * dt);
    let moved = [
        barrel[0] + error[0] / distance * step,
        barrel[1] + error[1] / distance * step,
    ];
    [
        moved[0].clamp(-limit[0], limit[0]),
        moved[1].clamp(-limit[1], limit[1]),
    ]
}

/// The aim error of `burst` for this actor's gunner at `station` and its
/// skill, heading and pitch radians: a pure function of its inputs.
fn aim_error(actor: u32, station: StationId, burst: u64, skill: usize) -> [f64; 2] {
    let mut seed = (u64::from(actor) << 40)
        ^ (u64::from(station.0) << 32)
        ^ burst.wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ 0x6a09_e667_f3bc_c909;
    let sigma = AIM_ERROR_DEG[skill].to_radians();
    [
        crate::combat::slew::normal(&mut seed) * sigma,
        crate::combat::slew::normal(&mut seed) * sigma,
    ]
}

// Exact checkpoints (docs/formats/checkpoint.md).
#[path = "gunner_checkpoint.rs"]
mod checkpoint;

#[cfg(test)]
#[path = "gunner_tests.rs"]
mod tests;
