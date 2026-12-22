from pathlib import Path
import random
import unittest
from genesis_v_shadow import rewrite, NAME


class Shadow(unittest.TestCase):
    def test_source(self):
        src = (Path(__file__).resolve().parents[1] / "shaders/replace-amd" / NAME).read_text()
        variant = rewrite(src)
        self.assertEqual(variant.count("GroupMemoryBarrierWithGroupSync();"), 3)
        self.assertEqual(variant.count("WaveActiveAllEqual("), 2)
        with self.assertRaises(ValueError):
            rewrite(variant)

    def test_exchange(self):
        rng = random.Random(7800)
        for i in range(1024):
            lanes = list(range(256))
            if i % 2:
                rng.shuffle(lanes)
            hits = set(rng.sample(lanes, i % 257))
            result = set()
            for start in range(0, 256, 32):
                wave = lanes[start:start + 32]
                indices = {lane >> 6 for lane in wave}
                if len(indices) == 1:
                    if hits.intersection(wave):
                        result.add(wave[0] >> 6)
                else:
                    result.update(lane >> 6 for lane in wave if lane in hits)
            self.assertEqual(result, {lane >> 6 for lane in hits})
