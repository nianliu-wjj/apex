from pathlib import Path
import hashlib
import json

ROOT = Path('D:/apex')
OUT = ROOT / 'target/reference/benchmark-frames-proposed'
PATH = 'src/app.rs'
data = (ROOT / PATH).read_bytes()
base = OUT / 'base' / PATH
if base.exists():
    assert base.read_bytes() == data, 'production src/app.rs changed'
else:
    base.parent.mkdir(parents=True, exist_ok=True)
    base.write_bytes(data)
s = data.decode().replace('\r\n', '\n')

def replace(before, after):
    global s
    assert s.count(before) == 1, (before[:80], s.count(before))
    s = s.replace(before, after, 1)

replace('use std::cell::Cell;\n', 'mod benchmark_frames;\n\nuse benchmark_frames::{BenchmarkFrames, Metadata};\n\nuse std::cell::Cell;\n')
replace('    frame_cadence: FrameProfiler,\n', '    frame_cadence: FrameProfiler,\n    frame_export: Option<BenchmarkFrames>,\n')
replace('            frame_cadence: FrameProfiler::new(CAPACITY, 1000.0 / 180.0),\n', '            frame_cadence: FrameProfiler::new(CAPACITY, 1000.0 / 180.0),\n            frame_export: BenchmarkFrames::from_env(),\n')
replace('''        if let Some(last) = self.last_frame.replace(now) {
            let interval = ms(now.saturating_duration_since(last));''', '''        let interval = self.last_frame.replace(now).map(|last| now.saturating_duration_since(last));
        if let Some(interval) = interval {
            let interval = ms(interval);''')
replace('''        let elapsed = now - start;
        if elapsed >= Duration::from_secs(60) {''', '''        let elapsed = now - start;
        if let Some(export) = &mut self.frame_export {
            export.record(self.frames, stats, elapsed, interval);
        }
        if elapsed >= Duration::from_secs(60) {''')
replace('''            self.finished.set(Some(passed));
''', '''            self.finished.set(Some(passed));
            // The sample window and every existing budget have already been finalized. No disk IO
            // or per-frame printing occurs while recording, and export never changes these budgets.
            if let Some(export) = self.frame_export.take() {
                let metadata = Metadata {
                    scenario: match self.scenario { BenchmarkScenario::Table => "Table", BenchmarkScenario::Stress => "Stress" },
                    backend: match backend { Backend::Gpu => "Gpu", Backend::Software => "Software", Backend::Auto => "Auto" },
                    effective_hz: rate,
                    elapsed,
                    observed_frames: self.frames,
                };
                match export.export(metadata) {
                    Ok(()) => apex_log::info!(target: "apex.workbench.benchmark", "Completed opt-in aligned frame export; coverage metadata is in the CSV"),
                    Err(error) => apex_log::error!(target: "apex.workbench.benchmark", error = ?error, "Failed opt-in frame export; diagnostic dataset is unavailable"),
                }
            }
''')
candidate = OUT / 'candidate' / PATH
candidate.parent.mkdir(parents=True, exist_ok=True)
candidate.write_bytes(s.encode())
(OUT / 'base-manifest.json').write_bytes((json.dumps({'path': PATH, 'bytes': len(data), 'sha256': hashlib.sha256(data).hexdigest()}, indent=2) + '\n').encode())
print('Prepared target-only optional whole60 frame export; production/Cargo unchanged')
