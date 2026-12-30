import json
import math
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(__file__))
from film import Film, mat4_from_rows, frame_count  # noqa: E402


class FilmTests(unittest.TestCase):
    def test_good_order_and_end_count(self):
        f = Film([64, 36], 10, 0.2, safe={"text": [1, 2, 3, 4]})
        f.define("material", id="m", lit=False).intent(subjects=[{"of": "op:a"}])
        f.sample(0, ops=[{"kind": "fill", "box": [0, 0, 1, 1]}]).sample(0.1, ops=[])
        lines = [json.loads(l) for l in f.to_jsonl().splitlines()]
        self.assertEqual([l["type"] for l in lines], ["header", "material", "intent", "sample", "sample", "end"])
        self.assertEqual(lines[-1]["samples"], 2)
        self.assertEqual(lines[0]["sampling"], "frames")

    def test_good_the_sound_comes_after_the_intent(self):
        f = Film([64, 36], 10, 0.1).sample(0)
        f.sound(rate=48000, channels=1, duration=0.005, level=[-2000], edge=[-4000], peak=[-1000]).intent(cues=[{"at": 0}])
        self.assertEqual([json.loads(l)["type"] for l in f.to_jsonl().splitlines()], ["header", "intent", "sound", "sample", "end"])

    def test_bad_not_finite_is_refused_at_the_cause(self):
        f = Film([64, 36], 10, 0.1)
        f.sample(0, ops=[{"kind": "fill", "box": [0, 0, float("nan"), 1]}])
        with self.assertRaisesRegex(ValueError, "not finite"):
            f.to_jsonl()

    def test_bad_header_and_definition_kind(self):
        with self.assertRaises(ValueError):
            Film([64, 36], 0, 1)
        with self.assertRaisesRegex(ValueError, "define takes"):
            Film([64, 36], 10, 1).define("camera", id="x")

    def test_rows_to_column_major(self):
        rows = [[1, 0, 0, 5], [0, 1, 0, 6], [0, 0, 1, 7], [0, 0, 0, 1]]
        m = mat4_from_rows(rows)
        self.assertEqual(m[12:15], [5.0, 6.0, 7.0])  # translation is numbers 13, 14, 15

    def test_property_roundtrip_of_random_matrices(self):
        import random
        rnd = random.Random(7)
        for _ in range(200):
            rows = [[rnd.uniform(-9, 9) for _ in range(4)] for _ in range(4)]
            m = mat4_from_rows(rows)
            for r in range(4):
                for c in range(4):
                    self.assertEqual(m[c * 4 + r], rows[r][c])

    def test_frame_count_rounds_up_and_ignores_float_noise(self):
        self.assertEqual(frame_count(30, 1), 30)
        self.assertEqual(frame_count(24, 0.1), 3)  # 2.4 frames: the last is shown shorter
        self.assertEqual(frame_count(10, 0.3), 3)  # 0.3 * 10 = 3.0000000000000004


if __name__ == "__main__":
    unittest.main()
