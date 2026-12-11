"""Record descriptor correction without replacing original acquisition bytes."""
from hashlib import sha256
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "target/reference/egui-inventory-proposed"
original = (OUT / "repository-tree-identity.json").read_bytes()
record = json.loads(original)
assert record["repository"] == "eguiui/egui" and record["tag"] == "v0.38.0"
freeze = json.loads((OUT / "frozen-version-identity.json").read_bytes())["selected_framework"]
assert freeze["repository"] == "https://github.com/emilk/egui" and freeze["tag"] == "0.38.0"
assert record["commit"] == freeze["source_commit"]
assert any("https://github.com/emilk/egui.git" in row["command"] for row in record["read_commands"])
fixed = {**record, "repository": "emilk/egui", "tag": "0.38.0",
    "original_descriptor_file": "repository-tree-identity.json", "original_descriptor_sha256": sha256(original).hexdigest(),
    "correction_policy": "only template descriptor strings corrected from frozen manifest; original raw commit/tree/listing/bundle/commands and descriptor retained unchanged",
    "corrected_fields": {"repository": {"from": "eguiui/egui", "to": "emilk/egui"}, "tag": {"from": "v0.38.0", "to": "0.38.0"}},
    "preparation_incident": "initial freeze failed repo assertion before network/raw metadata writes; fixed URL descriptor before actual official acquisitions",
    "repository_and_crate_equivalence": "not_inferred", "full_parity": "not_verified"}
destination = OUT / "repository-tree-identity-corrected.json"
assert not destination.exists()
destination.write_bytes((json.dumps(fixed, indent=2) + "\n").encode())
assert (OUT / "repository-tree-identity.json").read_bytes() == original
