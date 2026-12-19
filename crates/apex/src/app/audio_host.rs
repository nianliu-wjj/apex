//! 应用层音频混音与可注入设备输出宿主（打通 `apex-audio` 至应用主链路，P1-3）。

use apex::audio::{
    AudioDevice, AudioError, AudioFormat, DeviceState, Mixer, NullDevice, SampleFormat, Voice,
    parse_wave,
};

/// 应用层音频播放宿主：统一封装 [`Mixer`] 与可替换 [`AudioDevice`]（无原生设备时明确降级至 [`NullDevice`]）。
pub struct AudioPlaybackHost {
    format: AudioFormat,
    mixer: Mixer,
    device: Box<dyn AudioDevice>,
    degraded_to_null: bool,
}

impl AudioPlaybackHost {
    /// 使用确定性 [`NullDevice`]（48 kHz 立体声 F32）初始化音频宿主（适合无头与降级环境）。
    ///
    /// # Errors
    /// 当音频格式无效或设备打开失败时返回 [`AudioError`]。
    pub fn headless() -> Result<Self, AudioError> {
        let format = AudioFormat::new(48_000, 2, SampleFormat::F32)?;
        let mut device = NullDevice::new(format);
        device.open()?;
        Ok(Self {
            format,
            mixer: Mixer::new(format),
            device: Box::new(device),
            degraded_to_null: true,
        })
    }

    /// 注入外部平台音频输出设备（WASAPI / CoreAudio / ALSA 白名单适配器）。
    ///
    /// # Errors
    /// 当设备打开失败时返回 [`AudioError`]。
    pub fn with_device(
        format: AudioFormat,
        mut device: Box<dyn AudioDevice>,
    ) -> Result<Self, AudioError> {
        device.open()?;
        Ok(Self {
            format,
            mixer: Mixer::new(format),
            device,
            degraded_to_null: false,
        })
    }

    /// 当前是否处于无原生设备的降级 [`NullDevice`] 模式。
    #[must_use]
    pub const fn is_degraded(&self) -> bool {
        self.degraded_to_null
    }

    /// 当前设备状态。
    #[must_use]
    pub fn device_state(&self) -> DeviceState {
        self.device.state()
    }

    /// 音频输出格式。
    #[must_use]
    pub const fn format(&self) -> AudioFormat {
        self.format
    }

    /// 解析 RIFF/WAVE 字节并入队到混音器播放。
    ///
    /// # Errors
    /// WAVE 格式损坏或声道数无效时返回 [`AudioError`]。
    pub fn enqueue_wave(&mut self, wav_bytes: &[u8]) -> Result<(), AudioError> {
        let wave = parse_wave(wav_bytes)?;
        let voice = Voice::new(wave.samples().to_vec(), wave.format().channels())?;
        self.mixer.add(voice);
        Ok(())
    }

    /// 向混音器直接推入一段 PCM F32 样本。
    ///
    /// # Errors
    /// 声道数或样本长度非法时返回 [`AudioError`]。
    pub fn enqueue_pcm(&mut self, samples: Vec<f32>, channels: u16) -> Result<(), AudioError> {
        let voice = Voice::new(samples, channels)?;
        self.mixer.add(voice);
        Ok(())
    }

    /// 混音并向输出设备写入 `frames` 帧，返回实际写入的采样点数。
    ///
    /// # Errors
    /// 输出设备写入失败时返回 [`AudioError`]。
    pub fn pump_frames(&mut self, frames: usize) -> Result<usize, AudioError> {
        let block = self.mixer.mix(frames);
        self.device.write(&block)?;
        Ok(block.len())
    }
}
