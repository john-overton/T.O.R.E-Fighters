// The bomber pilot through the controller (docs/spec/ai.md, B21), included
// into `controller::tests::bomber`.

fn bomber_profile() -> BehaviorProfile {
    BehaviorProfile {
        family: BehaviorFamily::Bomber,
        role: MissionRole::AirToAir,
    }
}

fn bomber(level: Experience, seed: u64) -> Controller {
    Controller::new(identity(), bomber_profile(), resolved(level), seed).unwrap()
}

/// A bomber flying north (heading 0) at 20,000 ft with one hostile fighter
/// `behind_ft` astern, pointing at it.
fn chased(behind_ft: f64) -> Scene {
    let mut scene = Scene::new();
    let mut fighter = enemy(2, [0., 20_000., -behind_ft]);
    fighter.heading_deg = 0.;
    scene.targets = vec![fighter];
    scene
}

fn branch(c: &Controller) -> MotionBranch {
    c.trace().motion.branch
}

#[test]
fn the_record_script_picks_the_family() {
    for script in ["B.BI", "b.BI", "b.bi"] {
        assert_eq!(
            BehaviorFamily::of_script(Some(script)),
            BehaviorFamily::Bomber
        );
    }
    for script in [
        Some("F.BI"),
        Some("H.BI"),
        Some("F117.BI"),
        Some("LARGE.BI"),
        Some("LINER.BI"),
        Some("AC130.BI"),
        Some("MOTH.BI"),
        None,
    ] {
        assert_eq!(
            BehaviorFamily::of_script(script),
            BehaviorFamily::FighterStrike,
            "{script:?}"
        );
    }
}

/// The census: the retail records bound to `b.BI` are the five bombers and
/// the base gun record (not imported), and every one of them flies the
/// bomber pilot; no other record does. The B-1B keeps retail's fighter
/// script.
#[test]
fn retail_binds_the_bomber_script_to_the_five_bombers() {
    let csv = include_str!("../../../../docs/formats/fa-aircraft.csv");
    let mut lines = csv.lines();
    let header: Vec<&str> = lines.next().unwrap().split(',').collect();
    let column = |name| header.iter().position(|h| *h == name).unwrap();
    let (resource, script) = (column("resource"), column("ai_script"));
    let mut bombers: Vec<&str> = lines
        .map(|l| l.split(',').collect::<Vec<_>>())
        .filter(|f| BehaviorFamily::of_script(Some(f[script])) == BehaviorFamily::Bomber)
        .map(|f| f[resource])
        .collect();
    bombers.sort_unstable();
    assert_eq!(
        bombers,
        ["B2.PT", "B52.PT", "TU160.PT", "TU26.PT", "TU95.PT", "~BGUN.PT"]
    );
}

#[test]
fn a_bomber_never_pursues_a_fighter_astern_and_flies_away_from_it() {
    for level in [
        Experience::Novice,
        Experience::Average,
        Experience::Experienced,
        Experience::Ace,
    ] {
        for seed in 0..12 {
            let scene = chased(8_000.);
            let mut c = bomber(level, seed);
            for tick in 0..20 * 120 {
                let batch = c.step(&scene.frame(tick, own())).unwrap();
                let motion = batch.motion.expect("the bomber always flies");
                // Away from a fighter at 6 o'clock is north: every leg keeps
                // within the 15 degree jink of it.
                let off = (motion.heading_deg + 180.).rem_euclid(360.) - 180.;
                assert!(off.abs() <= 15.5, "{level:?} {seed} {tick}: {motion:?}");
                assert_eq!(motion.speed, own().limits.maximum, "{level:?} {tick}");
                assert_ne!(batch.activity, Some(Activity::Pursuing));
                assert_eq!(batch.activity, Some(Activity::Evading));
                assert!(matches!(branch(&c), MotionBranch::Bomber { .. }));
                assert!(c.trace().maneuver.is_none() || tick > 0);
            }
            // The fighter is still the target, for the guns.
            assert_eq!(c.target(), Some(2));
        }
    }
}

#[test]
fn the_same_fighter_flown_by_the_fighter_family_is_fought_not_evaded() {
    let scene = chased(8_000.);
    let mut c = controller(Experience::Ace);
    c.step(&scene.frame(0, own())).unwrap();
    assert!(!matches!(branch(&c), MotionBranch::Bomber { .. }));
}

#[test]
fn a_distant_fighter_is_not_evaded_and_not_flown_at() {
    let scene = chased(25_000.);
    let mut c = bomber(Experience::Ace, 1);
    for tick in 0..10 * 120 {
        let batch = c.step(&scene.frame(tick, own())).unwrap();
        assert!(!matches!(branch(&c), MotionBranch::Bomber { .. }));
        assert_ne!(batch.activity, Some(Activity::Pursuing));
        assert_ne!(batch.activity, Some(Activity::Acquiring));
        let motion = batch.motion.expect("it flies");
        // Straight on, not round toward the fighter behind it.
        let off = (motion.heading_deg + 180.).rem_euclid(360.) - 180.;
        assert!(off.abs() < 1., "{tick}: {motion:?}");
    }
}

#[test]
fn an_evade_goes_on_while_the_fighter_still_points_at_the_bomber() {
    // Start the evade at 15,000 ft, then the fighter drops back to 40,000 ft
    // still pointing at the bomber: the bomber flies directly away from it
    // (or straight on), never back.
    let near = chased(15_000.);
    let far = chased(40_000.);
    let mut c = bomber(Experience::Ace, 4);
    c.step(&near.frame(0, own())).unwrap();
    let mut extended = 0;
    for tick in 1..40 * 120 {
        c.step(&far.frame(tick, own())).unwrap();
        if let MotionBranch::Bomber { kind, .. } = branch(&c) {
            if kind == crate::ai::bomber::Kind::Extend {
                extended += 1;
            }
        } else {
            panic!("tick {tick}: the evade stopped while the fighter points at it");
        }
    }
    assert!(extended > 0);
    // Turned away, it is let go at the next choice.
    let mut gone = chased(40_000.);
    gone.targets[0].heading_deg = 180.;
    let mut released = false;
    for tick in 40 * 120..60 * 120 {
        c.step(&gone.frame(tick, own())).unwrap();
        released |= !matches!(branch(&c), MotionBranch::Bomber { .. });
    }
    assert!(released);
}

#[test]
fn a_launch_breaks_ninety_degrees_and_tells_the_wing() {
    let mut scene = chased(25_000.);
    scene.events.push(FrameEvent::ThreatReported(ThreatReport {
        missile_id: 99,
        seeker: SeekerClass::Radar,
        launcher_id: 77,
        launcher_same_side: false,
        distance_at_launch_ft: 5000.0,
        launch_tick: 0,
    }));
    let mut c = bomber(Experience::Ace, 3);
    c.step(&scene.frame(0, own())).unwrap();
    let late = c.step(&scene.frame(1200, own())).unwrap();
    assert_eq!(late.reason, Some(ScriptReason::RadarLaunch));
    let motion = late.motion.unwrap();
    let turn = (motion.heading_deg + 180.).rem_euclid(360.) - 180.;
    assert!((turn.abs() - 90.).abs() < 1e-9, "{motion:?}");
    assert_eq!(motion.speed, own().limits.corner);
    assert_eq!(late.activity, Some(Activity::Defending));
    assert!(
        late.wing.iter().any(|w| matches!(
            w,
            WingRequest::Break { heading_offset_deg, .. } if f64::from(*heading_offset_deg) == turn
        )),
        "{:?}",
        late.wing
    );
    // The break holds until the heading is reached.
    let mut turned = own();
    turned.heading_deg = motion.heading_deg;
    scene.events.clear();
    c.step(&scene.frame(1201, own())).unwrap();
    assert!(matches!(
        branch(&c),
        MotionBranch::Bomber {
            kind: crate::ai::bomber::Kind::Break,
            ..
        }
    ));
    c.step(&scene.frame(1202, turned)).unwrap();
    assert!(!matches!(branch(&c), MotionBranch::Bomber { .. }));
    assert_eq!(c.reason(), None);
}

#[test]
fn a_hit_is_no_reason_for_a_bomber() {
    let mut scene = chased(25_000.);
    scene.events.push(FrameEvent::Hit);
    let mut c = bomber(Experience::Ace, 3);
    let batch = c.step(&scene.frame(0, own())).unwrap();
    assert_eq!(batch.reason, None);
    let mut f = controller(Experience::Ace);
    assert_eq!(
        f.step(&scene.frame(0, own())).unwrap().reason,
        Some(ScriptReason::Hit)
    );
}

#[test]
fn a_bomber_repeats_and_round_trips_mid_jink() {
    let scene = chased(6_000.);
    let mut a = bomber(Experience::Novice, 8);
    let mut b = bomber(Experience::Novice, 8);
    for tick in 0..600 {
        assert_eq!(
            a.step(&scene.frame(tick, own())).unwrap(),
            b.step(&scene.frame(tick, own())).unwrap()
        );
    }
    assert!(a.bomber.maneuver.is_some());
    let copy =
        crate::checkpoint::round_trip(&a, &crate::checkpoint::Models::default()).unwrap();
    assert_eq!(copy.bomber, a.bomber);
    let mut restored = copy;
    for tick in 600..3000 {
        assert_eq!(
            a.step(&scene.frame(tick, own())).unwrap(),
            restored.step(&scene.frame(tick, own())).unwrap()
        );
    }
    assert_eq!(a, restored);
}
