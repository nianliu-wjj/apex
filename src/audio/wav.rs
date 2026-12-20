//! RIFF/WAVE 容器解析与 PCM 解码。
//!
//! 只处理 `RIFF....WAVE` 容器中的 `fmt `、`data`、`LIST/INFO` 块。WAV 是唯一无需外部
//! 编码库就能完整实现的常见容器，因此它是本 crate 的基线格式；压缩编码
//! （ADPCM、MP3-in-WAV、Vorbis/FLAC/AAC/MP4）显式返回
//! [`AudioError::UnsupportedCodec`](crate::audio::AudioError::UnsupportedCodec)。
//!
//! 参考 MyGo `audio/audio.go` 与 Viva `audio/audio.go` 的容器支持面；两者都依赖
//! 平台解码器，本 crate 选择「先把自己能保证正确的部分做完」，不假装支持未实现的编码。

use crate::audio::error::AudioError;
use crate::audio::format::{AudioFormat, SampleFormat};

/// WAVE 格式标签：整数 PCM。
const WAVE_FORMAT_PCM: u16 = 0x0001;
/// WAVE 格式标签：IEEE 浮点。
const WAVE_FORMAT_IEEE_FLOAT: u16 = 0x0003;
/// WAVE 格式标签：WAVE_FORMAT_EXTENSIBLE，需要读子格式 GUID。
const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;

/// 解析出的 WAVE 文件。
#[derive(Debug, Clone, PartialEq)]
pub struct WaveFile {
    format: AudioFormat,
    /// 交错排列的 f32 采样，范围 -1.0..=1.0。
    samples: Vec<f32>,
    /// `LIST/INFO` 里 `INAM` 的值（标题）。
    title: Option<String>,
    /// `LIST/INFO` 里 `IART` 的值（作者）。
    artist: Option<String>,
}

impl WaveFile {
    /// 流格式。
    #[must_use]
    pub const fn format(&self) -> AudioFormat {
        self.format
    }

    /// 交错排列的 f32 采样。
    #[must_use]
    pub fn samples(&self) -> &[f32] {
        &self.samples
    }

    /// 总帧数（采样数除以声道数）。
    #[must_use]
    pub fn frames(&self) -> usize {
        self.samples.len() / self.format.channels() as usize
    }

    /// 时长（秒）。
    #[must_use]
    pub fn duration_secs(&self) -> f64 {
        self.frames() as f64 / f64::from(self.format.sample_rate())
    }

    /// 标题元数据。
    #[must_use]
    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    /// 作者元数据。
    #[must_use]
    pub fn artist(&self) -> Option<&str> {
        self.artist.as_deref()
    }

    /// 把采样重新打包成另一种采样格式的字节流（保持采样率与声道数）。
    ///
    /// # Errors
    /// 目标格式无对应编码器时返回 [`AudioError::UnsupportedCodec`]。
    pub fn encode_as(&self, sample_format: SampleFormat) -> Result<Vec<u8>, AudioError> {
        let mut out = Vec::with_capacity(self.samples.len() * sample_format.bytes_per_sample());
        match sample_format {
            SampleFormat::U8 => {
                for sample in &self.samples {
                    out.push(encode_u8(*sample));
                }
            }
            SampleFormat::I16 => {
                for sample in &self.samples {
                    out.extend_from_slice(&encode_i16(*sample).to_le_bytes());
                }
            }
            SampleFormat::I24 => {
                for sample in &self.samples {
                    out.extend_from_slice(&encode_i24(*sample));
                }
            }
            SampleFormat::I32 => {
                for sample in &self.samples {
                    out.extend_from_slice(&encode_i32(*sample).to_le_bytes());
                }
            }
            SampleFormat::F32 => {
                for sample in &self.samples {
                    out.extend_from_slice(&sample.to_le_bytes());
                }
            }
        }
        Ok(out)
    }
}

const fn encode_u8(sample: f32) -> u8 {
    let scaled = sample * 127.0 + 128.0;
    let clamped = if scaled < 0.0 {
        0.0
    } else if scaled > 255.0 {
        255.0
    } else {
        scaled
    };
    clamped as u8
}

const fn encode_i16(sample: f32) -> i16 {
    let scaled = sample * 32767.0;
    let clamped = if scaled < -32768.0 {
        -32768.0
    } else if scaled > 32767.0 {
        32767.0
    } else {
        scaled
    };
    clamped as i16
}

fn encode_i24(sample: f32) -> [u8; 3] {
    let scaled = (sample * 8_388_607.0).clamp(-8_388_608.0, 8_388_607.0) as i32;
    let bytes = scaled.to_le_bytes();
    [bytes[0], bytes[1], bytes[2]]
}

const fn encode_i32(sample: f32) -> i32 {
    let scaled = sample * 2_147_483_647.0;
    let clamped = if scaled < -2_147_483_648.0 {
        -2_147_483_648.0
    } else if scaled > 2_147_483_647.0 {
        2_147_483_647.0
    } else {
        scaled
    };
    clamped as i32
}

/// 把字节解码为交错 f32 采样。
fn decode_samples(data: &[u8], format: AudioFormat) -> Result<Vec<f32>, AudioError> {
    let sample_format = format.sample_format();
    let width = sample_format.bytes_per_sample();
    let frames = data.len() / (width * format.channels() as usize);
    let count = frames * format.channels() as usize;
    let mut samples = Vec::with_capacity(count);
    for index in 0..count {
        let offset = index * width;
        let window = &data[offset..offset + width];
        samples.push(match sample_format {
            SampleFormat::U8 => (f32::from(window[0]) - 128.0) / 128.0,
            SampleFormat::I16 => f32::from(i16::from_le_bytes([window[0], window[1]])) / 32768.0,
            SampleFormat::I24 => {
                let raw = i32::from_le_bytes([
                    window[0],
                    window[1],
                    window[2],
                    if window[2] & 0x80 == 0 { 0x00 } else { 0xFF },
                ]);
                raw as f32 / 8_388_608.0
            }
            SampleFormat::I32 => {
                i32::from_le_bytes([window[0], window[1], window[2], window[3]]) as f32
                    / 2_147_483_648.0
            }
            SampleFormat::F32 => f32::from_le_bytes([window[0], window[1], window[2], window[3]]),
        });
    }
    Ok(samples)
}

/// 读取小端 u16。
fn read_u16(data: &[u8], offset: usize) -> Result<u16, AudioError> {
    data.get(offset..offset + 2)
        .map(|window| u16::from_le_bytes([window[0], window[1]]))
        .ok_or(AudioError::Truncated { offset, needed: 2 })
}

/// 读取小端 u32。
fn read_u32(data: &[u8], offset: usize) -> Result<u32, AudioError> {
    data.get(offset..offset + 4)
        .map(|window| u32::from_le_bytes([window[0], window[1], window[2], window[3]]))
        .ok_or(AudioError::Truncated { offset, needed: 4 })
}

/// 解析一个 WAVE 文件。
///
/// # Errors
/// 容器头缺失、块长度越界、编码不支持或格式字段非法时返回对应 [`AudioError`]。
pub fn parse_wave(bytes: &[u8]) -> Result<WaveFile, AudioError> {
    if bytes.len() < 12 {
        return Err(AudioError::Truncated {
            offset: 0,
            needed: 12,
        });
    }
    if &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(AudioError::UnsupportedContainer(
            "expected RIFF/WAVE".to_owned(),
        ));
    }

    let mut cursor = 12;
    let mut format: Option<AudioFormat> = None;
    let mut data_range: Option<(usize, usize)> = None;
    let mut title = None;
    let mut artist = None;

    while cursor + 8 <= bytes.len() {
        let chunk_id = &bytes[cursor..cursor + 4];
        let chunk_len = read_u32(bytes, cursor + 4)? as usize;
        let body_start = cursor + 8;
        let body_end = body_start.checked_add(chunk_len).ok_or_else(|| {
            AudioError::Malformed("chunk length overflows address space".to_owned())
        })?;
        if body_end > bytes.len() {
            return Err(AudioError::Truncated {
                offset: body_start,
                needed: body_end - bytes.len(),
            });
        }
        match chunk_id {
            b"fmt " => {
                format = Some(parse_fmt_chunk(&bytes[body_start..body_end])?);
            }
            b"data" => {
                data_range = Some((body_start, body_end));
            }
            b"LIST" => {
                if let Some((sample_title, sample_artist)) =
                    parse_list_info(&bytes[body_start..body_end])
                {
                    title = sample_title.or(title);
                    artist = sample_artist.or(artist);
                }
            }
            _ => {}
        }
        // 块按偶数字节对齐：长度为奇数时有一个填充字节。
        cursor = body_end + (chunk_len & 1);
    }

    let format = format.ok_or_else(|| AudioError::Malformed("missing fmt chunk".to_owned()))?;
    let (data_start, data_end) =
        data_range.ok_or_else(|| AudioError::Malformed("missing data chunk".to_owned()))?;
    let samples = decode_samples(&bytes[data_start..data_end], format)?;
    Ok(WaveFile {
        format,
        samples,
        title,
        artist,
    })
}

/// 解析 `fmt ` 块。
fn parse_fmt_chunk(body: &[u8]) -> Result<AudioFormat, AudioError> {
    if body.len() < 16 {
        return Err(AudioError::Truncated {
            offset: 0,
            needed: 16 - body.len(),
        });
    }
    let mut tag = read_u16(body, 0)?;
    let channels = read_u16(body, 2)?;
    let sample_rate = read_u32(body, 4)?;
    let bits_per_sample = read_u16(body, 14)?;

    // WAVE_FORMAT_EXTENSIBLE 的真实格式在子格式 GUID 的前两个字节。
    if tag == WAVE_FORMAT_EXTENSIBLE {
        if body.len() < 40 {
            return Err(AudioError::Truncated {
                offset: 0,
                needed: 40 - body.len(),
            });
        }
        tag = read_u16(body, 24)?;
    }

    let sample_format = match (tag, bits_per_sample) {
        (WAVE_FORMAT_PCM, 8) => SampleFormat::U8,
        (WAVE_FORMAT_PCM, 16) => SampleFormat::I16,
        (WAVE_FORMAT_PCM, 24) => SampleFormat::I24,
        (WAVE_FORMAT_PCM, 32) => SampleFormat::I32,
        (WAVE_FORMAT_IEEE_FLOAT, 32) => SampleFormat::F32,
        (WAVE_FORMAT_PCM | WAVE_FORMAT_IEEE_FLOAT, bits) => {
            return Err(AudioError::UnsupportedCodec(format!(
                "{bits}-bit PCM/float is not supported"
            )));
        }
        (other, _) => {
            return Err(AudioError::UnsupportedCodec(format!(
                "WAVE format tag 0x{other:04X}"
            )));
        }
    };
    AudioFormat::new(sample_rate, channels, sample_format)
}

/// 解析 `LIST/INFO` 块，返回 (标题, 作者)。
fn parse_list_info(body: &[u8]) -> Option<(Option<String>, Option<String>)> {
    if body.len() < 4 || &body[0..4] != b"INFO" {
        return None;
    }
    let mut title = None;
    let mut artist = None;
    let mut cursor = 4;
    while cursor + 8 <= body.len() {
        let id = &body[cursor..cursor + 4];
        let len = u32::from_le_bytes([
            body[cursor + 4],
            body[cursor + 5],
            body[cursor + 6],
            body[cursor + 7],
        ]) as usize;
        let start = cursor + 8;
        let end = start.checked_add(len)?;
        if end > body.len() {
            return None;
        }
        // INFO 文本是 NUL 结尾的，去掉尾部零字节。
        let text = String::from_utf8_lossy(&body[start..end])
            .trim_end_matches('\0')
            .to_owned();
        match id {
            b"INAM" => title = Some(text),
            b"IART" => artist = Some(text),
            _ => {}
        }
        cursor = end + (len & 1);
    }
    Some((title, artist))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 构造一个最小的 16-bit PCM WAVE 文件。
    fn build_wave(
        samples: &[i16],
        channels: u16,
        sample_rate: u32,
        info: Option<(&str, &str)>,
    ) -> Vec<u8> {
        let data_len = samples.len() * 2;
        let mut out = Vec::new();
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(0_u32).to_le_bytes());
        out.extend_from_slice(b"WAVE");

        out.extend_from_slice(b"fmt ");
        out.extend_from_slice(&16_u32.to_le_bytes());
        out.extend_from_slice(&WAVE_FORMAT_PCM.to_le_bytes());
        out.extend_from_slice(&channels.to_le_bytes());
        out.extend_from_slice(&sample_rate.to_le_bytes());
        out.extend_from_slice(&(sample_rate * u32::from(channels) * 2).to_le_bytes());
        out.extend_from_slice(&(channels * 2).to_le_bytes());
        out.extend_from_slice(&16_u16.to_le_bytes());

        out.extend_from_slice(b"data");
        out.extend_from_slice(&(data_len as u32).to_le_bytes());
        for sample in samples {
            out.extend_from_slice(&sample.to_le_bytes());
        }

        if let Some((title, artist)) = info {
            let mut list = Vec::new();
            list.extend_from_slice(b"INFO");
            for (id, value) in [(b"INAM", title), (b"IART", artist)] {
                let bytes = value.as_bytes();
                list.extend_from_slice(id);
                list.extend_from_slice(&((bytes.len() + 1) as u32).to_le_bytes());
                list.extend_from_slice(bytes);
                list.push(0);
                if (bytes.len() + 1) % 2 == 1 {
                    list.push(0);
                }
            }
            out.extend_from_slice(b"LIST");
            out.extend_from_slice(&(list.len() as u32).to_le_bytes());
            out.extend_from_slice(&list);
        }

        let riff_len = (out.len() - 8) as u32;
        out[4..8].copy_from_slice(&riff_len.to_le_bytes());
        out
    }

    #[test]
    fn parses_sixteen_bit_pcm_and_metadata() -> Result<(), AudioError> {
        let wave = build_wave(
            &[0, 16384, -16384, 32767],
            2,
            44_100,
            Some(("Title", "Artist")),
        );
        let parsed = parse_wave(&wave)?;
        assert_eq!(parsed.format().channels(), 2);
        assert_eq!(parsed.format().sample_rate(), 44_100);
        assert_eq!(parsed.frames(), 2);
        assert_eq!(parsed.title(), Some("Title"));
        assert_eq!(parsed.artist(), Some("Artist"));
        assert!((parsed.samples()[0]).abs() < f32::EPSILON);
        assert!(parsed.samples()[1] > 0.49 && parsed.samples()[1] < 0.51);
        Ok(())
    }

    #[test]
    fn rejects_compressed_codecs_instead_of_guessing() {
        let mut wave = build_wave(&[0, 0], 1, 8_000, None);
        // 把 fmt tag 改成 ADPCM。
        wave[20..22].copy_from_slice(&0x0002_u16.to_le_bytes());
        let error = parse_wave(&wave);
        assert!(matches!(error, Err(AudioError::UnsupportedCodec(_))));
    }

    #[test]
    fn rejects_truncated_chunk_bodies() {
        let mut wave = build_wave(&[0, 0, 0, 0], 2, 22_050, None);
        wave.truncate(wave.len() - 3);
        let error = parse_wave(&wave);
        assert!(matches!(error, Err(AudioError::Truncated { .. })));
    }
}
