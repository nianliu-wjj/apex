"""Join an opt-in native stage sidecar with an unchanged whole60 frames.v1 CSV.

This checks observations and summarizes costs; it never replaces any performance gate.
"""

import argparse
import csv
from hashlib import sha256
import io
import json
from pathlib import Path
import runpy
import statistics

FIELDS = ["sequence", "window_sequence", "elapsed_ns", "frame_ns", "paint_list_ns", "native_sample_present",
          "resize_ns", "buffer_acquire_ns", "damage_ns", "raster_ns", "deadline_to_request_ns",
          "request_to_redraw_ns", "wake_to_request_ns", "wait_to_deadline_ns", "wait_to_wake_ns"]
SOFTWARE = FIELDS[6:10]
REQUEST = FIELDS[10:13]
WAIT = FIELDS[13:]
OPTIONAL = SOFTWARE + REQUEST + WAIT
BASE_PATH = next(path for path in (
    Path(__file__).with_name("analyze-benchmark-frames.py"),
    Path.cwd() / "scripts/analyze-benchmark-frames.py",
) if path.is_file())
BASE = runpy.run_path(str(BASE_PATH), run_name="retained_frame_schema")


def require(condition, message):
    if not condition:
        raise ValueError(message)


def parse(text, frames_text):
    frame_meta, frames = BASE["parse"](frames_text)
    metadata, body = {}, []
    for line in text.splitlines():
        if line.startswith("# "):
            key, value = line[2:].split("=", 1)
            require(key not in metadata, "duplicate stage metadata")
            metadata[key] = value
        else:
            body.append(line)
    require(metadata.get("schema") == "apex.benchmark.stages.v1", "unexpected sidecar schema")
    require(metadata.get("complete") == "true" and metadata.get("coverage") == "whole60", "incomplete native sidecar")
    for key in ("scenario", "backend", "effective_hz", "seconds", "elapsed_ns", "observed_frames", "retained_frames", "discarded_frames"):
        require(metadata.get(key) == frame_meta.get(key) and key in metadata, "sidecar/main metadata mismatch: " + key)
    reader = csv.DictReader(body)
    require(reader.fieldnames == FIELDS, "unexpected stage columns")
    rows = []
    for index, raw in enumerate(reader):
        require(None not in raw and all(raw.get(name) is not None for name in FIELDS), "malformed stage row")
        row = {name: None if raw[name] == "" and name in OPTIONAL else int(raw[name]) for name in FIELDS}
        require(index < len(frames), "extra stage row")
        frame = frames[index]
        require(all(row[name] == frame[name] for name in ("sequence", "window_sequence", "elapsed_ns")), "unaligned native stage row")
        require(row["native_sample_present"] == 1, "no native callback sample")
        require(all(value is None or value >= 0 for value in row.values()), "negative elapsed measurement")
        require(row["frame_ns"] >= frame["render_ns"] and row["paint_list_ns"] + frame["prepare_ns"] + frame["present_ns"] <= frame["render_ns"], "draw/frame stage ordering")
        if metadata["backend"] == "Software":
            require(all(row[name] is not None for name in SOFTWARE), "software boundaries unavailable")
            require(sum(row[name] for name in SOFTWARE) == frame["prepare_ns"], "software parts do not close prepare")
        else:
            require(metadata["backend"] == "Gpu" and all(row[name] is None for name in SOFTWARE), "GPU sample cannot invent software boundaries")
        require((row["deadline_to_request_ns"] is None) == (row["request_to_redraw_ns"] is None), "partial native request measurement")
        require(row["wake_to_request_ns"] is None or row["request_to_redraw_ns"] is not None, "wake has no associated native request")
        require((row["wait_to_deadline_ns"] is None) == (row["wait_to_wake_ns"] is None), "partial wait measurement")
        if row["wait_to_deadline_ns"] is not None:
            require(row["wake_to_request_ns"] is not None, "wait has no associated native wake/request")
            require(row["wait_to_deadline_ns"] + row["deadline_to_request_ns"] == row["wait_to_wake_ns"] + row["wake_to_request_ns"], "wait/deadline/request boundaries do not close")
        rows.append(row)
    require(len(rows) == len(frames), "missing stage row")
    return metadata, frames, rows


def distribution(values):
    if not values:
        return None
    return {"samples": len(values), "mean_ns": statistics.mean(values), "p95_ns": BASE["percentile95"](values), "max_ns": max(values)}


def analyze(text, frames_text):
    metadata, frames, rows = parse(text, frames_text)
    costs = {name: distribution([row[name] for row in rows if row[name] is not None]) for name in OPTIONAL}
    costs["scheduled_deadline_to_redraw_ns"] = distribution([
        row["deadline_to_request_ns"] + row["request_to_redraw_ns"] for row in rows if row["request_to_redraw_ns"] is not None
    ])
    costs["deadline_to_wake_signed_ns"] = distribution([
        row["wait_to_wake_ns"] - row["wait_to_deadline_ns"] for row in rows if row["wait_to_deadline_ns"] is not None
    ])
    late = [frame["interval_ns"] is not None and frame["interval_ns"] * int(metadata["effective_hz"]) > 1_000_000_000 for frame in frames]
    paired = {
        name: {"late_mean_ns": distribution([row[name] for row, delayed in zip(rows, late) if delayed and row[name] is not None]),
               "ontime_mean_ns": distribution([row[name] for row, delayed in zip(rows, late) if not delayed and row[name] is not None])}
        for name in OPTIONAL
    }
    return {"scope": "actual native observations, paired associations only", "metadata": metadata,
            "sample_count": len(rows), "scheduled_native_request_rows": sum(row["request_to_redraw_ns"] is not None for row in rows),
            "associated_wait_wake_rows": sum(row["wake_to_request_ns"] is not None for row in rows),
            "wait_start_rows": sum(row["wait_to_deadline_ns"] is not None for row in rows),
            "costs": costs, "late_associations": paired,
            "unchanged_main_csv_budget_subset": BASE["analyze"](metadata, frames)["unchanged_budget_checks_recomputable_from_export"],
            "main_csv_sha256": sha256(frames_text.encode()).hexdigest(), "sidecar_sha256": sha256(text.encode()).hexdigest(),
            "causal_conclusion": None, "performance_acceptance": False, "physical_scanout_verified": False,
            "instrumentation_overhead_calibrated": False,
            "missing": ["physical scanout", "input to pixel", "immediate native request timestamps", "multi-window scheduled request timestamps"]}


def fixtures():
    metadata = {"schema": "apex.benchmark.frames.v1", "coverage": "whole60", "complete": "true", "scenario": "Table",
                "backend": "Software", "effective_hz": "120", "seconds": "60", "elapsed_ns": "60000000000",
                "observed_frames": "2", "retained_frames": "2", "discarded_frames": "0"}
    output = io.StringIO()
    for key, value in metadata.items():
        output.write(f"# {key}={value}\n")
    writer = csv.writer(output, lineterminator="\n")
    writer.writerow(BASE["COLUMNS"])
    writer.writerow([1, 238, 0, "", 12, 10, 1, 3])
    writer.writerow([2, 239, 60_000_000_000, 60_000_000_000, 12, 10, 1, 3])
    frames = output.getvalue()
    metadata["schema"] = "apex.benchmark.stages.v1"
    output = io.StringIO()
    for key, value in metadata.items():
        output.write(f"# {key}={value}\n")
    writer = csv.writer(output, lineterminator="\n")
    writer.writerow(FIELDS)
    writer.writerow([1, 238, 0, 20, 1, 1, 1, 2, 3, 4, 2, 3, 1, 0, 1])
    writer.writerow([2, 239, 60_000_000_000, 20, 1, 1, 1, 2, 3, 4, "", "", "", "", ""])
    return output.getvalue(), frames


def self_test():
    stages, frames = fixtures()
    result = analyze(stages, frames)
    require(result["sample_count"] == 2 and result["scheduled_native_request_rows"] == 1, "valid paired fixture")
    require(result["costs"]["scheduled_deadline_to_redraw_ns"]["mean_ns"] == 5, "observed request closure")
    require(not result["performance_acceptance"] and result["causal_conclusion"] is None, "synthetic fixture cannot prove native performance")
    variants = [
        stages.replace("# complete=true", "# complete=false"),
        stages.replace("1,238,0,20,1,1,1,2,3,4,2,3,1", "1,238,0,20,1,1,1,2,3,5,2,3,1"),
        stages.replace("1,238,0,20", "1,239,0,20"),
        stages.replace("1,238,0,20,1,1", "1,238,0,20,1,0"),
        stages.replace("1,238,0,20,1,1,1,2,3,4,2,3,1", "1,238,0,20,1,1,1,2,3,4,,3,1"),
        stages.replace("1,238,0,20,1,1,1,2,3,4,2,3,1", "1,238,0,20,1,1,1,2,3,4,,,1"),
        stages.replace("2,239,60000000000,20,1,1,1,2,3,4,,,,,\n", ""),
        stages.replace("1,238,0,20", "1,238,0,11"),
        stages.replace("1,238,0,20,1", "1,238,0,20,2"),
        stages.replace("2,3,1,0,1", "2,3,1,,1"),
        stages.replace("2,3,1,0,1", "2,3,1,0,2"),
        stages.replace("2,3,1,0,1", "2,3,,0,1"),
    ]
    for text in variants:
        try:
            parse(text, frames)
        except ValueError:
            continue
        raise AssertionError("incomplete or fabricated stage observation accepted")
    print("PASS 13 synthetic alignment/boundary/absence fixtures; no native execution or performance proof")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stages", nargs="?", type=Path)
    parser.add_argument("--frames", type=Path)
    parser.add_argument("--self-test", action="store_true")
    arguments = parser.parse_args()
    if arguments.self_test:
        self_test()
    else:
        if arguments.stages is None or arguments.frames is None:
            parser.error("provide sidecar and --frames, or --self-test")
        print(json.dumps(analyze(arguments.stages.read_bytes().decode("utf-8"), arguments.frames.read_bytes().decode("utf-8")), indent=2))
