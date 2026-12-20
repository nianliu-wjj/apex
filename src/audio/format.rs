//! 采样格式与总线格式描述。

/// 单个采样的内存表示。
///
/// 解码器统一把输入转换为 [`SampleFormat::F32`] 供混音使用；保留原始格式是为了在
/// 直通（无混音）路径上避免一次转换。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SampleFormat {
    /// 无符号 8 位，中点 128。
    U8,
    /// 有符号 16 位小端。
    I16,
    /// 有符号 24 位小端，打包在 3 字节里。
    I24,
    /// 有符号 32 位小端。
    I32,
    /// IEEE 754 单精度小端。
    F32,
}

impl SampleFormat {
    /// 每个采样的字节数。
    #[must_use]
    pub const fn bytes_per_sample(self) -> usize {
        match self {
            Self::U8 => 1,
            Self::I16 => 2,
            Self::I24 => 3,
            Self::I32 | Self::F32 => 4,
        }
    }

    /// 该格式是否已经在 -1.0..=1.0 的浮点域。
    #[must_use]
    pub const fn is_float(self) -> bool {
        matches!(self, Self::F32)
    }
}

/// 一条音频流的格式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AudioFormat {
    sample_rate: u32,
    channels: u16,
    sample_format: SampleFormat,
}

impl AudioFormat {
    /// 构造音频格式并校验取值范围。
    ///
    /// # Errors
    /// 采样率为 0、超过 768 kHz，或声道数为 0、超过 32 时返回
    /// [`AudioError::InvalidFormat`](crate::audio::AudioError::InvalidFormat)。
    pub fn new(
        sample_rate: u32,
        channels: u16,
        sample_format: SampleFormat,
    ) -> Result<Self, crate::audio::AudioError> {
        if sample_rate == 0 || sample_rate > 768_000 {
            return Err(crate::audio::AudioError::InvalidFormat(format!(
                "sample rate {sample_rate} Hz outside 1..=768000"
            )));
        }
        if channels == 0 || channels > 32 {
            return Err(crate::audio::AudioError::InvalidFormat(format!(
                "channel count {channels} outside 1..=32"
            )));
        }
        Ok(Self {
            sample_rate,
            channels,
            sample_format,
        })
    }

    /// 每秒采样数。
    #[must_use]
    pub const fn sample_rate(self) -> u32 {
        self.sample_rate
    }

    /// 每帧声道数。
    #[must_use]
    pub const fn channels(self) -> u16 {
        self.channels
    }

    /// 源采样格式。
    #[must_use]
    pub const fn sample_format(self) -> SampleFormat {
        self.sample_format
    }

    /// 一个采样帧（全部声道）的字节数。
    #[must_use]
    pub const fn frame_bytes(self) -> usize {
        self.sample_format.bytes_per_sample() * self.channels as usize
    }

    /// 相同采样率与声道数、但换成浮点采样的格式。
    #[must_use]
    pub const fn as_float(self) -> Self {
        Self {
            sample_format: SampleFormat::F32,
            ..self
        }
    }

    /// 一段字节对应的帧数（向下取整）。
    #[must_use]
    pub const fn frames_in(self, byte_len: usize) -> usize {
        byte_len / self.frame_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_rejects_impossible_ranges() {
        assert!(AudioFormat::new(0, 2, SampleFormat::I16).is_err());
        assert!(AudioFormat::new(768_001, 2, SampleFormat::I16).is_err());
        assert!(AudioFormat::new(44_100, 0, SampleFormat::I16).is_err());
        assert!(AudioFormat::new(44_100, 33, SampleFormat::I16).is_err());
        assert!(AudioFormat::new(44_100, 2, SampleFormat::I16).is_ok());
    }

    #[test]
    fn frame_arithmetic_covers_packed_24_bit() {
        let fmt = AudioFormat::new(48_000, 6, SampleFormat::I24).ok();
        let fmt = match fmt {
            Some(value) => value,
            None => return,
        };
        assert_eq!(fmt.frame_bytes(), 18);
        assert_eq!(fmt.frames_in(35), 1);
        assert_eq!(fmt.frames_in(36), 2);
        assert_eq!(fmt.as_float().sample_format(), SampleFormat::F32);
        assert_eq!(fmt.as_float().frame_bytes(), 24);
    }
}
