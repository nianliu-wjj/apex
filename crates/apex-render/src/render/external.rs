//! 外部纹理导入、256 字节对齐 CPU 上传、NV12 色彩转换与三缓冲轮转归还协议（见 §3.8.5）。
//!
//! 支持三条路径：
//! 1. 同设备同队列 wgpu 纹理零拷贝；
//! 2. CPU 上传兜底（强制 `aligned_pitch = ceil(width * bpp / 256) * 256` 行对齐）；
//! 3. 按平台可选 wgpu-hal 原生句柄导入（安全校验见 [`crate::render::hal_import`]）。

use std::collections::VecDeque;

/// wgpu `write_texture` 强制行对齐粒度（字节）。
pub const TEXTURE_ROW_ALIGNMENT: u32 = 256;

/// YUV 色彩矩阵标准。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum YuvMatrix {
    /// SD 内容（BT.601）。
    Bt601,
    /// HD/FHD 内容（BT.709）。
    Bt709,
}

/// YUV 量化范围。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum YuvRange {
    /// 电视/视频标准范围（Y: 16..235, UV: 16..240）。
    Limited,
    /// 全范围（0..255）。
    Full,
}

/// 外部纹理色彩格式声明（必须由生产者提供，见 §3.8.5）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExternalColor {
    /// 标准 8-bit sRGB RGBA。
    Srgb,
    /// 线性 16-bit 浮点 scRGB / HDR。
    Rgba16Float,
    /// 双平面 NV12（Y + 交错 UV）。
    Nv12 {
        /// 色彩转换矩阵。
        matrix: YuvMatrix,
        /// 量化范围。
        range: YuvRange,
    },
}

/// 外部表面元数据描述（与 wgpu 句柄解耦，方便跨后端验证）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExternalSurfaceDesc {
    size_px: (u32, u32),
    color: ExternalColor,
    premultiplied: bool,
}

impl ExternalSurfaceDesc {
    /// 构造外部表面元数据描述。
    #[must_use]
    pub const fn new(size_px: (u32, u32), color: ExternalColor, premultiplied: bool) -> Self {
        Self {
            size_px,
            color,
            premultiplied,
        }
    }

    /// 声明的物理像素尺寸 `(width, height)`。
    #[must_use]
    pub const fn size_px(&self) -> (u32, u32) {
        self.size_px
    }

    /// 色彩空间与采样格式。
    #[must_use]
    pub const fn color(&self) -> ExternalColor {
        self.color
    }

    /// 是否已是预乘 alpha。
    #[must_use]
    pub const fn is_premultiplied(&self) -> bool {
        self.premultiplied
    }

    /// 校验外部不可信来源的尺寸声明与实际纹理尺寸是否严格一致（见 §3.8.5 错误处理）。
    #[must_use]
    pub const fn validate_actual_size(self, actual_px: (u32, u32)) -> bool {
        self.size_px.0 > 0
            && self.size_px.1 > 0
            && self.size_px.0 == actual_px.0
            && self.size_px.1 == actual_px.1
    }
}

/// 计算满足 wgpu 256 字节行对齐约束的 `bytes_per_row`。
#[must_use]
pub const fn aligned_bytes_per_row(width: u32, bytes_per_pixel: u32) -> u32 {
    let unaligned = width.saturating_mul(bytes_per_pixel);
    let rem = unaligned % TEXTURE_ROW_ALIGNMENT;
    if rem == 0 {
        unaligned
    } else {
        unaligned.saturating_add(TEXTURE_ROW_ALIGNMENT - rem)
    }
}

/// 将紧密排列的行主序像素缓冲逐行打包为 256 字节对齐的上传缓冲。
///
/// 若输入长度与 `width * height * bytes_per_pixel` 不匹配则返回 `None`。
#[must_use]
pub fn pack_rows_aligned(
    src: &[u8],
    width: u32,
    height: u32,
    bytes_per_pixel: u32,
) -> Option<(Vec<u8>, u32)> {
    let row_bytes = (width as usize).checked_mul(bytes_per_pixel as usize)?;
    let expected = row_bytes.checked_mul(height as usize)?;
    if src.len() != expected || row_bytes == 0 || height == 0 {
        return None;
    }
    let pitch = aligned_bytes_per_row(width, bytes_per_pixel);
    let pitch_usize = pitch as usize;
    let mut dst = vec![0u8; pitch_usize.checked_mul(height as usize)?];
    for y in 0..(height as usize) {
        let src_start = y * row_bytes;
        let dst_start = y * pitch_usize;
        dst[dst_start..dst_start + row_bytes]
            .copy_from_slice(&src[src_start..src_start + row_bytes]);
    }
    Some((dst, pitch))
}

/// 将单像素 NV12 `(y, u, v)` 转换为 sRGB `[r, g, b, 255]`（与 WGSL 转换矩阵一致）。
#[must_use]
pub fn nv12_pixel_to_rgba(y: u8, u: u8, v: u8, matrix: YuvMatrix, range: YuvRange) -> [u8; 4] {
    let (yf, uf, vf) = match range {
        YuvRange::Limited => (
            ((f32::from(y) - 16.0) / 219.0).clamp(0.0, 1.0),
            (f32::from(u) - 128.0) / 224.0,
            (f32::from(v) - 128.0) / 224.0,
        ),
        YuvRange::Full => (
            f32::from(y) / 255.0,
            (f32::from(u) - 128.0) / 255.0,
            (f32::from(v) - 128.0) / 255.0,
        ),
    };
    let (kr, kb) = match matrix {
        YuvMatrix::Bt601 => (0.299_f32, 0.114_f32),
        YuvMatrix::Bt709 => (0.2126_f32, 0.0722_f32),
    };
    let kg = 1.0 - kr - kb;
    let r = yf + 2.0 * (1.0 - kr) * vf;
    let b = yf + 2.0 * (1.0 - kb) * uf;
    let g = yf - (2.0 * kr * (1.0 - kr) * vf + 2.0 * kb * (1.0 - kb) * uf) / kg;
    [
        (r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (b.clamp(0.0, 1.0) * 255.0).round() as u8,
        255,
    ]
}

/// 生产者 / UI 三缓冲轮转槽（见 §3.8.5 同步与生命周期）。
///
/// 保证正在被 UI 采样的槽位**绝对不会被生产者覆写**，直到 UI 提交完成并显式归还。
#[derive(Debug)]
pub struct ExternalFrameRing<T> {
    free_for_producer: VecDeque<(usize, T)>,
    ready_for_ui: VecDeque<(usize, u64, T)>,
    in_flight_ui: Option<(usize, u64, T)>,
    next_frame_id: u64,
}

impl<T> ExternalFrameRing<T> {
    /// 用 2–3 个预分配纹理槽创建轮转池（推荐 3 个）。
    #[must_use]
    pub fn new(slots: Vec<T>) -> Self {
        let free_for_producer = slots.into_iter().enumerate().collect();
        Self {
            free_for_producer,
            ready_for_ui: VecDeque::new(),
            in_flight_ui: None,
            next_frame_id: 1,
        }
    }

    /// 生产者申请一个空闲槽位准备写入新帧；若全部被 UI 占用则返回 `None`。
    pub fn checkout_for_producer(&mut self) -> Option<(usize, T)> {
        self.free_for_producer.pop_front()
    }

    /// 生产者写入完毕并交付给 UI 采样队列，返回单调递增帧号。
    pub fn publish_from_producer(&mut self, slot: usize, buffer: T) -> u64 {
        let frame_id = self.next_frame_id;
        self.next_frame_id = self.next_frame_id.saturating_add(1);
        self.ready_for_ui.push_back((slot, frame_id, buffer));
        frame_id
    }

    /// UI 取出最新就绪帧进行采样，旧的未采样帧自动归还生产者避免积压。
    pub fn acquire_for_ui(&mut self) -> Option<(u64, &T)> {
        while self.ready_for_ui.len() > 1 {
            if let Some((slot, _, dropped)) = self.ready_for_ui.pop_front() {
                self.free_for_producer.push_back((slot, dropped));
            }
        }
        if let Some(next) = self.ready_for_ui.pop_front()
            && let Some((old_slot, _, old_buf)) = self.in_flight_ui.replace(next)
        {
            self.free_for_producer.push_back((old_slot, old_buf));
        }
        self.in_flight_ui.as_ref().map(|(_, id, buf)| (*id, buf))
    }

    /// 当前正在被 UI 采样的槽位索引（用于断言不与生产者写入槽重叠）。
    #[must_use]
    pub fn in_flight_slot(&self) -> Option<usize> {
        self.in_flight_ui.as_ref().map(|(slot, _, _)| *slot)
    }

    /// UI 帧提交完成后显式归还当前采样槽。
    pub fn release_from_ui(&mut self) {
        if let Some((slot, _, buf)) = self.in_flight_ui.take() {
            self.free_for_producer.push_back((slot, buf));
        }
    }
}

/// 每个外部帧源实现的 UI 线程获取接口（见 §3.8.5）。
#[cfg(feature = "gpu")]
pub trait ExternalFrameSource {
    /// 返回 `None` 表示本帧无新帧（上层复用上一帧纹理）。
    fn acquire(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> Option<wgpu::Texture>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_upload_aligns_rows_to_256_bytes_without_corrupting_pixels() {
        assert_eq!(aligned_bytes_per_row(10, 4), 256);
        assert_eq!(aligned_bytes_per_row(64, 4), 256);
        assert_eq!(aligned_bytes_per_row(65, 4), 512);

        let src = vec![0xABu8; 10 * 3 * 4];
        let packed = pack_rows_aligned(&src, 10, 3, 4);
        assert!(packed.is_some());
        if let Some((bytes, pitch)) = packed {
            assert_eq!(pitch, 256);
            assert_eq!(bytes.len(), 256 * 3);
            assert_eq!(&bytes[0..40], &src[0..40]);
            assert_eq!(bytes[40], 0);
            assert_eq!(&bytes[256..296], &src[40..80]);
            assert_eq!(&bytes[512..552], &src[80..120]);
        }
    }

    #[test]
    fn nv12_bt709_conversion_matches_neutral_white_black_and_gray() {
        let white = nv12_pixel_to_rgba(235, 128, 128, YuvMatrix::Bt709, YuvRange::Limited);
        assert_eq!(white, [255, 255, 255, 255]);
        let black = nv12_pixel_to_rgba(16, 128, 128, YuvMatrix::Bt709, YuvRange::Limited);
        assert_eq!(black, [0, 0, 0, 255]);
        let gray = nv12_pixel_to_rgba(128, 128, 128, YuvMatrix::Bt709, YuvRange::Full);
        assert_eq!(gray, [128, 128, 128, 255]);
    }

    #[test]
    fn triple_buffered_ring_prevents_overwriting_in_flight_ui_slot() {
        let mut ring = ExternalFrameRing::new(vec!["slot0", "slot1", "slot2"]);
        let Some((s0, b0)) = ring.checkout_for_producer() else {
            return;
        };
        ring.publish_from_producer(s0, b0);
        let ui_frame = ring.acquire_for_ui();
        assert_eq!(ui_frame, Some((1, &"slot0")));
        let in_flight = ring.in_flight_slot();
        assert_eq!(in_flight, Some(0));

        // 生产者继续取槽：绝不能拿到正在被 UI 采样的 slot 0。
        let next = ring.checkout_for_producer();
        assert!(next.is_some_and(|(slot, _)| Some(slot) != in_flight));
        if let Some((s1, b1)) = next {
            ring.publish_from_producer(s1, b1);
        }
        ring.release_from_ui();
        assert_eq!(ring.in_flight_slot(), None);
    }
}
