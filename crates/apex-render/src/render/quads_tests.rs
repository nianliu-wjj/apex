use std::error::Error;
use std::sync::mpsc;
use std::time::Duration;

use crate::software::Framebuffer;
use apex_base::core::{Color, PhysicalSize, Rect, Rgba};
use apex_base::scene::{Bitmap, BitmapFormat, Fill, ImageQuad, LinearGradient, Node, Quad, Scene};

use super::QuadRenderer;

#[test]
#[ignore = "requires a working native wgpu adapter; run explicitly to verify backend parity"]
fn quads_images_and_shaped_glyphs_match_software() -> Result<(), Box<dyn Error>> {
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::from_env_or_default());
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    #[allow(
        clippy::print_stderr,
        reason = "native test evidence identifies the backend"
    )]
    {
        let info = adapter.get_info();
        eprintln!("Apex readback adapter: {:?} {}", info.backend, info.name);
    }
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut renderer = QuadRenderer::new(&device, format);
    let size = PhysicalSize::new(64, 48);
    let scale = 1.5_f32;
    let background = Color::rgb(40, 50, 30);
    let bounds = Rect::from_xywh(8.25, 5.5, 24.0, 18.0).ok_or("fixture bounds")?;
    let mut scene = Scene::default();
    let stroke_bounds = Rect::from_xywh(32.0, 2.0, 10.0, 10.0).ok_or("stroke bounds")?;
    scene.insert(
        None,
        Node::default().with_draw(Some(
            Quad::new(stroke_bounds, Fill::Solid(Color::rgb(255, 255, 255).into()))
                .rounded(3.0)
                .stroked(1.0)
                .into(),
        )),
    )?;
    let group = scene.insert(
        None,
        Node::default().with_clip(Rect::from_xywh(4.0, 4.5, 26.5, 22.0)),
    )?;
    scene.insert(
        Some(group),
        Node::default().with_draw(Some(
            Quad::new(bounds, Fill::Solid(Rgba::new(Color::default(), 120)))
                .rounded(4.0)
                .feathered(4.0)
                .into(),
        )),
    )?;
    scene.insert(
        Some(group),
        Node::default().with_draw(Some(
            Quad::new(
                bounds,
                Fill::Vertical {
                    top: Color::rgb(180, 0, 20).into(),
                    bottom: Rgba::new(Color::rgb(20, 180, 240), 130),
                },
            )
            .rounded(4.0)
            .into(),
        )),
    )?;
    let gradient_bounds = Rect::from_xywh(32.0, 14.0, 9.0, 12.0).ok_or("gradient bounds")?;
    scene.insert(
        None,
        Node::default()
            .with_draw(Some(
                Quad::new(
                    gradient_bounds,
                    Fill::VerticalSrgb {
                        top: Color::rgb(79, 174, 252).into(),
                        bottom: Rgba::new(Color::rgb(0, 107, 255), 80),
                    },
                )
                .rounded(2.0)
                .into(),
            ))
            .with_layer_spec(Some(
                apex_base::scene::LayerSpec::default().with_opacity(0.7),
            )),
    )?;
    let color = Bitmap::new(
        PhysicalSize::new(2, 2),
        BitmapFormat::Rgba8Srgb,
        vec![
            255, 64, 64, 127, 32, 255, 128, 255, 32, 132, 255, 200, 0, 0, 0, 0,
        ],
    )?;
    let mask = Bitmap::new(
        PhysicalSize::new(3, 2),
        BitmapFormat::Mask8,
        vec![0, 190, 255, 255, 190, 0],
    )?;
    for (bitmap, x, source) in [
        (&color, 0.75, [0, 0, 2, 2]),
        (&color, 11.75, [1, 0, 2, 2]),
        (&mask, 17.75, [0, 0, 3, 2]),
        (&color, 31.0, [0, 0, 2, 2]),
    ] {
        let target = Rect::from_xywh(x, 15.25, 11.0, 10.0).ok_or("image bounds")?;
        let image = ImageQuad::new(bitmap.clone(), target)
            .with_source(source)?
            .tinted(Rgba::new(Color::rgb(202, 211, 148), 172));
        scene.insert(Some(group), Node::default().with_draw(Some(image.into())))?;
    }
    // 合成四个字形位图：保留图像/字形四边形与软件光栅的对照语义，
    // 同时移除 apex-render → apex-ui 的 dev 依赖环（crates.io 发布必需）。
    let glyph_pixels = vec![240_u8; 8 * 10 * 4];
    let glyphs = (0..4)
        .map(|index| {
            let bitmap = Bitmap::new(
                PhysicalSize::new(8, 10),
                BitmapFormat::Rgba8Srgb,
                glyph_pixels.clone(),
            )?;
            let target =
                Rect::from_xywh(4.0 + index as f32 * 9.0, 24.0, 8.0, 10.0).ok_or("glyph bounds")?;
            Ok(ImageQuad::new(bitmap, target))
        })
        .collect::<Result<Vec<ImageQuad>, Box<dyn Error>>>()?;
    assert_eq!(glyphs.len(), 4);
    let atlas_bytes = glyphs[0].bitmap().bytes().len() as u64;
    for glyph in glyphs {
        scene.insert(
            None,
            Node::default().with_draw(Some(glyph.into())).with_layer(1),
        )?;
    }
    let draw_gradient = |index: usize, end_color: Rgba| -> Result<Node, Box<dyn Error>> {
        let bounds =
            Rect::from_xywh(21.0 + index as f32 * 11.0, 27.0, 8.0, 5.0).ok_or("angle bounds")?;
        let gradient = LinearGradient::new(
            135.0 - index as f32 * 80.0,
            [
                (0.0, Rgba::new(Color::rgb(222, 43, 5), 97)),
                (0.30, Color::rgb(255, 137, 100).into()),
                (0.30, Color::rgb(0, 180, 80).into()),
                (1.0, end_color),
            ],
        )
        .ok_or("angular gradient")?;
        Ok(Node::default()
            .with_draw(Some(
                Quad::new(bounds, Fill::LinearSrgb(gradient))
                    .rounded(2.0)
                    .into(),
            ))
            .with_layer_spec(Some(
                apex_base::scene::LayerSpec::default().with_opacity(0.7),
            )))
    };
    let end = Rgba::new(Color::rgb(90, 110, 255), 75);
    let first_gradient = scene.insert(None, draw_gradient(0, end)?)?;
    scene.insert(None, draw_gradient(1, end)?)?;
    let items = scene.paint_items();
    let bytes = renderer.prepare(&device, &queue, size, scale, &items)?;
    assert_eq!(*bytes.instances(), 13);
    assert_eq!(*bytes.instance_upload_bytes(), 13 * 80 + 8 * 32);
    assert_eq!(*bytes.texture_upload_bytes(), 22 + atlas_bytes);
    let extent = wgpu::Extent3d {
        width: *size.width(),
        height: *size.height(),
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Apex parity texture"),
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Apex parity readback"),
        size: u64::from(*size.width() * *size.height() * 4),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    let [r, g, b] = background.linear_rgb();
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Apex parity draw"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a: 1.0 }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        assert_eq!(renderer.encode(&mut pass), 3);
    }
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(*size.width() * 4),
                rows_per_image: None,
            },
        },
        extent,
    );
    let submission = queue.submit([encoder.finish()]);
    let (send, recv) = mpsc::channel();
    readback
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| {
            let _ = send.send(result);
        });
    let timeout = Duration::from_secs(10);
    device.poll(wgpu::PollType::Wait {
        submission_index: Some(submission),
        timeout: Some(timeout),
    })?;
    recv.recv_timeout(timeout)??;
    let mut software = Framebuffer::default();
    software.draw(size, background, scale, &items)?;
    assert!(
        software
            .pixels()
            .chunks_exact(64)
            .skip(40)
            .flatten()
            .any(|&pixel| pixel != 0x0028321e)
    );
    let rgba = readback.slice(..).get_mapped_range();
    let pixel = |x: usize, y: usize| &rgba[(y * 64 + x) * 4..][..4];
    assert_eq!(pixel(48, 3), [40, 50, 30, 255]); // outside the rounded corner
    assert_eq!(pixel(55, 3), [255; 4]); // inside the stroke
    assert_eq!(pixel(55, 10), [40, 50, 30, 255]); // inside the hole
    for (index, (gpu, cpu)) in rgba.chunks_exact(4).zip(software.pixels()).enumerate() {
        let [_, red, green, blue] = cpu.to_be_bytes();
        let expected = [red, green, blue, 255];
        assert!(
            gpu.iter()
                .zip(expected)
                .all(|(actual, expected)| actual.abs_diff(expected) <= 3),
            "pixel {index}: {gpu:?} vs {expected:?}"
        );
    }
    let reused = renderer.prepare(&device, &queue, size, scale, &items)?;
    assert_eq!(*reused.instance_upload_bytes(), 0);
    assert_eq!(*reused.texture_upload_bytes(), 0);
    scene.update(first_gradient, draw_gradient(0, Color::default().into())?)?;
    let recolored = renderer.prepare(&device, &queue, size, scale, &scene.paint_items())?;
    assert_eq!(*recolored.instance_upload_bytes(), 8 * 32);
    // Keep the 256-node gate deterministic: half are outside the viewport,
    // the remainder interleave solid and mask draws across different clip rectangles.
    let mut stress = Scene::default();
    for i in 0..256 {
        let x = (i % 16) as f32 * 20.0;
        let y = (i / 16) as f32 * 20.0 + if i < 128 { 0.0 } else { 650.0 };
        let bounds = Rect::from_xywh(x, y, 12.0, 12.0).ok_or("stress fixture bounds")?;
        let draw = if i % 2 == 0 {
            Quad::new(bounds, Fill::Solid(background.into())).into()
        } else {
            ImageQuad::new(mask.clone(), bounds).into()
        };
        stress.insert(
            None,
            Node::default()
                .with_clip(Some(bounds))
                .with_draw(Some(draw)),
        )?;
    }
    let stress = stress.paint_items();
    assert_eq!(stress.len(), 256);
    for (stress_size, visible) in [
        (PhysicalSize::new(2160, 1480), 128),
        (PhysicalSize::new(3840, 2160), 256),
    ] {
        let report = renderer.prepare(&device, &queue, stress_size, 2.0, &stress)?;
        assert_eq!(*report.instances(), visible);
        assert_eq!(*report.texture_upload_bytes(), 0);
        let stress_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Apex 2x stress target"),
            size: wgpu::Extent3d {
                width: *stress_size.width(),
                height: *stress_size.height(),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let stress_view = stress_texture.create_view(&Default::default());
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &stress_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            assert_eq!(renderer.encode(&mut pass), 1);
        }
        let submission = queue.submit([encoder.finish()]);
        device.poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(timeout),
        })?;
    }
    // Mask pages introduced over many frames must not spill into standalone draws
    // just because historical (now fence-complete) pages filled the array.
    for generation in 0..17_u32 {
        let mut churn = Scene::default();
        for index in 0..18_u32 {
            let id = (generation * 18 + index).to_le_bytes();
            let mut pixels = vec![255; 96 * 3];
            pixels[..4].copy_from_slice(&id);
            let mask = Bitmap::new(PhysicalSize::new(3, 96), BitmapFormat::Mask8, pixels)?;
            churn.insert(
                None,
                Node::default().with_draw(Some(ImageQuad::new(mask, bounds).into())),
            )?;
        }
        let frame = 4 + u64::from(generation);
        renderer.prepare_for_frame(&device, &queue, size, scale, &churn.paint_items(), frame)?;
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            assert_eq!(
                renderer.encode(&mut pass),
                1,
                "mask generation {generation}"
            );
        }
        let submission = queue.submit([encoder.finish()]);
        device.poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(timeout),
        })?;
        renderer.retire_completed(frame);
    }
    assert!(*renderer.residency_stats().evictions() > 0);
    Ok(())
}
