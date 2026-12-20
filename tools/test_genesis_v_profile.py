import datetime
import unittest
from genesis_v_profile import summarize


def sample(n, ms, missing=0):
    return (f"2026-12-20T13:42:05Z the card's time by what ran (REZ_CARD_TIMES), per frame over {n} frames: "
            f"graphics queue {ms} ms in 300 kinds, {missing} marks not taken (list full); "
            "longest stretch in ms): between lists 2.0 (1.0, 2.0); ")


HOST = '2026-12-20T13:42:05Z rez_gpu::host: 30.0 fps,'
FG = ('2026-12-20T13:42:05Z XeSS frame generation: 29.0 presents a second, 58.0 pictures shown; '
      'between presents longest 52.0 ms, 1 over 50 ms, 0 over 100 ms')


class Profiles(unittest.TestCase):
    def test_weighted_and_missing(self):
        r = summarize([HOST, FG, sample(3, 30), sample(1, 20)+'compute 191ecaed66eea3b1 1.0 (1.0, 1.0)'])
        self.assertEqual(r['gpu_ms'], dict(graphics=27.5, list_gaps=2, shadow=1))
        self.assertEqual(r['sampled_frames']['shadow'], 1)
        self.assertEqual((r['rendered_fps'], r['shown_fps'], r['over_50_ms']), (29, 58, 1))

    def test_window(self):
        r = summarize([HOST, sample(5, 40), FG.replace('13:42:05','13:42:06')],
                      end=datetime.datetime(2026, 12, 20, 13, 42, 6))
        self.assertEqual(r['rendered_fps'], 30)
        self.assertNotIn('shown_fps', r)

    def test_incomplete(self):
        for lines in ([HOST], [sample(1, 30)], [HOST, sample(3, 30, 9)]):
            with self.assertRaises(ValueError):
                summarize(lines)
