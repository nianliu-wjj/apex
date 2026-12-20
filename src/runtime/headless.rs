use std::time::Instant;

use apex::scene::{PaintItem, Scene};
use apex::software::{Framebuffer, FramebufferError};

use crate::runtime::{Color, FrameStats, PhysicalSize};

/// 将 `0x00RRGGBB` 帧缓冲切片编码为标准无损 PNG 字节流（纯 Rust 零外部依赖，不增加 Release 二进制体积）。
///
/// # Errors
/// 尺寸为 0 或像素数量与 `width * height` 不匹配时返回 [`std::io::Error`]。
pub fn encode_rgb32_png(size: PhysicalSize, pixels: &[u32]) -> std::io::Result<Vec<u8>> {
    let w = *size.width() as usize;
    let h = *size.height() as usize;
    if w == 0 || h == 0 || pixels.len() != w.saturating_mul(h) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "invalid framebuffer size or pixel buffer length for PNG encoding",
        ));
    }
    let row_bytes = 1 + w * 3;
    let mut raw = Vec::with_capacity(row_bytes * h);
    for y in 0..h {
        raw.push(0); // Filter type 0 (None)
        for x in 0..w {
            let p = pixels[y * w + x];
            raw.push(((p >> 16) & 0xff) as u8);
            raw.push(((p >> 8) & 0xff) as u8);
            raw.push((p & 0xff) as u8);
        }
    }
    // 打包为合法无压缩 zlib（RFC 1950 + RFC 1951 Stored Blocks + Adler-32）。
    let mut zlib = Vec::with_capacity(raw.len() + 64);
    zlib.push(0x78);
    zlib.push(0x01);
    let mut offset = 0usize;
    while offset < raw.len() {
        let len = (raw.len() - offset).min(65_535);
        let is_final = u8::from(offset + len >= raw.len());
        zlib.push(is_final);
        let len16 = len as u16;
        zlib.extend_from_slice(&len16.to_le_bytes());
        zlib.extend_from_slice(&(!len16).to_le_bytes());
        zlib.extend_from_slice(&raw[offset..offset + len]);
        offset += len;
    }
    let adler = adler32(&raw);
    zlib.extend_from_slice(&adler.to_be_bytes());

    let mut out = Vec::with_capacity(zlib.len() + 64);
    out.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]); // PNG signature
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]); // 8-bit Truecolor RGB
    write_png_chunk(&mut out, b"IHDR", &ihdr);
    write_png_chunk(&mut out, b"IDAT", &zlib);
    write_png_chunk(&mut out, b"IEND", &[]);
    Ok(out)
}

fn adler32(data: &[u8]) -> u32 {
    const MOD: u32 = 65_521;
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in data {
        a = (a + u32::from(byte)) % MOD;
        b = (b + a) % MOD;
    }
    (b << 16) | a
}

fn crc32(kind: &[u8; 4], data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in kind.iter().chain(data.iter()) {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn write_png_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    out.extend_from_slice(&crc32(kind, data).to_be_bytes());
}

/// A manually driven offscreen window that requires no display or adapter.
#[derive(Debug)]
pub struct HeadlessWindow {
    size: PhysicalSize,
    scale: f32,
    color: Color,
    framebuffer: Framebuffer,
    scene: Scene,
    items: Vec<PaintItem>,
    pending: bool,
    stats: FrameStats,
}

impl HeadlessWindow {
    /// Creates a window with a pending first frame.
    #[must_use]
    pub fn new(size: PhysicalSize, color: Color) -> Self {
        Self {
            size,
            scale: 1.0,
            color,
            framebuffer: Framebuffer::default(),
            scene: Scene::default(),
            items: Vec::new(),
            pending: true,
            stats: FrameStats::default(),
        }
    }

    /// Changes the requested extent. The change is applied on the next frame.
    pub fn resize(&mut self, size: PhysicalSize) {
        self.pending |= self.size != size;
        self.size = size;
    }

    /// Changes the logical-to-physical pixel ratio, normally `1.0` in headless tests.
    /// # Errors
    /// Rejects ratios that the software renderer cannot use.
    pub fn set_scale_factor(&mut self, scale: f32) -> Result<(), FramebufferError> {
        if scale <= 0.0 || !scale.is_finite() || !scale.recip().is_finite() {
            return Err(FramebufferError::Scale(scale));
        }
        self.pending |= self.scale != scale;
        self.scale = scale;
        Ok(())
    }

    /// Changes the background. Multiple changes before a frame are coalesced.
    pub fn set_background(&mut self, color: Color) {
        self.pending |= self.color != color;
        self.color = color;
    }

    /// Edits the retained scene, scheduling a draw only if an edit changes it.
    pub fn update_scene<T>(&mut self, apply: impl FnOnce(&mut Scene) -> T) -> T {
        let revision = self.scene.revision();
        let result = apply(&mut self.scene);
        self.pending |= self.scene.revision() != revision;
        result
    }

    /// Borrows the retained scene read-only without scheduling a redraw.
    #[must_use]
    pub const fn scene(&self) -> &Scene {
        &self.scene
    }

    /// Borrows the retained scene for editing and schedules a frame.
    pub fn scene_mut(&mut self) -> &mut Scene {
        self.pending = true;
        &mut self.scene
    }

    /// 将当前离屏帧缓冲编码为标准 24-bit RGB PNG 字节流（零外部编码依赖，§3.6 / #69）。
    ///
    /// # Errors
    /// 像素缓冲尚未渲染或尺寸为空时返回 [`std::io::Error`]。
    pub fn capture_png(&self) -> std::io::Result<Vec<u8>> {
        encode_rgb32_png(self.size, self.pixels())
    }

    /// 将当前离屏帧缓冲直接导出为 PNG 文件（原子写盘前自动创建父目录，§3.6 / #69）。
    ///
    /// # Errors
    /// 像素缓冲无效或磁盘写入失败时返回 [`std::io::Error`]。
    pub fn save_png(&self, path: &std::path::Path) -> std::io::Result<()> {
        let bytes = self.capture_png()?;
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, bytes)
    }

    /// Draws pending work once, returning `false` for an idle or non-drawable window.
    /// # Errors
    /// Returns an error if the framebuffer cannot be resized. The request remains pending.
    pub fn render(&mut self) -> Result<bool, FramebufferError> {
        if !self.pending {
            return Ok(false);
        }
        let started = Instant::now();
        self.scene.collect_paint_items(&mut self.items);
        self.framebuffer.draw_damage(
            self.size,
            self.color,
            self.scale,
            &self.items,
            self.scene.damage(),
        )?;
        self.scene.clear_damage();
        self.scene.take_changes();
        self.pending = false;
        let rendered = self.size.is_drawable();
        if rendered {
            let elapsed = started.elapsed();
            self.stats.record(None, elapsed, elapsed);
        }
        Ok(rendered)
    }

    /// Last rendered pixels in row-major `0x00RRGGBB` format.
    #[must_use]
    pub fn pixels(&self) -> &[u32] {
        self.framebuffer.pixels()
    }

    /// Cumulative frame counters.
    #[must_use]
    pub const fn stats(&self) -> FrameStats {
        self.stats
    }
}
