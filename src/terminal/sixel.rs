//! 完整 Sixel 像素流与调色板 RGBA8 解码器（见 `docs/MISSING-FEATURES-REQUIREMENTS.md` §5.5 `REQ-PRO-003`）。
//!
//! 解析 DCS Sixel 序列：
//! - `#<idx>;2;<r>;<g>;<b>`（RGB 0..=100 百分比调色板定义）与 `#<idx>` 选色；
//! - `!<count><ch>` RLE 游程重复压缩；
//! - `$`（图形回车，回到当前 6 行带最左端）与 `-`（图形换行，Y 下移 6 像素）；
//! - 6-bit 像素列（字符值 `0x3F..=0x7E` 减 `0x3F`）；
//! - 严格像素尺寸与内存预算上限（单图 ≤ 2048×2048），超限安全拒绝。

use std::collections::HashMap;

/// 单张 Sixel 解码图像单轴最大像素限制（防 OOM 恶意 DCS 炸弹）。
pub const MAX_SIXEL_DIMENSION: u32 = 2048;

/// 已解码的 RGBA8 Sixel 图像。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedSixel {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl DecodedSixel {
    /// 图像像素宽度。
    #[must_use]
    pub const fn width(&self) -> u32 {
        self.width
    }

    /// 图像像素高度。
    #[must_use]
    pub const fn height(&self) -> u32 {
        self.height
    }

    /// 行主序紧密 RGBA8 字节（长度 = `width * height * 4`）。
    #[must_use]
    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }
}

/// 解码一段 Sixel 数据体（可含或不含 `ESC P ... q` 前缀与 `ESC \` 结束符）。
///
/// 遇非法超限尺寸返回 `Err`。
pub fn decode_sixel_rgba(raw: &str) -> Result<DecodedSixel, &'static str> {
    // 跳过可选 DCS 头（直到第一个 `q` 之后）并剥离末尾 ST (`\x1b\\`)。
    let body = raw
        .find('q')
        .map_or(raw, |idx| &raw[idx + 1..])
        .trim_end_matches("\x1b\\");

    let mut palette: HashMap<u16, [u8; 4]> = HashMap::new();
    // 默认 0 号色透明背景，1 号色纯白。
    palette.insert(0, [0, 0, 0, 0]);
    palette.insert(1, [255, 255, 255, 255]);
    let mut active_color: [u8; 4] = [255, 255, 255, 255];

    let mut x = 0u32;
    let mut y_band = 0u32;
    let mut max_w = 0u32;
    let mut max_h = 0u32;
    let mut pixels: HashMap<(u32, u32), [u8; 4]> = HashMap::new();

    let bytes = body.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        match b {
            b'$' => {
                x = 0;
                i += 1;
            }
            b'-' => {
                x = 0;
                y_band = y_band.saturating_add(6);
                if y_band >= MAX_SIXEL_DIMENSION {
                    return Err("sixel height exceeds 2048px safety limit");
                }
                i += 1;
            }
            b'"' => {
                // 跳过光栅属性头 `"Pan;Pad;Ph;Pv`
                i += 1;
                while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b';') {
                    i += 1;
                }
            }
            b'#' => {
                i += 1;
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b';') {
                    i += 1;
                }
                let nums: Vec<u16> = body[start..i]
                    .split(';')
                    .filter_map(|s| s.parse::<u16>().ok())
                    .collect();
                if let Some(&idx) = nums.first() {
                    if nums.len() >= 5 && nums[1] == 2 {
                        let r = ((u32::from(nums[2].min(100)) * 255) / 100) as u8;
                        let g = ((u32::from(nums[3].min(100)) * 255) / 100) as u8;
                        let bl = ((u32::from(nums[4].min(100)) * 255) / 100) as u8;
                        let color = [r, g, bl, 255];
                        palette.insert(idx, color);
                        active_color = color;
                    } else if let Some(&c) = palette.get(&idx) {
                        active_color = c;
                    }
                }
            }
            b'!' => {
                // RLE 游程：`!<count><sixel_char>`
                i += 1;
                let start = i;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                let repeat = body[start..i]
                    .parse::<u32>()
                    .unwrap_or(1)
                    .min(MAX_SIXEL_DIMENSION);
                if i < bytes.len() && (0x3F..=0x7E).contains(&bytes[i]) {
                    let mask = bytes[i] - 0x3F;
                    for _ in 0..repeat {
                        if x >= MAX_SIXEL_DIMENSION {
                            return Err("sixel width exceeds 2048px safety limit");
                        }
                        plot_sixel_column(
                            x,
                            y_band,
                            mask,
                            active_color,
                            &mut pixels,
                            &mut max_w,
                            &mut max_h,
                        );
                        x += 1;
                    }
                    i += 1;
                }
            }
            0x3F..=0x7E => {
                if x >= MAX_SIXEL_DIMENSION {
                    return Err("sixel width exceeds 2048px safety limit");
                }
                let mask = b - 0x3F;
                plot_sixel_column(
                    x,
                    y_band,
                    mask,
                    active_color,
                    &mut pixels,
                    &mut max_w,
                    &mut max_h,
                );
                x += 1;
                i += 1;
            }
            _ => {
                i += 1;
            }
        }
    }

    if max_w == 0 || max_h == 0 {
        return Ok(DecodedSixel {
            width: 0,
            height: 0,
            rgba: Vec::new(),
        });
    }
    let mut rgba = vec![0u8; (max_w as usize) * (max_h as usize) * 4];
    for ((px, py), c) in pixels {
        let off = ((py as usize) * (max_w as usize) + (px as usize)) * 4;
        if off + 4 <= rgba.len() {
            rgba[off..off + 4].copy_from_slice(&c);
        }
    }
    Ok(DecodedSixel {
        width: max_w,
        height: max_h,
        rgba,
    })
}

fn plot_sixel_column(
    x: u32,
    y_band: u32,
    mask: u8,
    color: [u8; 4],
    pixels: &mut HashMap<(u32, u32), [u8; 4]>,
    max_w: &mut u32,
    max_h: &mut u32,
) {
    *max_w = (*max_w).max(x + 1);
    *max_h = (*max_h).max(y_band + 6);
    for bit in 0..6u32 {
        if (mask & (1 << bit)) != 0 {
            pixels.insert((x, y_band + bit), color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_palette_rle_and_bands_into_rgba_bitmap() -> Result<(), &'static str> {
        // 定义红色 #2;2;100;0;0，重复 4 列全亮（~ = 0x7E => mask 0x3F = 6 像素全亮）
        let seq = "\x1bPq#2;2;100;0;0!4~-!2?\x1b\\";
        let img = decode_sixel_rgba(seq)?;
        assert_eq!(img.width, 4);
        assert_eq!(img.height, 12);
        // (0,0) 像素为纯红不透明
        assert_eq!(&img.rgba[0..4], &[255, 0, 0, 255]);
        // 第二带全暗（? => mask 0），像素透明
        let row6 = (6 * 4) * 4;
        assert_eq!(&img.rgba[row6..row6 + 4], &[0, 0, 0, 0]);
        Ok(())
    }
}
