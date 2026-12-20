use apex_base::core::{Color, PhysicalSize, Rect};
use apex_base::scene::{DamageTracker, Fill, PaintItem, Quad};

use crate::render::quads::intersects_clip;

pub(super) struct RetainedTarget {
    texture: wgpu::Texture,
    pub(super) view: wgpu::TextureView,
    state: (PhysicalSize, f32, Color),
}

impl RetainedTarget {
    pub(super) fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        size: PhysicalSize,
        scale: f32,
        color: Color,
    ) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Apex retained frame"),
            size: wgpu::Extent3d {
                width: *size.width(),
                height: *size.height(),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        Self {
            texture,
            view,
            state: (size, scale, color),
        }
    }

    pub(super) fn matches(&self, size: PhysicalSize, scale: f32, color: Color) -> bool {
        self.state == (size, scale, color)
    }

    pub(super) fn copy_to(&self, encoder: &mut wgpu::CommandEncoder, frame: &wgpu::Texture) {
        encoder.copy_texture_to_texture(
            self.texture.as_image_copy(),
            frame.as_image_copy(),
            self.texture.size(),
        );
    }
}

pub(super) fn damage_region(
    size: PhysicalSize,
    scale: f32,
    damage: &DamageTracker,
) -> Option<Rect> {
    if damage.is_full_redraw() {
        return None;
    }
    let width = *size.width() as f32;
    let height = *size.height() as f32;
    let mut edges = [width, height, 0.0_f32, 0.0_f32];
    for rect in damage.rects() {
        let [l, t, r, b] = rect.edges();
        let x0 = ((l * scale).floor() - 1.0).clamp(0.0, width);
        let y0 = ((t * scale).floor() - 1.0).clamp(0.0, height);
        let x1 = ((r * scale).ceil() + 1.0).clamp(0.0, width);
        let y1 = ((b * scale).ceil() + 1.0).clamp(0.0, height);
        if x0 < x1 && y0 < y1 {
            edges = [
                edges[0].min(x0),
                edges[1].min(y0),
                edges[2].max(x1),
                edges[3].max(y1),
            ];
        }
    }
    let [l, t, r, b] = edges;
    // Large changes are cheaper to draw directly into the swapchain without a full-surface copy.
    if (r - l) * (b - t) > width * height * 0.25 {
        return None;
    }
    Rect::from_edges(l / scale, t / scale, r / scale, b / scale)
}

pub(super) fn paint_region(
    out: &mut Vec<PaintItem>,
    items: &[PaintItem],
    region: Rect,
    background: Color,
    scale: f32,
) -> bool {
    out.clear();
    let [l, t, r, b] = region.edges();
    let pad = 1.0 / scale;
    let Some(clear) = Rect::from_edges(l - pad, t - pad, r + pad, b + pad) else {
        return false;
    };
    let Some(first) = items.first() else {
        return false;
    };
    // Jump past the quad's analytic edge AA so every covered pixel gets an opaque clear.
    out.push(PaintItem::with_all(
        *first.id(),
        0,
        Some(region),
        Quad::new(clear, Fill::Solid(background.into())).into(),
    ));
    out.extend(items.iter().filter_map(|item| {
        let clip = item
            .clip()
            .map_or(Some(region), |clip| clip.intersect(region))?;
        if !intersects_clip(item.draw(), [r, b], clip.edges(), scale) {
            return None;
        }
        let mut item = item.clone();
        item.set_clip(Some(clip));
        Some(item)
    }));
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::quads::QuadRenderer;
    use apex_base::core::Rgba;
    use apex_base::scene::{Node, Scene};

    #[test]
    fn damage_region_handles_full_empty_outside_sparse_and_large_damage()
    -> Result<(), Box<dyn std::error::Error>> {
        let size = PhysicalSize::new(200, 200);
        let mut damage = DamageTracker::default();
        assert!(damage_region(size, 1.0, &damage).is_none());
        damage.mark_full();
        assert!(damage_region(size, 1.0, &damage).is_none());
        damage.clear();
        damage.record_change(None, Rect::from_xywh(500.0, 500.0, 10.0, 10.0), 0.0);
        assert!(damage_region(size, 1.0, &damage).is_none());
        damage.clear();
        damage.record_change(None, Rect::from_xywh(20.0, 20.0, 5.0, 5.0), 0.0);
        assert_eq!(
            damage_region(size, 1.0, &damage)
                .ok_or("sparse region")?
                .edges(),
            [15.0, 15.0, 33.0, 33.0]
        );
        damage.clear();
        damage.record_change(None, Rect::from_xywh(0.0, 0.0, 180.0, 180.0), 0.0);
        assert!(damage_region(size, 1.0, &damage).is_none());
        Ok(())
    }

    #[test]
    fn paint_region_adds_background_intersects_clips_and_skips_outside_items()
    -> Result<(), Box<dyn std::error::Error>> {
        let rect = |x, y, w, h| Rect::from_xywh(x, y, w, h).ok_or("rect");
        let region = rect(0.0, 0.0, 20.0, 20.0)?;
        let mut out = Vec::new();
        assert!(!paint_region(&mut out, &[], region, Color::default(), 1.0));
        let mut scene = Scene::default();
        for bounds in [rect(1.0, 1.0, 5.0, 5.0)?, rect(50.0, 50.0, 5.0, 5.0)?] {
            scene.insert(
                None,
                Node::default().with_draw(Some(
                    Quad::new(bounds, Fill::Solid(Color::default().into())).into(),
                )),
            )?;
        }
        let mut items = scene.paint_items();
        items[0].set_clip(Some(rect(2.0, 2.0, 5.0, 5.0)?));
        assert!(paint_region(
            &mut out,
            &items,
            region,
            Color::rgb(1, 2, 3),
            1.0
        ));
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].clip(), &Some(region));
        assert_eq!(out[1].clip(), &Some(rect(2.0, 2.0, 5.0, 5.0)?));
        items[0].set_clip(Some(rect(50.0, 50.0, 5.0, 5.0)?));
        assert!(paint_region(
            &mut out,
            &items,
            region,
            Color::default(),
            1.0
        ));
        assert_eq!(out.len(), 1);
        assert!(!paint_region(
            &mut out,
            &items,
            region,
            Color::default(),
            f32::NAN
        ));
        Ok(())
    }

    #[test]
    #[ignore = "requires a working native wgpu adapter"]
    fn retained_gpu_damage_matches_full_frame() -> Result<(), Box<dyn std::error::Error>> {
        let instance = wgpu::Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))?;
        let size = PhysicalSize::new(128, 96);
        let scale = 1.25;
        let color = Color::rgb(47, 100, 213);
        let format = wgpu::TextureFormat::Bgra8UnormSrgb;
        let target = RetainedTarget::new(&device, format, size, scale, color);
        let mut renderer = QuadRenderer::new(&device, format);
        let mut scene = Scene::default();
        let quad = |bounds, rgba| {
            Node::default().with_draw(Some(
                Quad::new(bounds, Fill::Solid(rgba)).rounded(3.0).into(),
            ))
        };
        let rect = |x, y, w, h| Rect::from_xywh(x, y, w, h).ok_or("invalid fixture bounds");
        let shadow = |x| -> Result<Node, &str> {
            let q = Quad::new(
                rect(x, 5.0, 7.0, 7.0)?,
                Fill::Solid(Rgba::new(Color::default(), 128)),
            )
            .rounded(3.0)
            .feathered(3.0);
            Ok(Node::default().with_draw(Some(q.into())))
        };
        let moved = scene.insert(None, shadow(4.25)?)?;
        let group = scene.insert(
            None,
            Node::default().with_clip(Some(rect(10.5, 4.5, 15.0, 32.0)?)),
        )?;
        scene.insert(
            Some(group),
            quad(
                rect(8.0, 1.0, 33.0, 38.0)?,
                Rgba::new(Color::rgb(200, 27, 47), 155),
            ),
        )?;
        scene.insert(
            None,
            quad(rect(80.0, 54.0, 9.0, 7.0)?, Color::rgb(20, 90, 255).into()),
        )?;
        let output = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: target.texture.size(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let [r, g, b] = color.linear_rgb();
        let clear = wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a: 1.0 });
        let mut draw = |items: &[PaintItem], load| -> Result<Vec<u8>, Box<dyn std::error::Error>> {
            renderer.prepare(&device, &queue, size, scale, items)?;
            let mut encoder = device.create_command_encoder(&Default::default());
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &target.view,
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                });
                assert_eq!(renderer.encode(&mut pass), 1);
            }
            target.copy_to(&mut encoder, &output);
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: 128 * 96 * 4,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            encoder.copy_texture_to_buffer(
                output.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(128 * 4),
                        rows_per_image: None,
                    },
                },
                output.size(),
            );
            let result = queue.submit([encoder.finish()]);
            let (tx, rx) = std::sync::mpsc::channel();
            buffer
                .slice(..)
                .map_async(wgpu::MapMode::Read, move |status| {
                    let _ = tx.send(status);
                });
            let timeout = std::time::Duration::from_secs(10);
            device.poll(wgpu::PollType::Wait {
                submission_index: Some(result),
                timeout: Some(timeout),
            })?;
            rx.recv_timeout(timeout)??;
            Ok(buffer.slice(..).get_mapped_range().to_vec())
        };
        let old = draw(&scene.paint_items(), clear)?;
        scene.clear_damage();
        scene.update(moved, shadow(17.5)?)?;
        let items = scene.paint_items();
        let region = damage_region(size, scale, scene.damage()).ok_or("expected sparse damage")?;
        let mut clipped = Vec::new();
        assert!(paint_region(&mut clipped, &items, region, color, scale));
        assert_eq!(clipped.len(), 3, "background and two intersecting quads");
        let partial = draw(&clipped, wgpu::LoadOp::Load)?;
        let full = draw(&items, clear)?;
        assert_ne!(old, partial);
        for (i, (actual, expected)) in partial
            .chunks_exact(4)
            .zip(full.chunks_exact(4))
            .enumerate()
        {
            assert_eq!(actual, expected, "pixel ({}, {})", i % 128, i / 128);
        }
        Ok(())
    }
}
