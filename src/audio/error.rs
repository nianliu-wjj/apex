//! 音频层错误类型。

use thiserror::Error;

/// 音频解码、重采样或设备输出失败。
#[derive(Debug, Error, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum AudioError {
    /// 容器格式无法识别。
    #[error("unsupported audio container: {0}")]
    UnsupportedContainer(String),
    /// 容器内部使用了本 crate 未实现的编码。
    #[error("unsupported audio codec: {0}")]
    UnsupportedCodec(String),
    /// 文件在解析过程中被截断。
    #[error("truncated audio data at byte {offset} (need {needed} more)")]
    Truncated {
        /// 截断发生的字节偏移。
        offset: usize,
        /// 还需要的字节数。
        needed: usize,
    },
    /// RIFF/WAV 结构损坏。
    #[error("malformed audio data: {0}")]
    Malformed(String),
    /// 声道数或采样率越界。
    #[error("invalid audio format: {0}")]
    InvalidFormat(String),
    /// 采样率转换要求非法。
    #[error("cannot resample from {from} Hz to {to} Hz")]
    InvalidResample {
        /// 源采样率。
        from: u32,
        /// 目标采样率。
        to: u32,
    },
    /// 混音器声道数不匹配。
    #[error("mixer expects {expected} channels, voice provides {actual}")]
    ChannelMismatch {
        /// 混音器输出声道数。
        expected: u16,
        /// 声音源声道数。
        actual: u16,
    },
    /// WSOLA 参数越界。
    #[error("invalid time-stretch parameter: {0}")]
    InvalidStretch(String),
    /// 设备后端报告失败。
    #[error("audio device error: {0}")]
    Device(String),
}
