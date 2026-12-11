//! Placement differential against the pinned animejs 5.0.1 package.

use std::time::Duration;

use apex_runtime::{Easing, PositionSpec, TimelineDsl};

const STEPS: &str = include_str!("../../../evidence/parity/animejs/timeline-steps.tsv");
const POSITIONS: &str = include_str!("../../../evidence/parity/animejs/positions.tsv");
const LATEST_STEPS: &str =
    include_str!("../../../evidence/parity/animejs/positions-5.0.1-steps.tsv");
const LATEST_POSITIONS: &str = include_str!("../../../evidence/parity/animejs/positions-5.0.1.tsv");
const NUMBERS: &str = include_str!("../../../evidence/parity/animejs/numbers-5.0.1.tsv");

#[test]
fn timeline_positions_match_animejs() -> Result<(), Box<dyn std::error::Error>> {
    let mut timeline = TimelineDsl::new();
    let mut positions = POSITIONS.lines();
    for step in STEPS.lines() {
        let (op, args) = step.split_once('\t').ok_or("missing operation")?;
        let (pos, ms) = args.split_once('\t').ok_or("missing time")?;
        let duration = Duration::from_millis(ms.parse()?);
        match op {
            "label" => {
                timeline.label(pos, duration);
            }
            "stretch" => timeline.stretch(timeline.total_duration() * pos.parse::<u32>()?),
            "add" => {
                let track = timeline.add(
                    pos,
                    pos,
                    duration,
                    0.0,
                    duration.as_millis() as f32,
                    Easing::Linear,
                )?;
                let (start, end) = positions
                    .next()
                    .and_then(|line| line.split_once('\t'))
                    .ok_or("missing reference row")?;
                let start = Duration::from_millis(start.parse()?);
                let end = Duration::from_millis(end.parse()?);
                let compiled = timeline.compile()?;
                assert_eq!(timeline.total_duration(), end, "{step}");
                assert_eq!(compiled.duration(), end, "{step}");
                // The compiled track holds its initial value through `start`, then increases by 1/ms.
                assert_eq!(compiled.sample(track, start), Some(0.0), "{step}");
                assert_eq!(
                    compiled.sample(track, start + Duration::from_millis(1)),
                    Some(1.0),
                    "{step}"
                );
            }
            _ => return Err(format!("unknown operation: {op}").into()),
        }
    }
    assert_eq!(positions.next(), None, "unused reference rows");
    Ok(())
}

#[test]
fn latest_signed_fractional_positions_match_animejs() -> Result<(), Box<dyn std::error::Error>> {
    let mut timeline = TimelineDsl::new();
    let mut positions = LATEST_POSITIONS.lines();
    let mut count = 0;
    for step in LATEST_STEPS.lines() {
        let mut args = step.split('\t');
        let op = args.next().ok_or("missing operation")?;
        let position = args.next().ok_or("missing position")?;
        let time = args.next().ok_or("missing time")?;
        match op {
            "reset" => timeline = TimelineDsl::new(),
            "label" => {
                timeline.label_at(position, time)?;
            }
            "label_empty" => {
                timeline.label_at(position, "")?;
            }
            "label_default" => {
                timeline.label_at(position, None)?;
            }
            "stretch" => timeline.stretch_milliseconds(
                timeline.total_duration_milliseconds() * position.parse::<f64>()?,
            ),
            "stretch_absolute" => timeline.stretch_milliseconds(position.parse()?),
            "add" | "add_default" => {
                let target = format!("track-{count}");
                let track = timeline.add_milliseconds(
                    &target,
                    if op == "add_default" {
                        None
                    } else {
                        Some(position)
                    },
                    time.parse()?,
                    0.0,
                    10.0,
                    Easing::Linear,
                )?;
                let row = positions.next().ok_or("missing reference row")?;
                let values = row
                    .split('\t')
                    .map(str::parse::<f64>)
                    .collect::<Result<Vec<_>, _>>()?;
                assert_eq!(values.len(), 5, "{step}");
                let [offset, total, duration, at_zero, at_2_5] = values.as_slice() else {
                    return Err("invalid reference row".into());
                };
                let compiled = timeline.compile()?;
                let span = compiled
                    .track_duration_milliseconds(track)
                    .ok_or("missing track span")?;
                assert!(
                    (span - duration).abs() < 1.0e-9,
                    "{step}: span {span} != {duration}"
                );
                for actual in [
                    timeline
                        .track_offset_milliseconds(track)
                        .ok_or("missing authored track")?,
                    compiled
                        .track_offset_milliseconds(track)
                        .ok_or("missing compiled track")?,
                ] {
                    assert!(
                        (actual - offset).abs() < 1.0e-9,
                        "{step}: offset {actual} != {offset}"
                    );
                }
                for actual in [
                    timeline.total_duration_milliseconds(),
                    compiled.duration_milliseconds(),
                ] {
                    assert!(
                        (actual - total).abs() < 1.0e-9,
                        "{step}: duration {actual} != {total}"
                    );
                }
                for (time, expected) in [(0.0, *at_zero), (2.5_f64.min(*total), *at_2_5)] {
                    let actual = compiled
                        .sample_milliseconds(track, time)
                        .ok_or("missing sample")?;
                    assert!(
                        (f64::from(actual) - expected).abs() < 1.0e-5,
                        "{step}: sample({time}) {actual} != {expected}"
                    );
                }
                let actual = timeline
                    .sample_target(&target)
                    .ok_or("missing target sample")?;
                assert!(
                    (f64::from(actual) - at_zero).abs() < 1.0e-5,
                    "{step}: target sample {actual} != {at_zero}"
                );
                count += 1;
            }
            _ => return Err(format!("unknown operation: {op}").into()),
        }
    }
    assert_eq!(count, 80);
    assert_eq!(positions.next(), None, "unused reference rows");
    Ok(())
}

#[test]
fn invalid_timing_does_not_mutate_a_timeline() -> Result<(), Box<dyn std::error::Error>> {
    let mut timeline = TimelineDsl::new();
    for position in [
        "Infinity",
        "-Infinity",
        "+=1e309",
        "intro*=NaN",
        "<+=no-number",
        "*=1+=2",
    ] {
        assert!(PositionSpec::parse(position).is_err(), "{position}");
        assert!(
            timeline
                .add_milliseconds("x", position, 1.0, 0.0, 10.0, Easing::Linear)
                .is_err()
        );
    }
    for duration in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
        assert!(
            timeline
                .add_milliseconds("x", "0", duration, 0.0, 10.0, Easing::Linear)
                .is_err()
        );
    }
    assert!(
        timeline
            .add_milliseconds("x", "0", 1.0, f32::NAN, 10.0, Easing::Linear)
            .is_err()
    );
    assert!(
        timeline
            .add_milliseconds("x", "1e30", 1.0, 0.0, 10.0, Easing::Linear)
            .is_err()
    );
    assert!(
        timeline
            .add_milliseconds("x", "-1e30", 1e30, 0.0, 10.0, Easing::Linear)
            .is_err()
    );
    assert_eq!(timeline.total_duration_milliseconds(), 0.0);
    assert_eq!(timeline.track_offset_milliseconds(0), None);
    let index = timeline.add_milliseconds("x", "missing", 2.5, 0.0, 10.0, Easing::Linear)?;
    assert_eq!(timeline.track_offset_milliseconds(index), Some(0.0));
    assert_eq!(timeline.total_duration_milliseconds(), 2.5);
    Ok(())
}

#[test]
fn numeric_positions_keep_ieee_rounding_before_clock_validation()
-> Result<(), Box<dyn std::error::Error>> {
    use apex_runtime::AnimationError;

    let reference_number = |value: &str| -> Result<f64, std::num::ParseFloatError> {
        match value {
            "Infinity" => Ok(f64::INFINITY),
            "-Infinity" => Ok(f64::NEG_INFINITY),
            value => value.parse(),
        }
    };
    for row in NUMBERS.lines() {
        let values = row.split('\t').collect::<Vec<_>>();
        let [name, expression, number, upstream] = values.as_slice() else {
            return Err("invalid numeric reference row".into());
        };
        let number = reference_number(number)?;
        let upstream = reference_number(upstream)?;
        let mut timeline = TimelineDsl::new();
        if !number.is_finite() {
            assert!(PositionSpec::parse(expression).is_err(), "{name}");
            assert!(
                timeline
                    .add_milliseconds(*name, *expression, 1.0, 0.0, 10.0, Easing::Linear)
                    .is_err(),
                "{name}"
            );
            continue;
        }
        // Upstream's ms multiplication overflows outside the clock range; retain the finite input.
        let expected = if upstream.is_finite() {
            upstream
        } else {
            number
        };
        let PositionSpec::Absolute(actual) = PositionSpec::parse(expression)? else {
            return Err(format!("{name}: not an absolute position").into());
        };
        assert_eq!(actual, expected, "{name}");
        let result = timeline.add_milliseconds(*name, *expression, 1.0, 0.0, 10.0, Easing::Linear);
        if Duration::try_from_secs_f64(actual.abs() / 1_000.0).is_err() {
            assert_eq!(result, Err(AnimationError::Duration), "{name}");
            assert_eq!(timeline.track_offset_milliseconds(0), None, "{name}");
        } else {
            let index = result?;
            assert_eq!(
                timeline.track_offset_milliseconds(index),
                Some(expected),
                "{name}"
            );
        }
    }
    assert_eq!(NUMBERS.lines().count(), 28);
    Ok(())
}
