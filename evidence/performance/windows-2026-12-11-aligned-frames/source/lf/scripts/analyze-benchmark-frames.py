"""Validate whole60 CSV and report paired associations. This never replaces runtime acceptance."""
import argparse
import csv
import io
import json
import math
from pathlib import Path
import statistics

COLUMNS = ['sequence', 'window_sequence', 'elapsed_ns', 'interval_ns', 'render_ns', 'prepare_ns', 'present_ns', 'sync_ns']

def require(condition, message):
    if not condition:
        raise ValueError(message)

def parse(text, expected_hz=120):
    metadata = {}
    lines = []
    for line in text.splitlines():
        if line.startswith('# '):
            key, value = line[2:].split('=', 1)
            require(key not in metadata, f'duplicate metadata {key}')
            metadata[key] = value
        else:
            lines.append(line)
    require(metadata.get('schema') == 'apex.benchmark.frames.v1', 'unsupported schema')
    require(metadata.get('coverage') == 'whole60' and metadata.get('complete') == 'true', 'dataset is not complete whole60')
    require(int(metadata['effective_hz']) == expected_hz, 'effective Hz differs from the fixed experiment target')
    require(int(metadata['discarded_frames']) == 0, 'truncated dataset')
    elapsed_ns = int(metadata['elapsed_ns'])
    require(elapsed_ns >= 60_000_000_000, 'short measurement window')
    seconds = float(metadata['seconds'])
    require(math.isfinite(seconds) and abs(seconds - elapsed_ns / 1e9) <= 1e-8, 'end time metadata disagrees')
    reader = csv.DictReader(lines)
    require(reader.fieldnames == COLUMNS, 'missing or unexpected sample fields')
    rows = []
    for index, raw in enumerate(reader):
        require(None not in raw and all(raw[key] is not None for key in COLUMNS), 'malformed CSV row')
        row = {key: (None if key == 'interval_ns' and value == '' else int(value)) for key, value in raw.items()}
        require(row['sequence'] == index + 1, 'sample sequence is not continuous')
        require(row['window_sequence'] > 0, 'invalid native frame sequence')
        require(all(value is None or value >= 0 for value in row.values()), 'negative sample duration')
        if index == 0:
            require(row['interval_ns'] is None, 'first sample must not fabricate an interval')
        else:
            previous = rows[-1]
            require(row['window_sequence'] == previous['window_sequence'] + 1, 'native frame sequence has a gap or is out of order')
            require(row['interval_ns'] is not None and row['interval_ns'] > 0, 'missing interval')
            require(row['elapsed_ns'] - previous['elapsed_ns'] == row['interval_ns'], 'interval is not aligned with timestamps')
        rows.append(row)
    require(len(rows) == int(metadata['retained_frames']) == int(metadata['observed_frames']) and len(rows) > 1, 'sample count mismatch')
    require(rows[-1]['elapsed_ns'] == elapsed_ns, 'missing final whole60 sample')
    return metadata, rows

def percentile95(values):
    ordered = sorted(values)
    return ordered[max(0, math.ceil(len(ordered) * 0.95) - 1)]

def pearson(pairs):
    if len(pairs) < 2:
        return None
    xs, ys = zip(*pairs)
    xmean, ymean = statistics.mean(xs), statistics.mean(ys)
    xx = sum((x - xmean) ** 2 for x in xs)
    yy = sum((y - ymean) ** 2 for y in ys)
    return None if not xx or not yy else sum((x - xmean) * (y - ymean) for x, y in pairs) / math.sqrt(xx * yy)

def analyze(metadata, rows):
    hz = int(metadata['effective_hz'])
    budget_ns = 1e9 / hz
    late = [row['interval_ns'] > budget_ns for row in rows[1:]]
    consecutive = maximum = 0
    for value in late:
        consecutive = consecutive + 1 if value else 0
        maximum = max(maximum, consecutive)
    associations = {}
    for stage in ['render_ns', 'prepare_ns', 'present_ns', 'sync_ns']:
        paired = rows[1:]
        late_values = [row[stage] for row, delayed in zip(paired, late) if delayed]
        ontime_values = [row[stage] for row, delayed in zip(paired, late) if not delayed]
        associations[stage] = {
            'same_frame_pearson': pearson([(row['interval_ns'], row[stage]) for row in paired]),
            'previous_frame_pearson': pearson([(row['interval_ns'], prior[stage]) for row, prior in zip(paired, rows)]),
            'late_mean_ns': statistics.mean(late_values) if late_values else None,
            'ontime_mean_ns': statistics.mean(ontime_values) if ontime_values else None,
            'interpretation': 'association only; scheduling, prior work and queue state are unmeasured confounders',
        }
    fps = len(rows) / float(metadata['seconds'])
    cadence_p95 = percentile95([row['interval_ns'] for row in rows[1:]])
    checks = {
        'fps': fps >= 0.9 * hz,
        'interval_p95': cadence_p95 <= budget_ns,
        'no_two_consecutive_over_budget': maximum < 2,
        'sync_p95': percentile95([row['sync_ns'] for row in rows]) < 1_500_000,
        'render_mean': statistics.mean(row['render_ns'] for row in rows) < 3_000_000,
        'render_p95': percentile95([row['render_ns'] for row in rows]) < 4_000_000,
        'render_at_least_95pct_within_4ms': sum(row['render_ns'] <= 4_000_000 for row in rows) / len(rows) >= 0.95,
    }
    return {'scope': 'validated whole60 native submission association; not physical or overall acceptance',
            'metadata': metadata, 'sample_count': len(rows), 'fps': fps, 'cadence_p95_ns': cadence_p95,
            'late_interval_count': sum(late), 'maximum_consecutive_late_intervals': maximum,
            'unchanged_budget_checks_recomputable_from_export': checks,
            'missing_acceptance_fields': ['requested_hz/run identity', 'GPU frame count/max draws', 'scrolled frame count',
                                          'actual deadline/wake', 'physical scanout', 'input to pixel'],
            'associations': associations, 'overall_acceptance': None, 'causal_conclusion': None}

def fixture(two_late=False):
    intervals = [8_333_333] * 7200
    if two_late:
        intervals[-2:] = [9_000_000, 9_000_000]
        intervals[0] -= sum(intervals) - 60_000_000_000
    else:
        intervals[-1] += 60_000_000_000 - sum(intervals)
    output = io.StringIO()
    output.write('# schema=apex.benchmark.frames.v1\n# coverage=whole60\n# complete=true\n# effective_hz=120\n# discarded_frames=0\n# elapsed_ns=60000000000\n# seconds=60\n# retained_frames=7201\n# observed_frames=7201\n')
    writer = csv.writer(output, lineterminator='\n')
    writer.writerow(COLUMNS)
    elapsed = 0
    writer.writerow([1, 242, elapsed, '', 1_000_000, 200_000, 100_000, 300_000])
    for index, interval in enumerate(intervals, 2):
        elapsed += interval
        writer.writerow([index, 241 + index, elapsed, interval, 1_000_000, 200_000, 100_000, 300_000])
    return output.getvalue()

def self_test():
    text = fixture()
    metadata, rows = parse(text)
    result = analyze(metadata, rows)
    require(result['maximum_consecutive_late_intervals'] == 1, 'strict single-late boundary changed')
    require(all(result['unchanged_budget_checks_recomputable_from_export'].values()), 'valid synthetic subset failed')
    require(result['associations']['render_ns']['same_frame_pearson'] is None, 'constant samples fabricated correlation')
    metadata, rows = parse(fixture(True))
    result = analyze(metadata, rows)
    require(result['maximum_consecutive_late_intervals'] == 2 and not result['unchanged_budget_checks_recomputable_from_export']['no_two_consecutive_over_budget'], 'two-late boundary was relaxed')
    for invalid in [text.replace('# complete=true', '# complete=false'),
                    text.replace('# discarded_frames=0', '# discarded_frames=1'),
                    text.replace('1,242,0,,', '1,242,0,0,'),
                    text.replace('2,243,', '3,243,', 1),
                    text.replace('2,243,', '2,244,', 1),
                    text.replace('# observed_frames=7201', '# observed_frames=7200'),
                    text.replace('present_ns,sync_ns', 'present_ns'),
                    text.replace('# elapsed_ns=60000000000', '# elapsed_ns=60000000001')]:
        try:
            parse(invalid)
        except (ValueError, KeyError):
            pass
        else:
            raise AssertionError('incomplete or fabricated frame records accepted')
    print('PASS 10 synthetic fidelity/strict-boundary cases; no native data or acceptance result')

if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('csv', nargs='?', type=Path)
    parser.add_argument('--expected-hz', type=int, default=120)
    parser.add_argument('--self-test', action='store_true')
    arguments = parser.parse_args()
    if arguments.self_test:
        self_test()
    else:
        if arguments.csv is None:
            parser.error('provide a complete CSV or --self-test')
        metadata, rows = parse(arguments.csv.read_text(encoding='utf-8'), arguments.expected_hz)
        print(json.dumps(analyze(metadata, rows), indent=2))
