from pathlib import Path
import tempfile
import unittest

from genesis_frame_compare import capture, compare


class FrameCompareTests(unittest.TestCase):
    def test_improvement_and_spikes(self):
        with tempfile.TemporaryDirectory() as tmp:
            baseline, faster = Path(tmp) / "baseline.csv", Path(tmp) / "faster.csv"
            baseline.write_text("MsBetweenPresents\n" + "25\n" * 1000)
            faster.write_text("MsBetweenPresents\n" + "22\n" * 1000)
            self.assertTrue(compare([(baseline, faster)] * 3)["frame_time_check_passed"])
            faster.write_text("MsBetweenPresents\n" + "22\n" * 999 + "90\n")
            self.assertFalse(compare([(baseline, faster)] * 3)["frame_time_check_passed"])

    def test_mixed_swapchains_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "capture.csv"
            path.write_text("SwapChainAddress,MsBetweenPresents\na,25\nb,25\n")
            with self.assertRaisesRegex(ValueError, "swap chain"):
                capture(path)
