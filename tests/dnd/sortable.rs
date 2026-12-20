use apex::runtime::dnd::SortPreview;

#[test]
fn reorder_preview_handles_both_directions_unchanged_and_out_of_range_indices() {
    let mut preview = SortPreview::new(1, 3, Some("board"));
    assert_eq!(
        (preview.from(), preview.to(), preview.group()),
        (1, 3, Some("board"))
    );
    assert_eq!(
        (0..5)
            .map(|i| preview.item_offset(i, 20.0))
            .collect::<Vec<_>>(),
        [0.0, 0.0, -20.0, -20.0, 0.0]
    );
    let mut items = vec![0, 1, 2, 3, 4];
    assert_eq!(preview.apply_to_vec(&mut items), (1, 3));
    assert_eq!(items, [0, 2, 3, 1, 4]);
    preview = SortPreview::new(3, 1, None);
    assert_eq!(
        (0..5)
            .map(|i| preview.item_offset(i, 20.0))
            .collect::<Vec<_>>(),
        [0.0, 20.0, 20.0, 0.0, 0.0]
    );
    preview.apply_to_vec(&mut items);
    assert_eq!(items, [0, 1, 2, 3, 4]);
    preview.update_target(3);
    assert_eq!(preview.item_offset(2, 20.0), 0.0);
    preview.apply_to_vec(&mut items);
    SortPreview::new(100, 0, None).apply_to_vec(&mut items);
    SortPreview::new(0, 100, None).apply_to_vec(&mut items);
    assert_eq!(items, [0, 1, 2, 3, 4]);
}
