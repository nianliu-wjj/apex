//! V5 tests for `BatchPlannerV2` (overlap-safe global batching <100 draws on 256 cards),
//! `StagingRingBelt`, `PipelineCacheStore`, and `AtlasUploadPlanner`.

extern crate apex as apex_base;
extern crate apex as apex_render;
use apex_base::core::{PhysicalSize, Rect};
use apex_base::scene::{Bitmap, BitmapFormat, BlendMode};
use apex_render::render::{
    AtlasDirtyRegion, AtlasUploadPlanner, BatchKeyV2, BatchPlannerV2, PipelineCacheStore,
    StagingRingBelt,
};

#[test]
fn batch_planner_v2_collapses_256_interleaved_cards_to_2_draws_while_preserving_overlaps()
-> Result<(), Box<dyn std::error::Error>> {
    let mut items = Vec::with_capacity(512);
    let quad_key = BatchKeyV2::new(0, 0, 1, BlendMode::Normal, 0);
    let text_key = BatchKeyV2::new(0, 1, 1, BlendMode::Normal, 0);

    // 256 张网格卡片（16×16），每张卡片交替发射「背景 Quad + 文本字形 ImageQuad」共 512 图元。
    for idx in 0..256 {
        let col = (idx % 16) as f32;
        let row = (idx / 16) as f32;
        let card = Rect::from_xywh(col * 60.0, row * 40.0, 52.0, 32.0).ok_or("card")?;
        let label =
            Rect::from_xywh(col * 60.0 + 6.0, row * 40.0 + 8.0, 36.0, 14.0).ok_or("label")?;
        items.push((card, quad_key));
        items.push((label, text_key));
    }

    let mut planner = BatchPlannerV2::new();
    let batches = planner.plan(&items);
    // 512 交替图元在安全全局合批下收敛为 2 次 draw call（远低于 <100 门禁）。
    assert_eq!(batches.len(), 2);
    assert_eq!(batches[0].item_indices().len(), 256);
    assert_eq!(batches[1].item_indices().len(), 256);

    // 在顶部叠加一张覆盖前几张卡片的弹窗 Quad，必须开新批次防止遮挡反转。
    let modal = Rect::from_xywh(10.0, 10.0, 200.0, 120.0).ok_or("modal")?;
    items.push((modal, quad_key));
    let batches_with_modal = planner.plan(&items);
    assert_eq!(batches_with_modal.len(), 3);
    assert_eq!(batches_with_modal[2].item_indices(), &[512]);
    Ok(())
}

#[test]
fn staging_belt_pipeline_cache_and_atlas_dirty_rect_upload_planner_work()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. StagingRingBelt 稳态 0 重分配
    let mut belt = StagingRingBelt::with_slot_capacity(1024);
    let payload = [42_u8; 256];
    for frame in 1..=30 {
        belt.begin_frame(frame);
        let (_, offset) = belt.write_slice(&payload);
        assert_eq!(offset, 0);
        assert_eq!(belt.active_bytes(), 256);
    }
    assert_eq!(belt.reallocations(), 0);
    assert_eq!(belt.peak_bytes(), 256);

    // 2. PipelineCacheStore 持久化、校验与损坏/跨适配器安全回退
    let tmp =
        std::env::temp_dir().join(format!("apex-v5-pipeline-cache-{}.bin", std::process::id()));
    let mut store = PipelineCacheStore::new(0xDEAD_BEEF_CAFE_0001);
    store.save_to_path(&tmp, b"wgsl-binary-blob")?;
    assert_eq!(
        store.load_from_path(&tmp).as_deref(),
        Some(&b"wgsl-binary-blob"[..])
    );
    assert_eq!(store.hits(), 1);

    let mut other_adapter = PipelineCacheStore::new(0x1234_5678);
    assert!(other_adapter.load_from_path(&tmp).is_none());
    assert_eq!(other_adapter.misses(), 1);
    let _ = std::fs::remove_file(&tmp);

    // 3. AtlasUploadPlanner 增量脏矩形上传 vs 空闲 0 字节
    let page = Bitmap::new(
        PhysicalSize::new(512, 128),
        BitmapFormat::Mask8,
        vec![255_u8; 512 * 128],
    )?;
    let mut uploader = AtlasUploadPlanner::new();
    assert!(uploader.plan_uploads(&[&page], &[]).is_empty());
    assert_eq!(uploader.total_uploaded_bytes(), 0);

    let uploads = uploader.plan_uploads(
        &[&page],
        &[
            AtlasDirtyRegion::new(0, [8, 8], [10, 12]),
            AtlasDirtyRegion::new(0, [18, 8], [8, 12]),
        ],
    );
    assert_eq!(uploads.len(), 1);
    assert_eq!(uploads[0].page_version(), 1);
    assert_eq!(uploads[0].delta().extent(), [18, 12]);
    // 增量上传仅 216 字节，远小于整页 65,536 字节。
    assert_eq!(uploader.total_uploaded_bytes(), 216);
    Ok(())
}
