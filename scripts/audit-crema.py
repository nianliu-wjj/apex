"""Audit the four Crema ledgers and optionally record one verified Apex function or token."""
import argparse
from collections import Counter
import csv
import hashlib
import io
import json
from pathlib import Path
import re
from tempfile import NamedTemporaryFile

ROOT = Path(__file__).resolve().parents[1]
DIMENSIONS = "function visual interaction keyboard a11y".split()
THEMES = "fluentLight fluentDark elementPlusLight naiveUiLight".split()
SCHEMAS = {
    "COMPONENT": (130, "component category " + " ".join(DIMENSIONS) + " evidence"),
    "TOKEN": (52, "token kind maps_to status note evidence"),
    "NATIVE": (1022, "id framework area name crema_status apex_target apex_status acceptance evidence"),
    "PLATFORM": (38, "id framework crema_status apex_status apex_reason fallback verification evidence"),
}


def rows(path, count, schema):
    data = path.read_bytes()
    reader = csv.reader(io.StringIO(data.decode("utf-8-sig"), newline=""), strict=True)
    columns = schema.split()
    if next(reader, None) != columns:
        raise ValueError(f"{path}: unexpected columns")
    entries = list(reader)
    if any(len(row) != len(columns) or not row[0].strip() for row in entries):
        raise ValueError(f"{path}: malformed row or empty ID")
    if len(entries) != count or len({row[0] for row in entries}) != count:
        raise ValueError(f"{path}: expected {count} rows with distinct IDs; found {len(entries)}")
    return [dict(zip(columns, row)) for row in entries], hashlib.sha256(data).hexdigest()


def receipt(item, refs, root):
    """Only index receipts tied to the exact item, never a nearby checkmark or Crema report."""
    evidence = root / "evidence/crema"
    for ref in refs.split("; "):
        if not ref.startswith("evidence/crema/") or not ref.endswith(".md"):
            continue
        path = (root / ref).resolve()
        if not path.is_relative_to(evidence) or not path.is_file():
            continue
        lines = path.read_text(encoding="utf-8").splitlines()
        if f"ID: {item}" not in lines:
            continue
        if all(any(line.startswith(key) and line[len(key):].strip() for line in lines)
               for key in ("实现: ", "复现: ", "结果: ")):
            return ref
    return None


def audit(ledgers, parity, root=ROOT):
    report = {"inputs": {}, "statuses": {}, "verified": {}, "missing_evidence": [],
              "unresolved": {}, "approved_exclusions": {}, "layer_counts": {}, "theme_snapshot": {}}
    approvals_file = root / "evidence/crema/approved-exclusions.json"
    approvals = json.loads(approvals_file.read_text(encoding="utf-8")) if approvals_file.exists() else {}
    seen = set()

    def record(group, suffix, status, evidence, details=True):
        layer = group.split("/")[0]
        item = f"{layer}/{suffix}"
        if item in seen:
            raise ValueError(f"duplicate item {item}")
        seen.add(item)
        counts = report["layer_counts"].setdefault(layer, Counter(total=0, verified=0, unresolved=0, excluded=0))
        counts["total"] += 1
        report["statuses"].setdefault(group, Counter())[status] += 1
        candidate = status in ("✅", "implemented")
        proof = receipt(item, evidence, root) if candidate or status == "excluded" else None
        approval = approvals.get(item)
        if isinstance(approval, str) and approval.strip() and (
            status == "—" or (status == "excluded" and details and proof)
        ):
            report["approved_exclusions"][item] = approval
            counts["excluded"] += 1
        elif candidate and details and proof:
            report["verified"][item] = proof
            counts["verified"] += 1
        else:
            if candidate:
                report["missing_evidence"].append(item)
            report["unresolved"][item] = status
            counts["unresolved"] += 1

    for family, (count, schema) in SCHEMAS.items():
        entries, digest = rows(ledgers / f"CREMA-{family}-LEDGER.csv", count, schema)
        report["inputs"][family] = digest
        for row in entries:
            evidence = row["evidence"]
            match family:
                case "COMPONENT":
                    for dimension in DIMENSIONS:
                        record(f"L1/{dimension}", f"{row['component']}/{dimension}", row[dimension], evidence)
                case "TOKEN":
                    record("L2/token", f"token/{row['token']}", row["status"], evidence)
                case "NATIVE":
                    record("L3", row["id"], row["apex_status"], evidence,
                           present(row, "apex_target", "acceptance"))
                case "PLATFORM":
                    status = row["apex_status"]
                    record("L4", row["id"], status, evidence,
                           present(row, "apex_reason", "fallback", "verification"))

    doc = parity.read_bytes()
    report["inputs"]["APPENDIX_B"] = hashlib.sha256(doc).hexdigest()
    appendix = doc.decode("utf-8-sig").split("# 附录 B：", 1)[1]
    table = appendix.split("#### 3.2 主题档案", 1)[1].split("####", 1)[0]
    for theme in THEMES:
        status, = re.findall(rf"^\| {theme} \| ([^| ]+) \|", table, re.M)
        report["theme_snapshot"][theme] = status
        rel = f"evidence/crema/L2/theme/{theme}.md"
        # The appendix explicitly marks component pixels missing for the two existing palettes.
        status = "✅" if receipt(f"L2/theme/{theme}", rel, root) else "◐"
        record("L2/theme", f"theme/{theme}", status, rel)

    if len(seen) != 1766:
        raise ValueError(f"expected 1766 items; found {len(seen)}")
    if approvals.keys() - report["approved_exclusions"].keys():
        raise ValueError("approval file contains unrecognized or unverified exclusions")
    report["numerator"] = len(report["verified"])
    report["denominator"] = len(seen) - len(report["approved_exclusions"])
    return report


def present(row, *columns):
    return all(row[key].strip() and not row[key].startswith("待") for key in columns)


def record_verified(ledgers, family, name, ref, root=ROOT):
    key, column, item = {
        "COMPONENT": ("component", "function", f"L1/{name}/function"),
        "TOKEN": ("token", "status", f"L2/token/{name}"),
    }[family]
    if receipt(item, ref, root) != ref:
        raise ValueError(f"{item}: missing exact Apex receipt")
    path = ledgers / f"CREMA-{family}-LEDGER.csv"
    entries, digest = rows(path, *SCHEMAS[family])
    original = path.read_bytes()

    def encode():
        target = io.StringIO(newline="")
        writer = csv.DictWriter(target, fieldnames=SCHEMAS[family][1].split())
        writer.writeheader()
        writer.writerows(entries)
        return target.getvalue().encode("utf-8")

    if hashlib.sha256(original).hexdigest() != digest or encode() != original:
        raise ValueError(f"{path}: ledger changed or its layout cannot be preserved")
    row, = (row for row in entries if row[key] == name)
    if row[column] in ("—", "✅"):
        raise ValueError(f"{item}: refusing to overwrite {row[column]}")
    row[column] = "✅"
    previous = row["evidence"]
    row["evidence"] = f"{previous}; {ref}" if previous and previous != "待补" else ref
    with NamedTemporaryFile(dir=path.parent, prefix=path.name + ".apex-", delete=False) as tmp:
        staged = Path(tmp.name)
        tmp.write(encode())
    try:
        if path.read_bytes() != original:
            raise ValueError(f"{path}: ledger changed while recording {item}")
        staged.replace(path)
    finally:
        staged.unlink(missing_ok=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ledgers", type=Path)
    parser.add_argument("parity", type=Path)
    parser.add_argument("--output", type=Path, help="full audit including every unresolved ID")
    edits = parser.add_mutually_exclusive_group()
    edits.add_argument("--record-function", nargs=2, metavar=("COMPONENT", "RECEIPT"),
                       help="after review, set one function cell to verified")
    edits.add_argument("--record-token", nargs=2, metavar=("TOKEN", "RECEIPT"),
                       help="after review, set one token to verified")
    args = parser.parse_args()
    report = audit(args.ledgers, args.parity)
    if args.record_function or args.record_token:
        if args.record_function:
            record_verified(args.ledgers, "COMPONENT", *args.record_function)
        else:
            record_verified(args.ledgers, "TOKEN", *args.record_token)
        report = audit(args.ledgers, args.parity)
    if args.output:
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    for group, statuses in report["statuses"].items():
        print(group, json.dumps(statuses, ensure_ascii=False, sort_keys=True))
    print("L2/theme snapshot", json.dumps(report["theme_snapshot"], ensure_ascii=False))
    for layer, counts in report["layer_counts"].items():
        print(layer, json.dumps(counts))
    done, denominator = report["numerator"], report["denominator"]
    print(f"{done}/{denominator} = {done / denominator:.6%}; unresolved={len(report['unresolved'])}; "
          f"missing_evidence={len(report['missing_evidence'])}; approved={len(report['approved_exclusions'])}")
    print("Audit:", args.output if args.output else json.dumps(report, ensure_ascii=False))


if __name__ == "__main__":
    main()
