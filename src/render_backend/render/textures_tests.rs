use super::*;
use apex_base::core::PhysicalSize;

#[test]
#[ignore = "requires a working native wgpu adapter"]
fn gpu_texture_pages_upload_cache_share_fallback_and_reclaim_completed_layers()
-> Result<(), Box<dyn std::error::Error>> {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_limits: wgpu::Limits {
            max_texture_dimension_2d: 1024,
            ..Default::default()
        },
        ..Default::default()
    }))?;
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2Array,
                multisampled: false,
            },
            count: None,
        }],
    });
    let mut textures = Textures::new(&device, layout);
    textures.begin(1);
    let mask = Bitmap::new(PhysicalSize::new(2, 2), BitmapFormat::Mask8, vec![255; 4])?;
    assert_eq!(textures.ensure(&device, &queue, &mask)?, 4);
    assert_eq!(textures.layer(&mask), Some(0));
    assert_eq!(textures.ensure(&device, &queue, &mask)?, 0);
    assert_eq!(*textures.stats().hits(), 1);
    assert_eq!(*textures.stats().misses(), 1);
    assert_eq!(textures.binding(Some(&mask)), textures.binding(None));
    let rgba = Bitmap::new(
        PhysicalSize::new(1, 1),
        BitmapFormat::Rgba8Srgb,
        vec![255; 4],
    )?;
    assert_eq!(textures.ensure(&device, &queue, &rgba)?, 4);
    assert_eq!(textures.layer(&rgba), None);
    assert_ne!(textures.binding(Some(&rgba)), textures.binding(None));
    let large = Bitmap::new(
        PhysicalSize::new(MASK_WIDTH + 1, 1),
        BitmapFormat::Mask8,
        vec![255; (MASK_WIDTH + 1) as usize],
    )?;
    assert_eq!(
        textures.ensure(&device, &queue, &large)?,
        u64::from(MASK_WIDTH + 1)
    );
    assert_eq!(textures.layer(&large), None);
    let count = textures.layers.len();
    for _ in 1..count {
        let bitmap = Bitmap::new(PhysicalSize::new(1, 1), BitmapFormat::Mask8, vec![255])?;
        textures.ensure(&device, &queue, &bitmap)?;
        assert!(textures.layer(&bitmap).is_some());
    }
    let overflow = Bitmap::new(PhysicalSize::new(1, 1), BitmapFormat::Mask8, vec![254])?;
    textures.ensure(&device, &queue, &overflow)?;
    assert_eq!(textures.layer(&overflow), None);
    textures.end();
    textures.retire_completed(1);
    textures.retire_completed(0);
    assert_eq!(textures.completed_frame, 1);
    textures.begin(5);
    assert_eq!(
        textures
            .layers
            .iter()
            .filter(|slot| slot.strong_count() == 0)
            .count(),
        MASK_LAYER_RESERVE.min(count)
    );
    let limit = device.limits().max_texture_dimension_2d;
    let invalid = Bitmap::new(
        PhysicalSize::new(limit + 1, 1),
        BitmapFormat::Mask8,
        vec![0; (limit + 1) as usize],
    )?;
    assert!(matches!(
        textures.ensure(&device, &queue, &invalid),
        Err(GpuError::BitmapExtent(_, _))
    ));
    device.poll(wgpu::PollType::wait_indefinitely())?;
    Ok(())
}
