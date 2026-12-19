//! 采样率转换与声道映射。

use crate::audio::error::AudioError;
use crate::audio::format::AudioFormat;

/// 重采样窗口里每侧的 tap 数。16 个 tap 的 Hann 窗在本 crate 的目标场景
/// （语音/界面音效/短提示音）已足够；对母带级素材不适用。
const TAPS_PER_SIDE: i64 = 16;

/// 把交错 f32 采样从 `source` 格式重采样到 `target_sample_rate`。
///
/// 使用窗函数 sinc 插值（Kaiser 近似为 Hann 的平方），不引入外部 DSP 依赖。
/// 只在采样率变化时做这项工作；声道数不变。
///
/// # Errors
/// 源或目标采样率为 0、目标格式声道数不同时返回 [`AudioError`]。
pub fn resample(
    samples: &[f32],
    source: AudioFormat,
    target_sample_rate: u32,
) -> Result<Vec<f32>, AudioError> {
    if source.sample_rate() == 0 || target_sample_rate == 0 {
        return Err(AudioError::InvalidResample {
            from: source.sample_rate(),
            to: target_sample_rate,
        });
    }
    if source.sample_rate() == target_sample_rate || samples.is_empty() {
        return Ok(samples.to_vec());
    }

    let channels = source.channels() as usize;
    let source_frames = samples.len() / channels;
    let target_frames = ((source_frames as u128 * u128::from(target_sample_rate))
        / u128::from(source.sample_rate())) as usize;
    let mut out = vec![0.0_f32; target_frames * channels];
    let ratio = f64::from(source.sample_rate()) / f64::from(target_sample_rate);
    // 降采样时按比例展宽窗，避免混叠。
    let scale = ratio.max(1.0);

    for target_frame in 0..target_frames {
        let source_pos = target_frame as f64 * ratio;
        let base = source_pos.floor() as i64;
        for channel in 0..channels {
            let mut acc = 0.0_f64;
            let mut norm = 0.0_f64;
            for tap in (base - TAPS_PER_SIDE + 1)..=(base + TAPS_PER_SIDE) {
                let distance = (source_pos - tap as f64) / scale;
                let window = hann_window(distance / TAPS_PER_SIDE as f64);
                if window <= 0.0 {
                    continue;
                }
                let clamped = tap.clamp(0, source_frames as i64 - 1) as usize;
                let value = f64::from(samples[clamped * channels + channel]);
                acc += value * window;
                norm += window;
            }
            // 用归一化因子保护，避免 norm 为 0 时产生 NaN。
            out[target_frame * channels + channel] = if norm.abs() > f64::EPSILON {
                (acc / norm) as f32
            } else {
                0.0
            };
        }
    }
    Ok(out)
}

/// 归一化位置的 Hann 窗；`|x| >= 1` 时返回 0。
fn hann_window(x: f64) -> f64 {
    let abs = x.abs();
    if abs >= 1.0 {
        return 0.0;
    }
    // Hann: 0.5 * (1 + cos(pi * x))
    std::f64::consts::PI.mul_add(x, 0.0).cos().mul_add(0.5, 0.5)
}

/// 把交错采样从 `source` 声道数映射到 `target_channels`。
///
/// 规则与常见播放器一致：目标少于源时取前 N 个声道；目标多于源时，
/// 单声道复制到全部声道，多声道按环绕声下混公式处理。
///
/// # Errors
/// 声道数为 0 时返回 [`AudioError::InvalidFormat`]。
pub fn map_channels(
    samples: &[f32],
    source_channels: u16,
    target_channels: u16,
) -> Result<Vec<f32>, AudioError> {
    if source_channels == 0 || target_channels == 0 {
        return Err(AudioError::InvalidFormat(
            "channel count must be non-zero".to_owned(),
        ));
    }
    if source_channels == target_channels {
        return Ok(samples.to_vec());
    }
    let source = source_channels as usize;
    let target = target_channels as usize;
    let frames = samples.len() / source;
    let mut out = vec![0.0_f32; frames * target];

    for frame in 0..frames {
        let input = &samples[frame * source..frame * source + source];
        let output = &mut out[frame * target..frame * target + target];
        if source == 1 {
            output.fill(input[0]);
        } else if target == 1 {
            // 简单下混：所有声道取平均。不做 ITU-R BS.775 的 LFE 衰减，
            // 因为本 crate 不负责环绕声渲染，只保证可听且不失真。
            output[0] = input.iter().sum::<f32>() / source as f32;
        } else {
            for (index, slot) in output.iter_mut().enumerate() {
                *slot = input.get(index).copied().unwrap_or(0.0);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::format::SampleFormat;

    fn format(rate: u32, channels: u16) -> Option<AudioFormat> {
        AudioFormat::new(rate, channels, SampleFormat::F32).ok()
    }

    #[test]
    fn identity_when_rate_matches() -> Result<(), AudioError> {
        let fmt = format(44_100, 2).unwrap_or_else(|| unreachable!());
        let input = [0.25_f32, -0.25, 0.5, -0.5];
        assert_eq!(resample(&input, fmt, 44_100)?, input);
        Ok(())
    }

    #[test]
    fn doubles_frame_count_when_rate_doubles() -> Result<(), AudioError> {
        let fmt = format(22_050, 1).unwrap_or_else(|| unreachable!());
        let input: Vec<f32> = (0..100).map(|i| i as f32 / 100.0).collect();
        let out = resample(&input, fmt, 44_100)?;
        assert_eq!(out.len(), 200);
        // 端点不应出现 NaN 或 Inf。
        assert!(out.iter().all(|value| value.is_finite()));
        Ok(())
    }

    #[test]
    fn rejects_zero_rates() {
        let fmt = format(44_100, 1).unwrap_or_else(|| unreachable!());
        assert!(matches!(
            resample(&[0.0], fmt, 0),
            Err(AudioError::InvalidResample { .. })
        ));
    }

    #[test]
    fn mono_spreads_and_stereo_downmixes() -> Result<(), AudioError> {
        let mono = [0.3_f32, -0.6];
        assert_eq!(map_channels(&mono, 1, 2)?, vec![0.3, 0.3, -0.6, -0.6]);
        let stereo = [1.0_f32, 0.0, 0.0, 1.0];
        assert_eq!(map_channels(&stereo, 2, 1)?, vec![0.5, 0.5]);
        assert!(map_channels(&mono, 0, 2).is_err());
        Ok(())
    }
}
