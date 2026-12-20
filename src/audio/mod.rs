//! 音频层：容器解析、重采样、WSOLA 时间拉伸、混音与设备契约。
//!
//! Apex 是原生渲染的 UI 框架，音频属于**参考框架的生态能力**（MyGo `audio/`、Viva
//! `audio/`），不属于渲染主线，因此单独成 crate、默认不进入工作台产物。
//!
//! # 能力范围
//!
//! | 能力 | 状态 | 说明 |
//! | --- | --- | --- |
//! | RIFF/WAVE 解析 | ✅ | PCM 8/16/24/32 位、IEEE float 32、`WAVE_FORMAT_EXTENSIBLE`、`LIST/INFO` 元数据 |
//! | 采样格式转换 | ✅ | U8/I16/I24/I32/F32 互转 |
//! | 采样率转换 | ✅ | 窗函数 sinc 插值，16 tap 每侧 |
//! | 声道映射 | ✅ | 单声道展开、多声道平均下混、前 N 声道截取 |
//! | WSOLA 时间拉伸 | ✅ | 变速不变调 |
//! | 多路混音 | ✅ | 等功率声像、硬限幅、循环与播放完成 |
//! | 设备契约 | ✅ | [`AudioDevice`] trait + 无头 [`NullDevice`] |
//!
//! # 明确不做
//!
//! - 不实现 Vorbis / MP3 / FLAC / AAC / MP4 解码。这些需要第三方编解码库；遇到时会
//!   返回 [`AudioError::UnsupportedCodec`]，不会静默产出噪声。
//! - 不打包真实音频后端（WASAPI / CoreAudio / ALSA）。设备由平台 crate 注入，
//!   本 crate 只给契约。
//!
//! # 示例
//!
//! ```no_run
//! use apex::audio::{AudioDevice, AudioFormat, Mixer, NullDevice, SampleFormat, Voice, parse_wave};
//!
//! let bytes = std::fs::read("click.wav")?;
//! let wave = parse_wave(&bytes)?;
//! let mut mixer = Mixer::new(wave.format().as_float());
//! mixer.add(Voice::new(wave.samples().to_vec(), wave.format().channels())?);
//!
//! let mut device = NullDevice::new(AudioFormat::new(48_000, 2, SampleFormat::F32)?);
//! device.open()?;
//! let block = mixer.mix(512);
//! device.write(&block)?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod device;
mod error;
mod format;
mod mixer;
mod resample;
mod stretch;
mod wav;

pub use device::{AudioDevice, DeviceState, NullDevice};
pub use error::AudioError;
pub use format::{AudioFormat, SampleFormat};
pub use mixer::{Mixer, Voice};
pub use resample::{map_channels, resample};
pub use stretch::{WsolaConfig, time_stretch};
pub use wav::{WaveFile, parse_wave};
