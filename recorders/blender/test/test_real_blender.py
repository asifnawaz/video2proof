"""Runs real_blender_scene.py in a real Blender: the recorded boxes against rendered pixels. Skipped when there is none.
Set VIDEO2PROOF_BLENDER to the program, or have `blender` on the PATH."""
import os
import shutil
import subprocess
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
BLENDER = os.environ.get("VIDEO2PROOF_BLENDER") or shutil.which("blender")


class RealBlender(unittest.TestCase):
    @unittest.skipUnless(BLENDER, "no Blender found: put it on the PATH or set VIDEO2PROOF_BLENDER to the program")
    def test_boxes_agree_with_rendered_pixels(self):
        with tempfile.TemporaryDirectory() as folder:
            film = os.path.join(folder, "blender.jsonl")
            r = subprocess.run([BLENDER, "--factory-startup", "-b", "--python-exit-code", "1", "-P", os.path.join(HERE, "real_blender_scene.py"), "--", film], capture_output=True, text=True, env={**os.environ, "PYTHONDONTWRITEBYTECODE": "1"})
            said = r.stdout + r.stderr
            self.assertEqual(r.returncode, 0, said[-3000:])
            print(next(line for line in said.splitlines() if "boxes compared" in line))
            binary = os.environ.get("VIDEO2PROOF_BIN")
            if binary:
                c = subprocess.run([binary, "check", film], capture_output=True, text=True)
                self.assertEqual(c.returncode, 1, c.stdout + c.stderr)
                self.assertEqual([line.split()[1] for line in c.stdout.splitlines() if line.startswith("FAIL ") and " s " in line], ["texture.missing"], c.stdout)


if __name__ == "__main__":
    unittest.main()
