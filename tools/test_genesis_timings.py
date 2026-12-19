import unittest
from genesis_timings import summarize


def log(n, entries, drops=0):
    return (f"INFO the card's time by what ran (REZ_CARD_TIMES), per frame over {n} frames: "
            f"graphics queue 12.20 ms in 8 kinds, compute queue 8.12 ms in 4 kinds, {drops:.1f} "
            "marks not taken (list full); the heaviest as ms a frame (stretches a frame, "
            f"the longest stretch in ms): {entries}; the draws of all pipelines by their "
            "last stage's program (the pixel program where there is one), the heaviest thirty "
            "of 1 as ms a frame: pixel example 99.999")


class Timings(unittest.TestCase):
    def test_weight_and_separate_queues(self):
        name = 'Water [compute 1aa247ed3653b616]'
        rows, missed = summarize([
            log(10, f'{name} 1.000 (1.0, 1.500); {name} (compute queue) 4.000 (2.0, 3.000)'),
            log(30, f'{name} 3.000 (2.0, 2.500)', 0.1)])
        self.assertEqual(missed, 30)
        self.assertEqual(rows, [('graphics', name, 'water-lighting', 2.5, 2.5, 40, 40, 2.5),
                                ('compute', name, 'water-lighting', 1.0, 4.0, 10, 40, 3.0)])

    def test_unknown_and_missing(self):
        rows, _ = summarize([log(8, 'other pass 1.000 (1.0, 1.000)')])
        self.assertEqual(rows[0][2], '')
        with self.assertRaises(ValueError):
            summarize(['unrelated'])
        with self.assertRaises(ValueError):
            summarize([log(10, 'truncated')])


if __name__ == '__main__':
    unittest.main()
