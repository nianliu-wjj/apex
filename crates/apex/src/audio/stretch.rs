//! WSOLA（Waveform Similarity Overlap-Add）时间拉伸。
//!
//! 变速不变调的关键是不做采样率转换，而是在时域上寻找最相似的拼接点后重叠相加。
//! 步骤（参考 Zölzer《DAFX》第 5 章与 MyGo `audio/audio.go` 的 `WSOLA` 用法）：
//!
//! 1. 按 `hop_out = frame_len * speed` 在输出时间轴上推进；
//! 2. 对每个输出帧，在输入时间轴的搜索窗内找与上一帧尾部最相关的偏移；
//! 3. 用 Hann 窗把该帧重叠相加到输出。
//!
//! 本实现面向单声道或交错多声道；相关度按声道求和。

use crate::audio::error::AudioError;

/// 默认帧长（采样数）。30 ms @ 44.1 kHz ≈ 1323，取 2 的幂便于窗函数缓存。
const DEFAULT_FRAME_LEN: usize = 1024;

/// WSOLA 配置。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WsolaConfig {
    frame_len: usize,
    search_radius: usize,
}

impl WsolaConfig {
    /// 用给定帧长构造；帧长会被夹到 `[64, 4096]`。
    #[must_use]
    pub fn new(frame_len: usize) -> Self {
        let frame_len = frame_len.clamp(64, 4096);
        Self {
            frame_len,
            search_radius: frame_len / 4,
        }
    }

    /// 帧长（采样数）。
    #[must_use]
    pub const fn frame_len(self) -> usize {
        self.frame_len
    }

    /// 相似度搜索半径（采样数）。
    #[must_use]
    pub const fn search_radius(self) -> usize {
        self.search_radius
    }
}

impl Default for WsolaConfig {
    fn default() -> Self {
        Self::new(DEFAULT_FRAME_LEN)
    }
}

/// 通道数大于该值时拒绝拉伸：相关度计算是 O(channels × frame × radius)，
/// 多声道下代价过高，而界面/语音素材通常是单声道或立体声。
const MAX_CHANNELS: usize = 8;

/// 按 `speed` 拉伸交错采样。
///
/// `speed > 1.0` 表示更快（输出更短），`speed < 1.0` 表示更慢（输出更长）。
/// 音高保持不变。
///
/// # Errors
/// `speed` 非有限、非正，声道数超限，或输入长度不是声道数的整数倍时返回
/// [`AudioError::InvalidStretch`]。
pub fn time_stretch(
    samples: &[f32],
    channels: u16,
    speed: f32,
    config: WsolaConfig,
) -> Result<Vec<f32>, AudioError> {
    if !speed.is_finite() || speed <= 0.0 {
        return Err(AudioError::InvalidStretch(format!(
            "speed {speed} must be positive and finite"
        )));
    }
    let channels = channels as usize;
    if channels == 0 || channels > MAX_CHANNELS {
        return Err(AudioError::InvalidStretch(format!(
            "channel count {channels} outside 1..={MAX_CHANNELS}"
        )));
    }
    if !samples.len().is_multiple_of(channels) {
        return Err(AudioError::InvalidStretch(format!(
            "{} samples is not a multiple of {channels} channels",
            samples.len()
        )));
    }
    if samples.is_empty() {
        return Ok(Vec::new());
    }

    let input_frames = samples.len() / channels;
    let frame_len = config.frame_len();
    let radius = config.search_radius();
    let output_frames = ((input_frames as f64) / f64::from(speed)).round() as usize;
    let mut out = vec![0.0_f32; output_frames * channels];
    let window = hann_table(frame_len);

    let hop_out = ((frame_len as f32) * speed).round() as usize;
    let hop_out = hop_out.max(1).min(frame_len);
    let mut out_pos = 0usize;
    let mut last_tail = vec![0.0_f32; channels * frame_len / 2];
    let mut have_tail = false;

    while out_pos < output_frames {
        let ideal = ((out_pos as f64) * f64::from(speed)) as usize;
        let input_start = if have_tail {
            // 在 ideal 附近搜索与上一帧尾部最相似的起点。
            let low = ideal.saturating_sub(radius);
            let high = (ideal + radius).min(input_frames.saturating_sub(1));
            best_offset(
                samples,
                channels,
                &last_tail,
                low..=high.max(low),
                frame_len,
            )
        } else {
            ideal.min(input_frames.saturating_sub(1))
        };

        // 重叠相加。
        for frame in 0..frame_len {
            if out_pos + frame >= output_frames {
                break;
            }
            let input = input_start + frame;
            let weight = window[frame];
            for channel in 0..channels {
                let value = if input < input_frames {
                    samples[input * channels + channel]
                } else {
                    0.0
                };
                let slot = (out_pos + frame) * channels + channel;
                if have_tail && frame < last_tail.len() / channels {
                    // 前半帧与上一帧尾部交叉淡化。
                    let tail = last_tail[frame * channels + channel];
                    out[slot] = tail.mul_add(1.0 - weight, value * weight);
                } else {
                    out[slot] = weight.mul_add(value, out[slot]);
                }
            }
        }

        // 记录本帧后半段，供下一帧做相似度匹配。
        let tail_len = frame_len / 2;
        for frame in 0..tail_len {
            let input = (input_start + frame_len / 2 + frame).min(input_frames - 1);
            for channel in 0..channels {
                last_tail[frame * channels + channel] = samples[input * channels + channel];
            }
        }
        have_tail = true;
        out_pos += hop_out;
    }

    Ok(out)
}

/// 在 `range` 内找与 `reference` 最相关的起点。
fn best_offset(
    samples: &[f32],
    channels: usize,
    reference: &[f32],
    range: std::ops::RangeInclusive<usize>,
    frame_len: usize,
) -> usize {
    let reference_frames = reference.len() / channels;
    let mut best = *range.start();
    let mut best_score = f32::NEG_INFINITY;
    let input_frames = samples.len() / channels;
    for start in range {
        if start + reference_frames > input_frames {
            break;
        }
        let mut score = 0.0_f32;
        for frame in 0..reference_frames {
            for channel in 0..channels {
                score += samples[(start + frame) * channels + channel]
                    * reference[frame * channels + channel];
            }
        }
        // 归一化，避免长窗口因幅值大而系统性胜出。
        let energy = (reference_frames * channels).max(1) as f32;
        let score = score / energy;
        if score > best_score {
            best_score = score;
            best = start;
        }
    }
    let _ = frame_len;
    best
}

/// Hann 窗表，长度 `len`。
fn hann_table(len: usize) -> Vec<f32> {
    (0..len)
        .map(|index| {
            let x = std::f32::consts::TAU * index as f32 / len as f32;
            0.5 - 0.5 * x.cos()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faster_speed_shrinks_and_slower_grows() -> Result<(), AudioError> {
        let input: Vec<f32> = (0..4096).map(|i| (i as f32 * 0.01).sin()).collect();
        let fast = time_stretch(&input, 1, 2.0, WsolaConfig::default())?;
        let slow = time_stretch(&input, 1, 0.5, WsolaConfig::default())?;
        assert!(fast.len() < input.len());
        assert!(slow.len() > input.len());
        assert!(fast.iter().all(|value| value.is_finite()));
        assert!(slow.iter().all(|value| value.is_finite()));
        Ok(())
    }

    #[test]
    fn unity_speed_preserves_length() -> Result<(), AudioError> {
        let input: Vec<f32> = (0..2048).map(|i| (i as f32 * 0.05).sin()).collect();
        let out = time_stretch(&input, 1, 1.0, WsolaConfig::default())?;
        assert_eq!(out.len(), input.len());
        Ok(())
    }

    #[test]
    fn rejects_bad_parameters() {
        assert!(matches!(
            time_stretch(&[0.0], 1, 0.0, WsolaConfig::default()),
            Err(AudioError::InvalidStretch(_))
        ));
        assert!(matches!(
            time_stretch(&[0.0], 1, f32::NAN, WsolaConfig::default()),
            Err(AudioError::InvalidStretch(_))
        ));
        assert!(matches!(
            time_stretch(&[0.0, 1.0, 2.0], 2, 1.5, WsolaConfig::default()),
            Err(AudioError::InvalidStretch(_))
        ));
        assert!(matches!(
            time_stretch(&[0.0], 9, 1.5, WsolaConfig::default()),
            Err(AudioError::InvalidStretch(_))
        ));
    }
}
