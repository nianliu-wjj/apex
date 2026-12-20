//! 音频设备抽象：把混音结果送到平台后端。
//!
//! Apex 不实现音频内核（不打包 libvorbis/mpg123/FMOD），只定义**设备契约**与
//! 一个可在无音频硬件环境（CI、无头）里运行的 [`NullDevice`]。真实后端由平台 crate
//! 注入，契约与 MyGo `audio/audio.go`、Viva `audio/audio.go` 的 `Player`/`Device` 面一致：
//!
//! - 打开时协商目标 [`AudioFormat`]；
//! - 写入交错 f32 采样，后端负责重采样到硬件格式；
//! - 读取播放游标以支持进度与延迟补偿。

use crate::audio::error::AudioError;
use crate::audio::format::AudioFormat;

/// 设备状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceState {
    /// 已关闭。
    Closed,
    /// 已打开、可写入。
    Running,
    /// 已打开但暂停：写入会被接受并缓冲，不推进播放游标。
    Paused,
}

/// 音频输出设备。
pub trait AudioDevice {
    /// 设备名（用于诊断）。
    fn name(&self) -> &str;

    /// 设备协商的格式。
    fn format(&self) -> AudioFormat;

    /// 当前状态。
    fn state(&self) -> DeviceState;

    /// 打开设备。
    ///
    /// # Errors
    /// 后端无权访问设备或格式不受支持时返回 [`AudioError::Device`]。
    fn open(&mut self) -> Result<(), AudioError>;

    /// 写入交错 f32 采样；返回实际接受的采样数。
    ///
    /// # Errors
    /// 设备未打开或后端写入失败时返回 [`AudioError::Device`]。
    fn write(&mut self, samples: &[f32]) -> Result<usize, AudioError>;

    /// 已播放的采样帧数（用于进度与延迟补偿）。
    fn played_frames(&self) -> u64;

    /// 暂停或恢复。
    fn set_paused(&mut self, paused: bool) -> Result<(), AudioError>;

    /// 关闭设备。
    fn close(&mut self) -> Result<(), AudioError>;
}

/// 无输出的设备：接受全部写入并推进游标，供无头测试与 CI 使用。
///
/// 它的行为与真实设备在**接口层**一致，但不产生声音、不消耗实时时间。测试可以用来
/// 验证上层混音/调度逻辑，不构成音频硬件验收。
#[derive(Debug, Clone)]
pub struct NullDevice {
    name: String,
    format: AudioFormat,
    state: DeviceState,
    written_frames: u64,
    played_frames: u64,
}

impl NullDevice {
    /// 用给定格式创建。
    #[must_use]
    pub fn new(format: AudioFormat) -> Self {
        Self {
            name: "null".to_owned(),
            format,
            state: DeviceState::Closed,
            written_frames: 0,
            played_frames: 0,
        }
    }

    /// 已接受的采样帧数。
    #[must_use]
    pub const fn written_frames(&self) -> u64 {
        self.written_frames
    }

    /// 手动推进播放游标，模拟设备消费缓冲。
    pub fn advance_played(&mut self, frames: u64) {
        self.played_frames = self.played_frames.saturating_add(frames);
    }
}

impl AudioDevice for NullDevice {
    fn name(&self) -> &str {
        &self.name
    }

    fn format(&self) -> AudioFormat {
        self.format
    }

    fn state(&self) -> DeviceState {
        self.state
    }

    fn open(&mut self) -> Result<(), AudioError> {
        self.state = DeviceState::Running;
        Ok(())
    }

    fn write(&mut self, samples: &[f32]) -> Result<usize, AudioError> {
        if self.state == DeviceState::Closed {
            return Err(AudioError::Device("device is not open".to_owned()));
        }
        self.written_frames = self
            .written_frames
            .saturating_add(self.format.frames_in(samples.len() * 4) as u64);
        Ok(samples.len())
    }

    fn played_frames(&self) -> u64 {
        self.played_frames
    }

    fn set_paused(&mut self, paused: bool) -> Result<(), AudioError> {
        if self.state == DeviceState::Closed {
            return Err(AudioError::Device("device is not open".to_owned()));
        }
        self.state = if paused {
            DeviceState::Paused
        } else {
            DeviceState::Running
        };
        Ok(())
    }

    fn close(&mut self) -> Result<(), AudioError> {
        self.state = DeviceState::Closed;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::format::SampleFormat;

    fn format() -> AudioFormat {
        AudioFormat::new(48_000, 2, SampleFormat::F32).unwrap_or_else(|_| unreachable!())
    }

    #[test]
    fn write_before_open_is_rejected() {
        let mut device = NullDevice::new(format());
        assert!(device.write(&[0.0, 0.0]).is_err());
    }

    #[test]
    fn write_counts_frames_by_format() -> Result<(), AudioError> {
        let mut device = NullDevice::new(format());
        device.open()?;
        assert_eq!(device.write(&[0.0; 8])?, 8);
        assert_eq!(device.written_frames(), 4);
        device.advance_played(2);
        assert_eq!(device.played_frames(), 2);
        device.close()?;
        assert_eq!(device.state(), DeviceState::Closed);
        Ok(())
    }

    #[test]
    fn pause_keeps_writes_accepted() -> Result<(), AudioError> {
        let mut device = NullDevice::new(format());
        device.open()?;
        device.set_paused(true)?;
        assert_eq!(device.state(), DeviceState::Paused);
        assert_eq!(device.write(&[0.0; 4])?, 4);
        Ok(())
    }
}
