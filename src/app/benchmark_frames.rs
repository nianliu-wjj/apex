//! Opt-in aligned native submission samples; disk IO occurs only after whole60 recording ends.

use std::ffi::OsString;
use std::fs::OpenOptions;
use std::io::{self, BufWriter, Write};
use std::path::PathBuf;
use std::time::Duration;

use apex::runtime::{BenchmarkFrameSample, FrameStats, benchmark_frame_sample};

const CAPACITY: usize = 24_000;

#[derive(Default, Clone, Copy)]
struct Sample {
    sequence: usize,
    window_sequence: u64,
    elapsed: Duration,
    interval: Option<Duration>,
    render: Duration,
    prepare: Duration,
    present: Duration,
    sync: Duration,
    frame: Duration,
    paint_list: Duration,
    native_stages: Option<BenchmarkFrameSample>,
}

pub(super) struct BenchmarkFrames {
    path: PathBuf,
    samples: Vec<Sample>,
    discarded: usize,
}

pub(super) struct Metadata<'a> {
    pub(super) scenario: &'a str,
    pub(super) backend: &'a str,
    pub(super) effective_hz: u32,
    pub(super) elapsed: Duration,
    pub(super) observed_frames: usize,
}

impl BenchmarkFrames {
    pub(super) fn from_env() -> Option<Self> {
        std::env::var_os("APEX_BENCHMARK_FRAMES_CSV").map(Self::new)
    }

    fn new(path: OsString) -> Self {
        Self {
            path: path.into(),
            samples: Vec::with_capacity(CAPACITY),
            discarded: 0,
        }
    }

    pub(super) fn record(
        &mut self,
        sequence: usize,
        stats: FrameStats,
        elapsed: Duration,
        interval: Option<Duration>,
    ) {
        if self.samples.len() == self.samples.capacity() {
            self.discarded = self.discarded.saturating_add(1);
            return;
        }
        self.samples.push(Sample {
            sequence,
            window_sequence: stats.frames(),
            elapsed,
            interval,
            render: stats.last_render_time(),
            prepare: stats.prepare(),
            present: stats.present(),
            sync: stats.view_sync().total(),
            frame: stats.last_frame_time(),
            paint_list: stats.paint_list(),
            native_stages: benchmark_frame_sample(stats),
        });
    }

    fn complete(&self, metadata: &Metadata<'_>) -> bool {
        metadata.elapsed >= Duration::from_secs(60)
            && self.discarded == 0
            && self.samples.len() == metadata.observed_frames
            && !self.samples.is_empty()
            && self
                .samples
                .last()
                .is_some_and(|sample| sample.elapsed == metadata.elapsed)
            && self.samples.iter().enumerate().all(|(index, sample)| {
                sample.sequence == index + 1
                    && sample.window_sequence > 0
                    && if index == 0 {
                        sample.interval.is_none()
                    } else {
                        let previous = self.samples[index - 1];
                        previous.window_sequence.checked_add(1) == Some(sample.window_sequence)
                            && sample.elapsed.checked_sub(previous.elapsed).is_some_and(
                                |interval| {
                                    interval > Duration::ZERO && sample.interval == Some(interval)
                                },
                            )
                    }
            })
    }

    fn write_to(&self, writer: &mut impl Write, metadata: &Metadata<'_>) -> io::Result<()> {
        let complete = self.complete(metadata);
        writeln!(writer, "# schema=apex.benchmark.frames.v1")?;
        writeln!(
            writer,
            "# coverage={}",
            if complete {
                "whole60"
            } else {
                "incomplete_prefix"
            }
        )?;
        writeln!(writer, "# complete={complete}")?;
        writeln!(writer, "# scenario={}", metadata.scenario)?;
        writeln!(writer, "# backend={}", metadata.backend)?;
        writeln!(writer, "# effective_hz={}", metadata.effective_hz)?;
        writeln!(writer, "# seconds={}", metadata.elapsed.as_secs_f64())?;
        writeln!(writer, "# elapsed_ns={}", metadata.elapsed.as_nanos())?;
        writeln!(writer, "# observed_frames={}", metadata.observed_frames)?;
        writeln!(writer, "# retained_frames={}", self.samples.len())?;
        writeln!(writer, "# discarded_frames={}", self.discarded)?;
        writeln!(writer, "# first_interval=unavailable")?;
        writeln!(
            writer,
            "# missing=deadline,wake,physical_scanout,input_to_pixel,vsync,source_identity,binary_identity"
        )?;
        writeln!(
            writer,
            "# timestamp=UI-thread native presentation callback; not physical scanout"
        )?;
        writeln!(
            writer,
            "sequence,window_sequence,elapsed_ns,interval_ns,render_ns,prepare_ns,present_ns,sync_ns"
        )?;
        for sample in &self.samples {
            write!(
                writer,
                "{},{},{},",
                sample.sequence,
                sample.window_sequence,
                sample.elapsed.as_nanos()
            )?;
            if let Some(interval) = sample.interval {
                write!(writer, "{}", interval.as_nanos())?;
            }
            writeln!(
                writer,
                ",{},{},{},{}",
                sample.render.as_nanos(),
                sample.prepare.as_nanos(),
                sample.present.as_nanos(),
                sample.sync.as_nanos()
            )?;
        }
        Ok(())
    }

    fn write_stages_to(&self, writer: &mut impl Write, metadata: &Metadata<'_>) -> io::Result<()> {
        let complete = self.complete(metadata)
            && self
                .samples
                .iter()
                .all(|sample| sample.native_stages.is_some());
        writeln!(writer, "# schema=apex.benchmark.stages.v1")?;
        writeln!(
            writer,
            "# coverage={}",
            if complete {
                "whole60"
            } else {
                "incomplete_prefix"
            }
        )?;
        writeln!(writer, "# complete={complete}")?;
        writeln!(writer, "# scenario={}", metadata.scenario)?;
        writeln!(writer, "# backend={}", metadata.backend)?;
        writeln!(writer, "# effective_hz={}", metadata.effective_hz)?;
        writeln!(writer, "# seconds={}", metadata.elapsed.as_secs_f64())?;
        writeln!(writer, "# elapsed_ns={}", metadata.elapsed.as_nanos())?;
        writeln!(writer, "# observed_frames={}", metadata.observed_frames)?;
        writeln!(writer, "# retained_frames={}", self.samples.len())?;
        writeln!(writer, "# discarded_frames={}", self.discarded)?;
        writeln!(
            writer,
            "# source=real monotonic software boundaries and single-window pre-request/winit wait-wake/redraw observations"
        )?;
        writeln!(
            writer,
            "# missing=physical_scanout,input_to_pixel,immediate_native_requests,multi_window_scheduled_requests"
        )?;
        writeln!(
            writer,
            "sequence,window_sequence,elapsed_ns,frame_ns,paint_list_ns,native_sample_present,resize_ns,buffer_acquire_ns,damage_ns,raster_ns,deadline_to_request_ns,request_to_redraw_ns,wake_to_request_ns,wait_to_deadline_ns,wait_to_wake_ns"
        )?;
        for sample in &self.samples {
            write!(
                writer,
                "{},{},{},{},{},{}",
                sample.sequence,
                sample.window_sequence,
                sample.elapsed.as_nanos(),
                sample.frame.as_nanos(),
                sample.paint_list.as_nanos(),
                u8::from(sample.native_stages.is_some())
            )?;
            let parts = sample
                .native_stages
                .and_then(BenchmarkFrameSample::software_prepare_parts);
            let optional = [
                parts.map(|parts| parts[0]),
                parts.map(|parts| parts[1]),
                parts.map(|parts| parts[2]),
                parts.map(|parts| parts[3]),
                sample
                    .native_stages
                    .and_then(BenchmarkFrameSample::deadline_to_request),
                sample
                    .native_stages
                    .and_then(BenchmarkFrameSample::request_to_redraw),
                sample
                    .native_stages
                    .and_then(BenchmarkFrameSample::wake_to_request),
                sample
                    .native_stages
                    .and_then(BenchmarkFrameSample::wait_to_deadline),
                sample
                    .native_stages
                    .and_then(BenchmarkFrameSample::wait_to_wake),
            ];
            for value in optional {
                write!(writer, ",")?;
                if let Some(value) = value {
                    write!(writer, "{}", value.as_nanos())?;
                }
            }
            writeln!(writer)?;
        }
        Ok(())
    }

    pub(super) fn export(&self, metadata: Metadata<'_>) -> io::Result<()> {
        // A caller must choose a new output path; prior evidence is never overwritten.
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&self.path)?;
        let mut writer = BufWriter::new(file);
        self.write_to(&mut writer, &metadata)?;
        writer.flush()?;
        let stages = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(self.path.with_extension("stages.csv"))?;
        let mut stages = BufWriter::new(stages);
        self.write_stages_to(&mut stages, &metadata)?;
        stages.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn metadata(frames: usize) -> Metadata<'static> {
        Metadata {
            scenario: "Table",
            backend: "Software",
            effective_hz: 120,
            elapsed: Duration::from_secs(60),
            observed_frames: frames,
        }
    }

    fn fixture(capacity: usize) -> BenchmarkFrames {
        BenchmarkFrames {
            path: PathBuf::new(),
            samples: Vec::with_capacity(capacity),
            discarded: 0,
        }
    }

    #[test]
    fn first_interval_is_blank_and_later_rows_keep_exact_aligned_durations()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut frames = fixture(2);
        frames.samples.push(Sample {
            sequence: 1,
            window_sequence: 242,
            elapsed: Duration::from_nanos(100),
            interval: None,
            render: Duration::from_nanos(11),
            prepare: Duration::from_nanos(12),
            present: Duration::from_nanos(13),
            sync: Duration::from_nanos(14),
            ..Sample::default()
        });
        frames.samples.push(Sample {
            sequence: 2,
            window_sequence: 243,
            elapsed: Duration::from_secs(60),
            interval: Some(Duration::from_nanos(59_999_999_900)),
            render: Duration::from_nanos(21),
            prepare: Duration::from_nanos(22),
            present: Duration::from_nanos(23),
            sync: Duration::from_nanos(24),
            ..Sample::default()
        });
        let mut bytes = Vec::new();
        frames.write_to(&mut bytes, &metadata(2))?;
        let csv = String::from_utf8(bytes)?;
        assert!(csv.contains("# coverage=whole60\n# complete=true\n"));
        assert!(
            csv.ends_with("1,242,100,,11,12,13,14\n2,243,60000000000,59999999900,21,22,23,24\n")
        );
        assert!(csv.contains("# missing=deadline,wake,physical_scanout,input_to_pixel"));
        Ok(())
    }

    #[test]
    fn overflow_retains_initial_prefix_and_explicitly_rejects_whole60_coverage()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut frames = fixture(2);
        for sequence in 1..=3 {
            frames.record(
                sequence,
                FrameStats::default(),
                Duration::from_nanos(sequence as u64),
                (sequence > 1).then_some(Duration::from_nanos(1)),
            );
        }
        assert_eq!(frames.samples.len(), 2);
        assert_eq!(frames.samples[0].sequence, 1);
        assert_eq!(frames.samples[1].sequence, 2);
        assert_eq!(frames.discarded, 1);
        let mut bytes = Vec::new();
        frames.write_to(&mut bytes, &metadata(3))?;
        let csv = String::from_utf8(bytes)?;
        assert!(csv.contains("# coverage=incomplete_prefix\n# complete=false\n"));
        assert!(csv.contains("# discarded_frames=1\n"));
        Ok(())
    }

    #[test]
    fn missing_interval_or_row_and_short_run_cannot_claim_complete_coverage() {
        let mut frames = fixture(2);
        frames.record(1, FrameStats::default(), Duration::ZERO, None);
        frames.record(2, FrameStats::default(), Duration::from_secs(60), None);
        assert!(!frames.complete(&metadata(2)));
        frames.samples[0].window_sequence = 242;
        frames.samples[1].window_sequence = 243;
        frames.samples[1].interval = Some(Duration::from_secs(60));
        assert!(frames.complete(&metadata(2)));
        frames.samples[1].window_sequence = 244;
        assert!(!frames.complete(&metadata(2)));
        frames.samples[1].window_sequence = 243;
        assert!(!frames.complete(&metadata(3)));
        let mut short = metadata(2);
        short.elapsed = Duration::from_millis(59_999);
        assert!(!frames.complete(&short));
        let mut missing_tail = metadata(2);
        missing_tail.elapsed = Duration::from_millis(60_001);
        assert!(!frames.complete(&missing_tail));
    }

    #[test]
    fn stage_export_preserves_alignment_and_rejects_missing_native_observations()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut frames = fixture(2);
        frames.samples.push(Sample {
            sequence: 1,
            window_sequence: 242,
            ..Sample::default()
        });
        frames.samples.push(Sample {
            sequence: 2,
            window_sequence: 243,
            elapsed: Duration::from_secs(60),
            interval: Some(Duration::from_secs(60)),
            ..Sample::default()
        });
        assert!(frames.complete(&metadata(2)));
        let mut bytes = Vec::new();
        frames.write_stages_to(&mut bytes, &metadata(2))?;
        let csv = String::from_utf8(bytes)?;
        assert!(csv.contains("# coverage=incomplete_prefix\n# complete=false\n"));
        assert!(csv.ends_with("1,242,0,0,0,0,,,,,,,,,\n2,243,60000000000,0,0,0,,,,,,,,,\n"));
        Ok(())
    }
}
