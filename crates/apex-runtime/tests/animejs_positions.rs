//! Placement differential against the pinned animejs 5.0.0 package.

use std::time::Duration;

use apex_runtime::{Easing, PositionSpec, TimelineDsl};

const STEPS: &str = include_str!("../../../evidence/parity/animejs/timeline-steps.tsv");
const POSITIONS: &str = include_str!("../../../evidence/parity/animejs/positions.tsv");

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
fn unrepresentable_relative_offset_is_an_error() {
    assert!(PositionSpec::parse("intro-=-9223372036854775808").is_err());
}
