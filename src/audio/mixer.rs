//! 多路混音与音量/声像控制。

use crate::audio::error::AudioError;
use crate::audio::format::AudioFormat;

/// 一个混音声源。
#[derive(Debug, Clone)]
pub struct Voice {
    samples: Vec<f32>,
    channels: u16,
    position: usize,
    gain: f32,
    pan: f32,
    looped: bool,
    playing: bool,
}

impl Voice {
    /// 从交错 f32 采样创建声源。
    ///
    /// # Errors
    /// 声道数为 0 或采样长度不是声道数整数倍时返回 [`AudioError::ChannelMismatch`] /
    /// [`AudioError::InvalidFormat`]。
    pub fn new(samples: Vec<f32>, channels: u16) -> Result<Self, AudioError> {
        if channels == 0 {
            return Err(AudioError::InvalidFormat("voice needs channels".to_owned()));
        }
        if !samples.len().is_multiple_of(channels as usize) {
            return Err(AudioError::ChannelMismatch {
                expected: u16::MAX,
                actual: channels,
            });
        }
        Ok(Self {
            samples,
            channels,
            position: 0,
            gain: 1.0,
            pan: 0.0,
            looped: false,
            playing: true,
        })
    }

    /// 设置线性增益（会被夹到 `0.0..=4.0`）。
    #[must_use]
    pub fn with_gain(mut self, gain: f32) -> Self {
        self.gain = gain.clamp(0.0, 4.0);
        self
    }

    /// 设置声像（`-1.0` 全左，`0.0` 居中，`1.0` 全右；会被夹到该区间）。
    #[must_use]
    pub fn with_pan(mut self, pan: f32) -> Self {
        self.pan = pan.clamp(-1.0, 1.0);
        self
    }

    /// 是否循环播放。
    #[must_use]
    pub fn with_loop(mut self, looped: bool) -> Self {
        self.looped = looped;
        self
    }

    /// 暂停或恢复。
    pub fn set_playing(&mut self, playing: bool) {
        self.playing = playing;
    }

    /// 当前是否在播放。
    #[must_use]
    pub const fn is_playing(&self) -> bool {
        self.playing
    }

    /// 声源声道数。
    #[must_use]
    pub const fn channels(&self) -> u16 {
        self.channels
    }

    /// 是否已经播完（非循环且到达末尾）。
    #[must_use]
    pub fn finished(&self) -> bool {
        !self.looped && self.position >= self.samples.len() / self.channels as usize
    }

    /// 把当前状态下的一个采样帧混入 `out`（长度等于目标声道数）。
    ///
    /// 返回实际写入的帧数（0 或 1），调用方据此推进下一帧。
    fn mix_frame(&mut self, out: &mut [f32]) -> usize {
        let channels = self.channels as usize;
        let frames = self.samples.len() / channels;
        if !self.playing || frames == 0 {
            return 0;
        }
        if self.position >= frames {
            if self.looped {
                self.position = 0;
            } else {
                return 0;
            }
        }
        let base = self.position * channels;
        let target = out.len();

        // 声像用等功率法则，避免中间位置响度下降。
        let angle = (self.pan + 1.0) * std::f32::consts::FRAC_PI_4;
        let (left_gain, right_gain) = (angle.cos(), angle.sin());

        for (channel, slot) in out.iter_mut().enumerate() {
            let source = if channels == 1 {
                self.samples[base]
            } else {
                self.samples[base + channel.min(channels - 1)]
            };
            let pan_gain = if target >= 2 {
                match channel {
                    0 => left_gain * std::f32::consts::SQRT_2,
                    1 => right_gain * std::f32::consts::SQRT_2,
                    _ => 1.0,
                }
            } else {
                1.0
            };
            *slot += source * self.gain * pan_gain;
        }
        self.position += 1;
        1
    }
}

/// 混音器：把多个 [`Voice`] 求和到统一的输出格式。
#[derive(Debug, Clone)]
pub struct Mixer {
    format: AudioFormat,
    voices: Vec<Voice>,
}

impl Mixer {
    /// 用输出格式创建空混音器。
    #[must_use]
    pub const fn new(format: AudioFormat) -> Self {
        Self {
            format,
            voices: Vec::new(),
        }
    }

    /// 输出格式。
    #[must_use]
    pub const fn format(&self) -> AudioFormat {
        self.format
    }

    /// 添加一个声源。
    pub fn add(&mut self, voice: Voice) {
        self.voices.push(voice);
    }

    /// 当前声源数量。
    #[must_use]
    pub fn voice_count(&self) -> usize {
        self.voices.len()
    }

    /// 移除已播完的声源，返回移除数量。
    pub fn prune_finished(&mut self) -> usize {
        let before = self.voices.len();
        self.voices.retain(|voice| !voice.finished());
        before - self.voices.len()
    }

    /// 混音 `frames` 个采样帧，输出交错 f32。
    ///
    /// 输出长度是 `frames * format.channels()`；超出 `-1.0..=1.0` 的采样会被硬限幅。
    #[must_use]
    pub fn mix(&mut self, frames: usize) -> Vec<f32> {
        let channels = self.format.channels() as usize;
        let mut out = vec![0.0_f32; frames * channels];
        let mut scratch = vec![0.0_f32; channels];
        for frame in 0..frames {
            scratch.fill(0.0);
            for voice in &mut self.voices {
                voice.mix_frame(&mut scratch);
            }
            for (channel, sample) in scratch.iter().enumerate() {
                out[frame * channels + channel] = sample.clamp(-1.0, 1.0);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::format::SampleFormat;

    fn format(rate: u32, channels: u16) -> AudioFormat {
        AudioFormat::new(rate, channels, SampleFormat::F32).unwrap_or_else(|_| unreachable!())
    }

    #[test]
    fn two_voices_sum_and_clamp() -> Result<(), AudioError> {
        let mut mixer = Mixer::new(format(48_000, 2));
        mixer.add(Voice::new(vec![0.6, 0.6, 0.6, 0.6], 2)?);
        mixer.add(Voice::new(vec![0.6, 0.6, 0.6, 0.6], 2)?);
        let out = mixer.mix(2);
        assert_eq!(out.len(), 4);
        // 1.2 被限幅到 1.0。
        assert!(out.iter().all(|value| (*value - 1.0).abs() < f32::EPSILON));
        Ok(())
    }

    #[test]
    fn mono_voice_spreads_to_stereo() -> Result<(), AudioError> {
        let mut mixer = Mixer::new(format(48_000, 2));
        mixer.add(Voice::new(vec![0.5], 1)?);
        let out = mixer.mix(1);
        assert_eq!(out.len(), 2);
        assert!((out[0] - out[1]).abs() < f32::EPSILON);
        Ok(())
    }

    #[test]
    fn finishing_removes_voice() -> Result<(), AudioError> {
        let mut mixer = Mixer::new(format(48_000, 1));
        mixer.add(Voice::new(vec![1.0, 1.0], 1)?);
        let _ = mixer.mix(4);
        assert_eq!(mixer.prune_finished(), 1);
        assert_eq!(mixer.voice_count(), 0);
        Ok(())
    }

    #[test]
    fn looping_voice_never_finishes() -> Result<(), AudioError> {
        let mut mixer = Mixer::new(format(48_000, 1));
        mixer.add(Voice::new(vec![0.5, 0.5], 1)?.with_loop(true));
        let out = mixer.mix(5);
        assert_eq!(out.len(), 5);
        assert!(out.iter().all(|value| (*value - 0.5).abs() < f32::EPSILON));
        assert_eq!(mixer.prune_finished(), 0);
        Ok(())
    }
}
