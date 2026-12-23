import json
import os
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, ".."))
import fake_bpy  # noqa: E402
import record  # noqa: E402


def film_lines(sc=None, **opts):
    bpy = fake_bpy.Bpy(sc or fake_bpy.make_scene())
    return [json.loads(l) for l in record.record_scene(bpy, opts).to_jsonl().splitlines()]


class RecordTests(unittest.TestCase):
    def test_header_and_frames(self):
        L = film_lines()
        h = L[0]
        self.assertEqual((h["size"], h["fps"], h["sampling"], h["up"], h["delta"]), ([1920, 1080], 24.0, "frames", [0, 0, 1], True))
        self.assertAlmostEqual(h["duration"], 6 / 24)
        self.assertEqual(L[-1]["samples"], 6)
        ts = [l["t"] for l in L if l["type"] == "sample"]
        self.assertEqual(ts[0], 0)
        self.assertAlmostEqual(ts[1], 1 / 24, places=9)

    def test_camera_view_is_the_inverse_of_the_camera_and_proj_near_matches(self):
        s = [l for l in film_lines() if l["type"] == "sample"][0]["camera"]
        # camera at (0,-8,2): the view moves the world by minus that, after turning
        self.assertEqual(s["id"], "Camera")
        self.assertEqual(len(s["view"]), 16)
        self.assertAlmostEqual(s["proj"][14], 2 * 100 * 0.1 / (0.1 - 100), places=5)
        self.assertEqual(s["lens"]["focal_mm"], 50.0)
        self.assertAlmostEqual(s["lens"]["sensor_height_mm"], 36.0 * 1080 / 1920)

    def test_plain_mesh_is_written_whole_and_a_modified_mesh_by_bounds(self):
        L = film_lines()
        nodes = {l["id"]: l for l in L if l["type"] == "node"}
        self.assertIn("mesh", nodes["Cube"])
        self.assertEqual(nodes["Cube"]["parent"], "Stage")
        self.assertNotIn("mesh", nodes["Blob"])
        self.assertNotIn("mesh", nodes["Stage"])
        last = [l for l in L if l["type"] == "sample"][-1]["nodes"]["Blob"]
        self.assertTrue(last["deformed"])
        self.assertAlmostEqual(last["bounds"][1][0], 1.5)

    def test_delta_writes_only_what_moved(self):
        S = [l for l in film_lines() if l["type"] == "sample"]
        self.assertIn("Wall", S[0]["nodes"])
        self.assertNotIn("Wall", S[1]["nodes"])
        self.assertIn("lights", S[0])
        self.assertNotIn("lights", S[1])
        self.assertAlmostEqual(S[2]["nodes"]["Cube"]["world"][12], 1.0)

    def test_matrices_are_column_major(self):
        S = [l for l in film_lines() if l["type"] == "sample"]
        w = S[0]["nodes"]["Wall"]["world"]
        self.assertEqual(w[12:15], [0, 3, 0])  # translation is numbers 13, 14, 15

    def test_material_missing_texture_and_lit(self):
        m = [l for l in film_lines() if l["type"] == "material"][0]
        self.assertTrue(m["lit"])
        self.assertEqual(m["textures"], [{"slot": "image", "name": "clay.png", "loaded": False}])
        self.assertEqual(m["color"][:3], [231, 124, 89])  # linear 0.8, 0.2, 0.1 to sRGB

    def test_material_with_holes_is_marked_and_a_plain_one_is_not(self):
        def materials(method):
            sc = fake_bpy.make_scene()
            for o in sc.objects:
                for slot in getattr(o, "material_slots", []):
                    if slot.material:
                        slot.material.blend_method = method
            found = [l for l in film_lines(sc) if l["type"] == "material"]
            self.assertTrue(found)
            return found

        for method in ("CLIP", "HASHED"):
            self.assertTrue(all(m.get("holes") is True for m in materials(method)), method)
        self.assertFalse(any(m.get("holes") for m in materials("OPAQUE")))
        self.assertFalse(any(m.get("holes") for m in materials("BLEND")))

    def test_alpha_from_a_picture_is_holes_and_an_even_alpha_is_see_through(self):
        def material(alpha):
            sc = fake_bpy.make_scene()
            cube = next(o for o in sc.objects if o.name == "Cube")
            next(n for n in cube.material_slots[0].material.node_tree.nodes if n.type == "BSDF_PRINCIPLED").inputs["Alpha"] = alpha
            m = [l for l in film_lines(sc) if l["type"] == "material"][0]
            return m.get("holes"), m.get("transparent")

        linked = fake_bpy.Socket(1.0)
        linked.is_linked = True
        self.assertEqual(material(linked), (True, None))
        self.assertEqual(material(fake_bpy.Socket(0.5)), (None, True))

    def test_focus_on_an_object_is_measured_along_the_line_of_sight(self):
        sc = fake_bpy.make_scene()
        target = fake_bpy.Obj("Target", "EMPTY")
        target.matrix_world = fake_bpy.Matrix.translation(6, 0, 2)  # 8 ahead of the camera and 6 to the side
        dof = sc.camera.data.dof
        dof.use_dof, dof.focus_object = True, target
        S = [l for l in film_lines(sc) if l["type"] == "sample"]
        self.assertAlmostEqual(S[0]["camera"]["lens"]["focus"], 8.0)

    def test_only_what_is_hidden_from_the_render_is_not_drawn(self):
        sc = fake_bpy.make_scene()
        by = {o.name: o for o in sc.objects}
        by["Cube"].hide_viewport = True
        by["Wall"].hide_render = True
        S = [l for l in film_lines(sc) if l["type"] == "sample"]
        self.assertEqual((S[0]["nodes"]["Cube"].get("visible"), S[0]["nodes"]["Wall"].get("visible")), (None, False))
        self.assertTrue(by["Cube"].hide_viewport, "hidden again after the film")

    def test_lights_and_rig_with_limit_and_parent_first(self):
        L = film_lines()
        lights = [l for l in L if l["type"] == "sample"][0]["lights"]
        self.assertEqual([x["kind"] for x in lights], ["point", "directional"])
        rig = [l for l in L if l["type"] == "rig"][0]
        self.assertEqual([j["name"] for j in rig["joints"]], ["pelvis", "knee"])
        self.assertEqual(rig["joints"][1]["parent"], 0)
        self.assertEqual(rig["joints"][1]["limit"], {"axis": [1.0, 0.0, 0.0], "twist_deg": [0.0, 140.0], "swing_deg": 0.0})
        self.assertEqual(rig["joints"][1]["rest"][12:15], [0, 0, -1])
        s = [l for l in L if l["type"] == "sample"]
        self.assertEqual(len(s[3]["rigs"]["Rig"]), 2)
        self.assertEqual(s[3]["rigs"]["Rig"][0][12], -3.0)

    def test_fps_override_takes_every_other_scene_frame_and_keeps_the_scene_duration(self):
        L = film_lines(fps=12)
        S = [l for l in L if l["type"] == "sample"]
        self.assertEqual(L[0]["fps"], 12.0)
        self.assertAlmostEqual(L[0]["duration"], 0.25)  # 6 scene frames at 24 fps is a quarter of a second, not half
        self.assertEqual(len(S), 3)
        self.assertAlmostEqual(S[1]["t"], 1 / 12, places=9)
        # sample 1 is scene frame 3 (frame_start 1 + 2): the cube is at 0.5 * (3 - 1) = 1.0
        self.assertAlmostEqual(S[1]["nodes"]["Cube"]["world"][12], 1.0)

    def test_from_and_to_are_scene_seconds_and_fractions_use_a_subframe(self):
        L = film_lines(fps=48, **{"to": 0.125})  # 3 scene frames, sampled at 48 fps: 6 samples
        S = [l for l in L if l["type"] == "sample"]
        self.assertEqual(len(S), 6)
        self.assertAlmostEqual(S[1]["nodes"]["Cube"]["world"][12], 0.25)  # frame 1.5
        L = film_lines(**{"from": 0.0625})  # 1.5 frames in: 4.5 frames left, written as 5 samples
        self.assertEqual(L[-1]["samples"], 5)

    def test_range_options_and_errors(self):
        L = film_lines(**{"from": 0.0, "to": 0.125})
        self.assertEqual(L[-1]["samples"], 3)
        with self.assertRaisesRegex(ValueError, "no frames"):
            film_lines(**{"from": 5.0})
        sc = fake_bpy.make_scene()
        sc.camera = None
        with self.assertRaisesRegex(ValueError, "no camera"):
            film_lines(sc)

    def test_scaled_camera_is_written_without_the_scale_and_says_so(self):
        sc = fake_bpy.make_scene()
        m = sc.camera.matrix_world
        for r in range(3):
            m.rows[r][0] *= 2
        L = film_lines(sc)
        self.assertIn("scale", L[0]["ext"]["recorder_notes"][0])

    def test_unknown_and_wrong_camera_names_say_what_is_wrong(self):
        with self.assertRaisesRegex(ValueError, "no object named 'Nope'"):
            film_lines(camera="Nope")
        with self.assertRaisesRegex(ValueError, "is a mesh, not a camera"):
            film_lines(camera="Cube")

    def test_args(self):
        self.assertEqual(record.parse_args(["blender", "-b", "--", "o.jsonl", "--fps", "30", "--size", "640x360"]), ("o.jsonl", {"fps": 30.0, "size": [640, 360]}))
        with self.assertRaises(SystemExit):
            record.parse_args(["x", "--", "o.jsonl", "--bogus", "1"])

    def test_reader_accepts_the_film(self):
        binary = os.environ.get("VIDEO2PROOF_BIN")
        if not binary:
            self.skipTest("VIDEO2PROOF_BIN is not set")
        path = os.path.join(tempfile.mkdtemp(), "blender.jsonl")
        fake = fake_bpy.Bpy(fake_bpy.make_scene())
        record.record_scene(fake, {}).save(path)
        r = subprocess.run([binary, "check", path], capture_output=True, text=True)
        self.assertIn(r.returncode, (0, 1), r.stderr + r.stdout)


if __name__ == "__main__":
    unittest.main()
