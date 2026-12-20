use super::*;

#[test]
fn accessibility_scaling_rejects_invalid_units_and_scales_valid_rects()
-> Result<(), Box<dyn std::error::Error>> {
    let bounds = Rect::from_xywh(1.0, 2.0, 3.0, 4.0).ok_or("bounds")?;
    for units in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(scaled(bounds, units).is_none());
    }
    assert_eq!(
        scaled(bounds, 2.0),
        Some(AccessRect::new(2.0, 4.0, 8.0, 12.0))
    );
    Ok(())
}

#[test]
fn text_run_maps_graphemes_geometry_and_byte_offsets_without_splitting_utf8() {
    let (run, boundaries) = text_run("A👍🏽Z", Some((&[0.0, 10.0, 20.0], &[5.0, 8.0, 5.0])), 2.0);
    assert_eq!(boundaries, [0, 1, 9, 10]);
    assert_eq!(run.character_lengths(), [1, 8, 1]);
    assert_eq!(
        run.character_positions(),
        Some([0.0, 20.0, 40.0].as_slice())
    );
    assert_eq!(run.character_widths(), Some([10.0, 16.0, 10.0].as_slice()));
    for (byte, index) in [(0, 0), (1, 1), (3, 2), (9, 2), (10, 3), (100, 3)] {
        assert_eq!(byte_offset_to_char_index(&boundaries, byte), index);
    }
    assert_eq!(byte_offset_to_char_index(&[], 10), 0);
    let (run, _) = text_run("a", Some((&[], &[])), 1.0);
    assert!(run.character_positions().is_none());
    let (run, _) = text_run("a", Some((&[1.0], &[1.0])), f64::NAN);
    assert!(run.character_positions().is_none());
    let long_grapheme = format!("a{}", "\u{301}".repeat(200));
    let (run, boundaries) = text_run(&long_grapheme, None, 1.0);
    assert_eq!(run.character_lengths().len(), 201);
    assert_eq!(boundaries.last(), Some(&long_grapheme.len()));
    assert_eq!(
        run.character_lengths()
            .iter()
            .map(|&length| usize::from(length))
            .sum::<usize>(),
        long_grapheme.len()
    );
}
