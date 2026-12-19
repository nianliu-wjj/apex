use super::*;
use apex_base::core::{Color, Rect, Rgba};
use apex_base::scene::{Node, PathPrim, PathStroke, Scene};

#[test]
#[ignore = "requires a working native wgpu adapter"]
fn gpu_paths_prepare_fill_stroke_clips_reuse_buffers_and_encode_empty_and_nonempty_passes()
-> Result<(), Box<dyn std::error::Error>> {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut renderer = PathRenderer::new(&device, format);
    let size = PhysicalSize::new(64, 64);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let encode = |renderer: &PathRenderer| -> u32 {
        let mut encoder = device.create_command_encoder(&Default::default());
        let calls;
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            calls = renderer.encode(&mut pass);
        }
        queue.submit([encoder.finish()]);
        calls
    };
    assert_eq!(renderer.prepare(&device, &queue, size, 1.0, &[]), 0);
    assert_eq!(encode(&renderer), 0);
    let clip = Rect::from_xywh(0.0, 0.0, 32.0, 32.0).ok_or("clip")?;
    let points = vec![[5.0, 5.0], [25.0, 5.0], [25.0, 25.0], [5.0, 25.0]];
    let path = PathPrim::new(points.clone(), Color::rgb(255, 0, 0).into())
        .ok_or("path")?
        .with_stroke(PathStroke::new(Color::rgb(0, 0, 255).into(), 2.0));
    let mut scene = Scene::default();
    scene.insert(
        None,
        Node::default()
            .with_draw(Some(path.into()))
            .with_clip(Some(clip)),
    )?;
    let invisible = PathPrim::new(points, Rgba::new(Color::default(), 0))
        .ok_or("invisible")?
        .with_stroke(PathStroke::new(Rgba::new(Color::default(), 0), 2.0));
    scene.insert(None, Node::default().with_draw(Some(invisible.into())))?;
    let items = scene.paint_items();
    let bytes = renderer.prepare(&device, &queue, size, 1.0, &items);
    assert!(bytes > 0);
    assert_eq!(
        bytes,
        renderer.vertices.len() as u64 * size_of::<PathVertex>() as u64
    );
    assert!(
        renderer
            .vertices
            .iter()
            .all(|vertex| vertex.clip == clip.edges())
    );
    assert!(
        renderer
            .vertices
            .iter()
            .any(|vertex| vertex.color == [1.0, 0.0, 0.0, 1.0])
    );
    assert!(
        renderer
            .vertices
            .iter()
            .any(|vertex| vertex.color == [0.0, 0.0, 1.0, 1.0])
    );
    let capacity = renderer.vertex_buffer.as_ref().ok_or("buffer")?.size();
    assert_eq!(renderer.prepare(&device, &queue, size, 1.0, &items), bytes);
    assert_eq!(
        renderer.vertex_buffer.as_ref().ok_or("buffer")?.size(),
        capacity
    );
    assert_eq!(encode(&renderer), 1);
    let large = items.iter().cycle().take(20).cloned().collect::<Vec<_>>();
    assert!(renderer.prepare(&device, &queue, size, 2.0, &large) > bytes);
    assert!(renderer.vertex_buffer.as_ref().ok_or("buffer")?.size() > capacity);
    assert_eq!(encode(&renderer), 1);
    assert_eq!(renderer.prepare(&device, &queue, size, 1.0, &[]), 0);
    assert_eq!(encode(&renderer), 0);
    device.poll(wgpu::PollType::wait_indefinitely())?;
    Ok(())
}
