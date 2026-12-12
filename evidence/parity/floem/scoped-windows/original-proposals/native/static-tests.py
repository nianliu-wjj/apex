"""In-memory collector fixtures only; never start native/Cargo or load Win32 helper."""

from pathlib import Path
import runpy
import unittest

HERE = Path(__file__).resolve().parent
COLLECT = runpy.run_path(str(HERE / "collect-native.py"))


def fixture(backend="gpu"):
    backend_name = "Gpu" if backend == "gpu" else "Software"
    gpu = 3 if backend == "gpu" else 0
    labels = {
        1: [COLLECT["expected_label"](1, 1), COLLECT["expected_label"](1, 2, 4, 8)],
        2: [COLLECT["expected_label"](2, 1), COLLECT["expected_label"](2, 2, 14, 18),
            COLLECT["expected_label"](2, 3, 15, 20)],
    }
    lines = []
    import json
    for logical, items in labels.items():
        for label in items:
            lines.append(f"present window={logical} label={json.dumps(label)} created=[] updated=[] frames=3 gpu={gpu} backend={backend_name}")
    lines += ["burst window=1 requested=8", "burst window=2 requested=8", "closed window=1",
              "late-rejected window=1 payload=9", "closed window=2", "late-rejected window=2 payload=9"]
    for logical in (1, 2):
        created = [3, 3, 4] if logical == 1 else [13, 13, 14, 15]
        updated = [7, 7, 8] if logical == 1 else [17, 17, 18, 19, 19, 20]
        lines.append(f"final window={logical} labels={json.dumps(labels[logical])} created={created} updated={updated} frames=3 gpu={gpu} raw=FrameStats {{ frames: 3 }}")
    lines.append("PASS scoped-multi actual-two-windows pre-ready post-empty-sync non-clone-non-eq fifo-equal burst local-close second-continues late-rejected closed-weaks backend=" + backend_name)
    return "\n".join(lines) + "\n"


class ParserTests(unittest.TestCase):
    def test_valid_gpu(self):
        self.assertTrue(COLLECT["parse"](fixture(), "gpu")["passed"])

    def test_valid_software(self):
        self.assertTrue(COLLECT["parse"](fixture("software"), "software")["passed"])

    def test_duplicate_value_loss_is_rejected(self):
        self.assertFalse(COLLECT["parse"](fixture().replace("created=[3, 3, 4]", "created=[3, 4]"), "gpu")["passed"])

    def test_cross_window_payload_is_rejected(self):
        self.assertFalse(COLLECT["parse"](fixture().replace("created=[13, 13, 14, 15]", "created=[3, 3, 4, 15]"), "gpu")["passed"])

    def test_initial_label_missing_is_rejected(self):
        self.assertFalse(COLLECT["parse"](fixture().replace("window 1 action 1", "window 1 action 0"), "gpu")["passed"])

    def test_late_sender_evidence_missing_is_rejected(self):
        self.assertFalse(COLLECT["parse"](fixture().replace("late-rejected window=1 payload=9", ""), "gpu")["passed"])

    def test_wrong_backend_is_rejected(self):
        self.assertFalse(COLLECT["parse"](fixture("software"), "gpu")["passed"])

    def test_reversed_close_order_is_rejected(self):
        raw = fixture().replace("closed window=1", "closed window=x").replace("closed window=2", "closed window=1").replace("closed window=x", "closed window=2")
        self.assertFalse(COLLECT["parse"](raw, "gpu")["passed"])

    def test_missing_pass_is_rejected(self):
        self.assertFalse(COLLECT["parse"](fixture().replace("PASS scoped-multi", "FAIL scoped-multi"), "gpu")["passed"])


if __name__ == "__main__":
    unittest.main()
