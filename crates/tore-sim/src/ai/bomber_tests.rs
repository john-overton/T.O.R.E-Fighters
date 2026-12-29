use super::*;

fn own() -> Own {
    Own {
        heading_deg: 90.,
        altitude_ft: 15_000.,
        speed_fps: 700.,
        minimum_fps: 300.,
        engagement_pitch_deg: 0.,
    }
}

/// A fighter `distance_ft` straight behind a bomber flying east (heading
/// 90), pointing at it.
fn astern(distance_ft: f64) -> Threat {
    Threat::of(7, [0., 15_000., 0.], [-distance_ft, 15_000., 0.], 90.)
}

#[test]
fn threat_geometry_reads_bearing_distance_and_nose() {
    let t = astern(12_000.);
    assert!((t.distance_ft - 12_000.).abs() < 1e-6);
    assert!((t.bearing_deg - 270.).abs() < 1e-9);
    assert!(t.off_nose_deg < 1e-9);
    assert!(t.starts_evade() && t.perceived());
    // Beyond the start range it is still perceived while the bomber is
    // within 100 degrees of its nose, never beyond 30 statute miles.
    let far = astern(60_000.);
    assert!(!far.starts_evade() && far.perceived());
    assert!(!astern(160_000.).perceived());
    let away = Threat::of(7, [0., 0., 0.], [-60_000., 0., 0.], 270.);
    assert!((away.off_nose_deg - 180.).abs() < 1e-9);
    assert!(!away.perceived());
    // Inside 20,000 ft every aspect counts.
    assert!(Threat::of(7, [0., 0., 0.], [-19_000., 0., 0.], 270.).perceived());
}

#[test]
fn the_straight_chance_follows_skill() {
    let level = |l: u8| Experience::from_level(i32::from(l)).unwrap();
    for (l, percent) in [(0u8, 40.), (1, 25.), (2, 10.), (3, 5.)] {
        let mut random = DecisionRandom::seeded(11 + u64::from(l));
        let n = 20_000;
        let straight = (0..n)
            .filter(|_| {
                evade(&own(), &astern(12_000.), level(l), &mut random).kind == Kind::Straight
            })
            .count();
        let share = straight as f64 * 100. / f64::from(n);
        assert!((share - percent).abs() < 1.5, "level {l}: {share}");
    }
}

#[test]
fn straight_holds_heading_at_maximum_for_six_seconds() {
    let mut random = DecisionRandom::seeded(3);
    let plan = (0..)
        .map(|_| evade(&own(), &astern(12_000.), Experience::Novice, &mut random))
        .find(|p| p.kind == Kind::Straight)
        .unwrap();
    assert_eq!(plan.count, 1);
    assert_eq!(plan.legs[0].heading_deg, 90.);
    assert_eq!(plan.legs[0].speed, Speed::Maximum);
    assert_eq!(plan.legs[0].seconds, STRAIGHT_S);
}

#[test]
fn far_fighters_are_run_from_and_near_ones_jinked_away_from() {
    let mut random = DecisionRandom::seeded(5);
    for _ in 0..200 {
        let plan = evade(&own(), &astern(40_000.), Experience::Ace, &mut random);
        if plan.kind == Kind::Straight {
            continue;
        }
        assert_eq!(plan.kind, Kind::Extend);
        assert_eq!(plan.count, 1);
        // Directly away from a fighter astern is straight ahead, level.
        assert!((plan.legs[0].heading_deg - 90.).abs() < 1e-9);
        assert_eq!(plan.legs[0].pitch_deg, 0.);
        assert_eq!(plan.legs[0].seconds, EXTEND_S);
        assert_eq!(plan.legs[0].speed, Speed::Maximum);
    }
    let (mut pitching, mut turning) = (0, 0);
    for _ in 0..2_000 {
        let plan = evade(&own(), &astern(8_000.), Experience::Ace, &mut random);
        if plan.kind == Kind::Straight {
            continue;
        }
        assert_eq!(plan.kind, Kind::Jink);
        assert_eq!(plan.count, JINK_LEGS);
        let legs = &plan.legs;
        for (i, leg) in legs.iter().enumerate() {
            assert_eq!(leg.seconds, JINK_LEG_S);
            assert_eq!(leg.speed, Speed::Maximum);
            // Every leg keeps the fighter astern: within 15 degrees of away.
            assert!(angle_between(leg.heading_deg, 90.) <= 15. + 1e-9, "{leg:?}");
            if i % 2 == 1 {
                assert!((leg.heading_deg - 90.).abs() < 1e-9);
            }
        }
        // The pitch weave: either side of the jink pitch by 10 degrees.
        let centre = (legs[0].pitch_deg + legs[1].pitch_deg) / 2.;
        assert_eq!((legs[0].pitch_deg - legs[1].pitch_deg).abs(), 20.);
        assert_eq!(legs[0].pitch_deg, legs[2].pitch_deg);
        assert_eq!(legs[1].pitch_deg, legs[3].pitch_deg);
        if legs[0].heading_deg == legs[1].heading_deg {
            pitching += 1;
            assert!((-7. ..=7.).contains(&centre));
        } else {
            turning += 1;
            assert_eq!(centre, 0.);
            assert!((angle_between(legs[0].heading_deg, 90.) - 15.).abs() < 1e-9);
        }
    }
    let share = pitching as f64 / f64::from(pitching + turning);
    assert!((share - 0.65).abs() < 0.04, "{share}");
}

#[test]
fn a_jink_turns_less_and_pitches_less_beyond_ten_thousand_feet() {
    let mut random = DecisionRandom::seeded(9);
    for _ in 0..1_000 {
        let plan = evade(&own(), &astern(15_000.), Experience::Ace, &mut random);
        if plan.kind != Kind::Jink {
            continue;
        }
        let centre = (plan.legs[0].pitch_deg + plan.legs[1].pitch_deg) / 2.;
        assert!((-3. ..=3.).contains(&centre), "{centre}");
        if plan.legs[0].heading_deg != plan.legs[1].heading_deg {
            assert!((angle_between(plan.legs[0].heading_deg, 90.) - 8.).abs() < 1e-9);
        }
    }
}

#[test]
fn a_high_or_slow_bomber_jinks_down_not_up() {
    let mut random = DecisionRandom::seeded(13);
    for own in [
        Own {
            altitude_ft: 25_000.,
            ..own()
        },
        Own {
            altitude_ft: 8_000.,
            speed_fps: 350.,
            ..own()
        },
    ] {
        for _ in 0..1_000 {
            let plan = evade(&own, &astern(8_000.), Experience::Ace, &mut random);
            if plan.kind == Kind::Jink {
                let centre = (plan.legs[0].pitch_deg + plan.legs[1].pitch_deg) / 2.;
                assert!(centre <= 0., "{own:?}: {centre}");
            }
        }
    }
}

#[test]
fn a_missile_break_turns_ninety_either_way_at_corner_speed() {
    let mut random = DecisionRandom::seeded(17);
    let (mut left, mut right) = (0, 0);
    for _ in 0..2_000 {
        let (plan, offset) = missile_break(350., 3., &mut random);
        assert_eq!(plan.kind, Kind::Break);
        assert_eq!(plan.count, 1);
        assert_eq!(plan.legs[0].speed, Speed::Corner);
        assert_eq!(plan.legs[0].pitch_deg, 3.);
        match offset {
            -90 => {
                left += 1;
                assert_eq!(plan.legs[0].heading_deg, 260.);
            }
            90 => {
                right += 1;
                assert_eq!(plan.legs[0].heading_deg, 80.);
            }
            other => panic!("offset {other}"),
        }
    }
    assert!((left as f64 / 2_000. - 0.5).abs() < 0.04);
    assert!(right > 0);
}

#[test]
fn the_same_draws_give_the_same_plans() {
    let mut a = DecisionRandom::seeded(21);
    let mut b = DecisionRandom::seeded(21);
    for d in [5_000., 12_000., 35_000.] {
        assert_eq!(
            evade(&own(), &astern(d), Experience::Average, &mut a),
            evade(&own(), &astern(d), Experience::Average, &mut b)
        );
    }
    assert_eq!(a, b);
}
