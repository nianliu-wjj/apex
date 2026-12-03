use std::error::Error;
use std::sync::mpsc;
use std::time::Duration;

use apex_core::{Color, PhysicalSize, Rect, Rgba};
use apex_scene::{Fill, Node, Quad, Scene};
use apex_software::Framebuffer;

use super::QuadRenderer;

#[test]
#[ignore = "requires a working native wgpu adapter; run explicitly to verify backend parity"]
fn rounded_gradients_and_feather_match_software() -> Result<(), Box<dyn Error>> {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut renderer = QuadRenderer::new(&device, format);
    let size = PhysicalSize {
        width: 64,
        height: 48,
    };
    let scale = 1.5;
    let background = Color {
        red: 40,
        green: 50,
        blue: 30,
    };
    let bounds = Rect::from_xywh(8.25, 5.5, 24.0, 18.0).ok_or("fixture bounds")?;
    let mut scene = Scene::default();
    let group = scene.insert(
        None,
        Node {
            clip: Rect::from_xywh(4.0, 4.5, 26.5, 22.0),
            ..Node::default()
        },
    )?;
    scene.insert(
        Some(group),
        Node {
            quad: Some(
                Quad::new(
                    bounds,
                    Fill::Solid(Rgba {
                        color: Color::default(),
                        alpha: 120,
                    }),
                )
                .rounded(4.0)
                .feathered(4.0),
            ),
            ..Node::default()
        },
    )?;
    scene.insert(
        Some(group),
        Node {
            quad: Some(
                Quad::new(
                    bounds,
                    Fill::Vertical {
                        top: Color {
                            red: 180,
                            green: 0,
                            blue: 20,
                        }
                        .into(),
                        bottom: Rgba {
                            color: Color {
                                red: 20,
                                green: 180,
                                blue: 240,
                            },
                            alpha: 130,
                        },
                    },
                )
                .rounded(4.0),
            ),
            ..Node::default()
        },
    )?;
    let items = scene.paint_items();
    let bytes = renderer.prepare(&device, &queue, size, scale, &items)?;
    assert_eq!(bytes, 160);
    let extent = wgpu::Extent3d {
        width: size.width,
        height: size.height,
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
        size: u64::from(size.width * size.height * 4),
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
        assert_eq!(renderer.encode(&mut pass), 1);
    }
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size.width * 4),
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
    let rgba = readback.slice(..).get_mapped_range();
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
    assert_eq!(renderer.prepare(&device, &queue, size, scale, &items)?, 0);
    Ok(())
}
