"""Verify an existing workbench release and checks; does not invoke Cargo or copy an EXE."""
import argparse
import json
from pathlib import Path
from paired_identity import current_source, frozen_identity

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--frozen-dir", type=Path, required=True)
    parser.add_argument("--regression-dir", type=Path, required=True)
    args = parser.parse_args()
    identity, expected = frozen_identity(args.frozen_dir, args.regression_dir)
    current_source(expected)
    print(json.dumps({"verified": True, "identity": identity, "performance_acceptance": None}, indent=2))
