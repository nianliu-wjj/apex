//! WAV 解析、重采样与重新编码的端到端回归。

use apex::audio::{AudioError, SampleFormat, parse_wave, resample};

/// 生成一个 16 位 PCM 的单声道 WAV（正弦波）。
fn sine_wave(frames: usize, sample_rate: u32) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(0_u32).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    out.extend_from_slice(&2_u16.to_le_bytes());
    out.extend_from_slice(&16_u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&((frames * 2) as u32).to_le_bytes());
    for frame in 0..frames {
        let phase = (frame as f64 / 20.0).sin();
        let sample = (phase * 16_000.0) as i16;
        out.extend_from_slice(&sample.to_le_bytes());
    }
    let riff_len = (out.len() - 8) as u32;
    out[4..8].copy_from_slice(&riff_len.to_le_bytes());
    out
}

#[test]
fn sine_wave_survives_parse_resample_encode() -> Result<(), AudioError> {
    let bytes = sine_wave(1000, 22_050);
    let wave = parse_wave(&bytes)?;
    assert_eq!(wave.frames(), 1000);
    assert_eq!(wave.format().sample_rate(), 22_050);

    let doubled = resample(wave.samples(), wave.format(), 44_100)?;
    assert_eq!(doubled.len(), 2000);
    assert!(doubled.iter().all(|value| value.is_finite()));

    let encoded = wave.encode_as(SampleFormat::I16)?;
    assert_eq!(encoded.len(), 2000);
    // 重新解析编码结果应得到同样的帧数。
    let mut rebuilt = bytes.clone();
    let data_offset = rebuilt
        .windows(4)
        .position(|window| window == b"data")
        .map(|index| index + 8);
    if let Some(offset) = data_offset {
        rebuilt.truncate(offset);
        rebuilt.extend_from_slice(&encoded);
        let riff_len = (rebuilt.len() - 8) as u32;
        rebuilt[4..8].copy_from_slice(&riff_len.to_le_bytes());
        let reparsed = parse_wave(&rebuilt)?;
        assert_eq!(reparsed.frames(), wave.frames());
    }
    Ok(())
}

#[test]
fn float32_encoding_round_trips_bit_exactly() -> Result<(), AudioError> {
    let wave = parse_wave(&sine_wave(100, 8_000))?;
    let encoded = wave.encode_as(SampleFormat::F32)?;
    assert_eq!(encoded.len(), 400);
    let mut decoded = Vec::with_capacity(100);
    for chunk in encoded.chunks_exact(4) {
        decoded.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
    }
    assert_eq!(decoded, wave.samples());
    Ok(())
}
