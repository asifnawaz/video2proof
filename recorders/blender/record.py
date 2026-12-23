"""Writes a film from an open Blender scene.

    blender -b scene.blend -P record.py -- OUT.jsonl [--fps N] [--from S] [--to S] [--size WxH] [--camera NAME]

For every frame of the scene range it sets the frame, reads the evaluated scene, and writes one sample:
the camera (with its projection and depth of field), every mesh-like object (bounds of the evaluated object, and
the triangles of plain meshes up to a vertex budget), materials, lights, and armatures with their joint limits.
Blender is Z up, so the header says up [0, 0, 1].

What it does not do: shader nodes beyond "lit, emissive, textured", volumes, particles, geometry nodes beyond
their bounds, or the pixels. Tested in Blender 5.2.2 LTS, where test/real_blender_scene.py compares the boxes with rendered
pixels. The branches for Blender 4.x are written from its API and were only run against a stand-in for bpy (see test/).
"""
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "python"))
sys.dont_write_bytecode = True  # leave no __pycache__ beside film.py
from film import NAME, Film, mat4_from_rows, frame_count  # noqa: E402

VERTEX_BUDGET = 5000
MESH_LIKE = ("MESH", "CURVE", "SURFACE", "META", "FONT")
LIT_NODES = {"BSDF_PRINCIPLED", "BSDF_DIFFUSE", "BSDF_GLOSSY", "BSDF_TOON", "BSDF_GLASS", "BSDF_TRANSLUCENT", "BSDF_SHEEN", "BSDF_VELVET", "BSDF_HAIR", "BSDF_REFRACTION", "SUBSURFACE_SCATTERING"}
LIGHT_KINDS = {"SUN": "directional", "POINT": "point", "SPOT": "spot", "AREA": "area"}


def srgb_byte(lin):
    lin = min(1.0, max(0.0, lin))
    return round(255 * (12.92 * lin if lin <= 0.0031308 else 1.055 * lin ** (1 / 2.4) - 0.055))


def rows(m):
    return [[m[r][c] for c in range(4)] for r in range(4)]


def rigid_columns(m, notes, label):
    """The matrix with the scale taken out of its three axes (a film view must be a rotation and a translation)."""
    r = rows(m)
    out = [row[:] for row in r]
    scaled = False
    for c in range(3):
        n = math.sqrt(sum(r[i][c] ** 2 for i in range(3)))
        if n < 1e-12:
            raise ValueError("%s has a zero scale in its world matrix" % label)
        if abs(n - 1) > 1e-6:
            scaled = True
        for i in range(3):
            out[i][c] = r[i][c] / n
    if scaled:
        notes.add("%s has a scale in its world matrix: the film uses it without the scale" % label)
    return out


def inverse_rigid(r):
    """Inverse of a rotation plus translation given as rows."""
    t = [r[0][3], r[1][3], r[2][3]]
    out = [[r[c][i] for c in range(3)] + [0.0] for i in range(3)] + [[0.0, 0.0, 0.0, 1.0]]
    for i in range(3):
        out[i][3] = -sum(out[i][c] * t[c] for c in range(3))
    return out


def box_of(corners):
    xs, ys, zs = ([c[i] for c in corners] for i in range(3))
    return [[min(xs), min(ys), min(zs)], [max(xs), max(ys), max(zs)]]


def basename(path):
    p = (path or "").replace("\\", "/").split("/")[-1]
    return p or None


def shape_box(obj, dg):
    """The bounds of the object as it is drawn, in its own space. The box that Blender keeps for an object with a
    subdivision modifier is that of the shape before it, so shapes with modifiers are measured point by point."""
    ev = obj.evaluated_get(dg)
    if obj.type == "MESH" and obj.modifiers and hasattr(ev, "to_mesh"):
        mesh = ev.to_mesh()
        try:
            if len(mesh.vertices):
                flat = [0.0] * (3 * len(mesh.vertices))
                mesh.vertices.foreach_get("co", flat)
                return [[min(flat[i::3]) for i in range(3)], [max(flat[i::3]) for i in range(3)]]
        finally:
            ev.to_mesh_clear()
    return box_of([tuple(c) for c in ev.bound_box])


class Recorder:
    def __init__(self, bpy, opts):
        self.bpy, self.opts = bpy, opts
        self.notes = set()
        self.ids = {}
        self.mesh_ids = {}
        self.mat_ids = {}
        self.last = {}
        self.last_lights = None
        self.last_rigs = {}
        self.bounds0 = {}
        self.moved = set()
        self.defs = []
        self.node_lines = {}

    # ---------- setup ----------
    def scene_info(self):
        """Scene rate and range, and the rate and number of the samples. Time is converted with the scene rate; the
        output rate only says how often a sample is taken."""
        scene = self.bpy.context.scene
        r = scene.render
        scene_fps = float(r.fps / (r.fps_base or 1.0))
        fps = float(self.opts.get("fps") or scene_fps)
        pct = (r.resolution_percentage or 100) / 100.0
        size = self.opts.get("size") or [round(r.resolution_x * pct), round(r.resolution_y * pct)]
        total = (scene.frame_end - scene.frame_start + 1) / scene_fps  # seconds of the scene
        t0 = max(0.0, float(self.opts.get("from") or 0.0))
        t1 = min(total, float(self.opts["to"])) if self.opts.get("to") is not None else total
        n = frame_count(fps, t1 - t0) if t1 > t0 else 0
        if n < 1:
            raise ValueError("the range from %s to %s has no frames: the scene runs for %.3f s (frames %d to %d at %g fps)" % (self.opts.get("from"), self.opts.get("to"), total, scene.frame_start, scene.frame_end, scene_fps))
        return scene, scene_fps, fps, size, t0, n

    def run(self):
        scene, scene_fps, fps, size, t0, n = self.scene_info()
        self.show(scene)
        try:
            return self.samples(scene, scene_fps, fps, size, t0, n)
        finally:
            for thing in self.shown:
                thing.hide_viewport = True

    def show(self, scene):
        """What is hidden in the viewport only is in the render, but Blender does not evaluate it here. It is shown while
        the film is written and hidden again after that. Also finds the objects of the collections that are rendered."""
        self.shown, layer = [], getattr(self.bpy.context, "view_layer", None)
        top = getattr(layer, "layer_collection", None)
        self.rendered = None if top is None else set()

        def walk(lc):
            if lc.exclude or lc.collection.hide_render:
                return
            if lc.collection.hide_viewport:
                lc.collection.hide_viewport = False
                self.shown.append(lc.collection)
            self.rendered.update(o.name for o in lc.collection.objects)
            for child in lc.children:
                walk(child)

        if top is not None:
            walk(top)
        for o in scene.objects:
            if getattr(o, "hide_viewport", False) and self.is_rendered(o):
                o.hide_viewport = False
                self.shown.append(o)

    def is_rendered(self, obj):
        return not getattr(obj, "hide_render", False) and (self.rendered is None or obj.name in self.rendered)

    def samples(self, scene, scene_fps, fps, size, t0, n):
        bpy = self.bpy
        film = Film(size, fps, n / fps, delta=True, clip_z="neg_one_one", up=[0, 0, 1], recorder=NAME + " blender",
                    metres_per_unit=float(getattr(scene.unit_settings, "scale_length", 1.0) or 1.0))
        self.film = film
        for k in range(n):
            # sample k is at film time k / fps, which is scene time t0 + k / fps; a frame between two scene frames is set with a subframe
            f = scene.frame_start + (t0 + k / fps) * scene_fps
            whole = math.floor(f + 1e-9)
            scene.frame_set(whole, subframe=max(0.0, f - whole))
            dg = bpy.context.evaluated_depsgraph_get()
            state = {"camera": self.camera(scene, dg, size)}
            nodes, rigs = {}, {}
            for obj in self.node_objects(scene):
                nid = self.define_node(obj, dg)
                st = self.node_state(obj, nid, dg)
                key = repr(st)
                if self.last.get(nid) != key:
                    self.last[nid] = key
                    nodes[nid] = st
            for obj in scene.objects:
                if obj.type == "ARMATURE":
                    self.rig(obj, dg, rigs)
            lights = self.lights(scene)
            if lights != self.last_lights:
                self.last_lights = lights
                state["lights"] = lights
            if nodes:
                state["nodes"] = nodes
            if rigs:
                state["rigs"] = rigs
            film.sample(k / fps, **state)
        # a mesh whose bounds moved during the film is not a fixed shape
        for nid in self.moved:
            self.node_lines[nid].pop("mesh", None)
        for kind, line in self.defs:
            film.define(kind, **line)
        if self.notes:
            film.header["ext"] = {"recorder_notes": sorted(self.notes)}
        return film

    # ---------- camera ----------
    def camera(self, scene, dg, size):
        name = self.opts.get("camera")
        if name:
            try:
                obj = self.bpy.data.objects[name]
            except (KeyError, TypeError):
                raise ValueError("no object named %r in the scene. Name a camera object with --camera" % name)
            if obj.type != "CAMERA":
                raise ValueError("the object %r is a %s, not a camera" % (name, obj.type.lower()))
        else:
            obj = scene.camera
        if obj is None:
            raise ValueError("the scene has no camera. Set one in the scene, or pass --camera NAME")
        ev = obj.evaluated_get(dg)
        data = obj.data
        view = mat4_from_rows(inverse_rigid(rigid_columns(ev.matrix_world, self.notes, 'camera "%s"' % obj.name)))
        proj = mat4_from_rows(obj.calc_matrix_camera(dg, x=size[0], y=size[1]))
        cam = {"id": obj.name, "view": view, "proj": proj, "near": float(data.clip_start), "far": float(data.clip_end)}
        dof = getattr(data, "dof", None)
        if dof is not None and dof.use_dof:
            focus = float(dof.focus_distance)
            fo = getattr(dof, "focus_object", None)
            if fo is not None:
                a, b = ev.matrix_world, fo.matrix_world
                target = [b[i][3] for i in range(3)]
                bone = getattr(dof, "focus_subtarget", "")
                if bone and fo.type == "ARMATURE" and bone in fo.pose.bones:
                    m = self._mul(b, fo.evaluated_get(dg).pose.bones[bone].matrix)
                    target = [m[i][3] for i in range(3)]
                # Blender measures along the line of sight, not straight to the object
                size_z = math.sqrt(sum(a[i][2] ** 2 for i in range(3)))
                focus = abs(sum((a[i][3] - target[i]) * a[i][2] for i in range(3))) / size_z
            fit = getattr(data, "sensor_fit", "AUTO")
            if fit == "VERTICAL":
                sensor_h = float(data.sensor_height)
            elif fit == "HORIZONTAL" or (fit == "AUTO" and size[0] >= size[1]):
                sensor_h = float(data.sensor_width) * size[1] / size[0]
            else:
                sensor_h = float(data.sensor_width)
            cam["lens"] = {"focus": focus, "focal_mm": float(data.lens), "f_number": float(dof.aperture_fstop), "sensor_height_mm": sensor_h}
        return cam

    # ---------- objects ----------
    def node_objects(self, scene):
        meshes = [o for o in scene.objects if o.type in MESH_LIKE]
        keep = {id(o): o for o in meshes}
        for o in meshes:  # parents of shapes are groups: a name to point at
            p = o.parent
            while p is not None:
                keep.setdefault(id(p), p)
                p = p.parent
        # parents before children
        out, seen = [], set()

        def place(o):
            if id(o) in seen:
                return
            if o.parent is not None:
                place(o.parent)
            seen.add(id(o))
            out.append(o)

        for o in keep.values():
            place(o)
        return out

    def define_node(self, obj, dg):
        if id(obj) in self.ids:
            return self.ids[id(obj)]
        nid = obj.name
        self.ids[id(obj)] = nid
        line = {"id": nid}
        if obj.parent is not None:
            line["parent"] = obj.parent.name
        if obj.type in MESH_LIKE:
            line["bounds"] = shape_box(obj, dg)
            self.bounds0[nid] = line["bounds"]
            plain = obj.type == "MESH" and not obj.modifiers and not getattr(obj.data, "shape_keys", None) and not (obj.parent is not None and obj.parent.type == "ARMATURE")
            if plain:
                mesh = self.define_mesh(obj)
                if mesh:
                    line["mesh"] = mesh
            mat = self.define_material(obj)
            if mat:
                line["material"] = mat
        self.node_lines[nid] = line
        self.defs.append(("node", line))
        return nid

    def define_mesh(self, obj):
        data = obj.data
        key = data.name
        if key in self.mesh_ids:
            return self.mesh_ids[key]
        if len(data.vertices) > VERTEX_BUDGET or len(data.vertices) == 0:
            self.mesh_ids[key] = None
            if len(data.vertices) > VERTEX_BUDGET:
                self.notes.add("a mesh over the vertex budget is recorded by its bounds only")
            return None
        data.calc_loop_triangles()
        mid = "mesh:" + key
        self.defs.append(("mesh", {"id": mid, "positions": [tuple(v.co) for v in data.vertices], "triangles": [tuple(t.vertices) for t in data.loop_triangles]}))
        self.mesh_ids[key] = mid
        return mid

    def node_state(self, obj, nid, dg):
        st = {"world": mat4_from_rows(obj.matrix_world)}
        if not self.is_rendered(obj):
            st["visible"] = False
        if obj.type in MESH_LIKE:
            b = shape_box(obj, dg)
            line, b0 = self.node_lines[nid], self.bounds0[nid]
            moved = any(abs(x - y) > 1e-9 for p, q in zip(b, b0) for x, y in zip(p, q))
            if moved or "mesh" not in line:
                # a shape that can change (modifiers, shape keys, armature) is written by its bounds in every pose
                st["bounds"], st["deformed"] = b, True
            if moved:
                self.moved.add(nid)
        return st

    # ---------- materials ----------
    def define_material(self, obj):
        mats = [s.material for s in getattr(obj, "material_slots", []) if s.material is not None]
        if not mats:
            return None
        key = tuple(m.name for m in mats)
        if key in self.mat_ids:
            return self.mat_ids[key]
        mid = "+".join(key)
        line = {"id": mid, "lit": False}
        textures = []
        for m in mats:
            info = self.material_info(m)
            line["lit"] = line["lit"] or info["lit"]
            for k in ("emissive", "transparent", "double_sided", "holes"):
                if info.get(k):
                    line[k] = True
            if "color" not in line and info.get("color"):
                line["color"] = info["color"]
            textures += info["textures"]
        if textures:
            line["textures"] = textures
        self.defs.append(("material", line))
        self.mat_ids[key] = mid
        return mid

    def modern(self):
        """5.0 made every material and world node based; use_nodes is deprecated"""
        return tuple(getattr(getattr(self.bpy, "app", None), "version", (0, 0, 0))) >= (5, 0, 0)

    def material_info(self, m):
        info = {"lit": True, "textures": [], "double_sided": not getattr(m, "use_backface_culling", False)}
        dc = list(getattr(m, "diffuse_color", (0.8, 0.8, 0.8, 1.0)))
        info["color"] = [srgb_byte(dc[0]), srgb_byte(dc[1]), srgb_byte(dc[2]), dc[3] if len(dc) > 3 else 1.0]
        method = getattr(m, "surface_render_method", None)  # Blender 4.2 and later: DITHERED (opaque) or BLENDED
        if method == "BLENDED" or (method is None and getattr(m, "blend_method", "OPAQUE") == "BLEND"):
            info["transparent"] = True
        elif method is None and getattr(m, "blend_method", "OPAQUE") in ("CLIP", "HASHED"):
            info["holes"] = True
        tree = getattr(m, "node_tree", None)
        if tree is not None and (self.modern() or getattr(m, "use_nodes", False)):
            kinds = {n.type for n in tree.nodes}
            info["lit"] = bool(kinds & LIT_NODES)
            cut_out = "BSDF_TRANSPARENT" in kinds  # alpha from a picture, or a mix with nothing: some parts are not there
            for n in tree.nodes:
                if n.type == "BSDF_PRINCIPLED":
                    bc = n.inputs["Base Color"]
                    if not bc.is_linked:
                        c = list(bc.default_value)
                        info["color"] = [srgb_byte(c[0]), srgb_byte(c[1]), srgb_byte(c[2]), c[3] if len(c) > 3 else 1.0]
                    al = n.inputs.get("Alpha")
                    if al is not None and al.is_linked:
                        cut_out = True
                    elif al is not None and al.default_value < 1.0:
                        info["transparent"] = True
                    es, ec = n.inputs.get("Emission Strength"), n.inputs.get("Emission Color")
                    if es is not None and ec is not None and (es.is_linked or ec.is_linked or (es.default_value > 0 and any(v > 0 for v in list(ec.default_value)[:3]))):
                        info["emissive"] = True
                elif n.type == "EMISSION":
                    s = n.inputs.get("Strength")
                    if s is not None and (s.is_linked or s.default_value > 0):
                        info["emissive"] = True
                elif n.type == "TEX_IMAGE":
                    img = n.image
                    if img is None:
                        info["textures"].append({"slot": "image", "name": n.name, "loaded": False})
                    else:
                        path = self.bpy.path.abspath(img.filepath) if img.filepath else ""
                        loaded = img.packed_file is not None or img.source == "GENERATED" or (bool(path) and os.path.exists(path))
                        info["textures"].append({"slot": "image", "name": basename(img.filepath) or img.name, "loaded": bool(loaded)})
            if cut_out and not info.get("transparent"):
                info["holes"] = True
        return info

    # ---------- lights ----------
    def lights(self, scene):
        out = []
        for o in scene.objects:
            if o.type != "LIGHT" or not self.is_rendered(o):
                continue
            kind = LIGHT_KINDS.get(o.data.type)
            if kind is None:
                continue
            c = list(o.data.color)
            out.append({"id": o.name, "kind": kind, "intensity": float(o.data.energy), "color": [srgb_byte(v) / 255 for v in c[:3]], "world": mat4_from_rows(o.matrix_world)})
        w = getattr(scene, "world", None)
        if w is not None and (self.modern() or getattr(w, "use_nodes", False)) and w.node_tree is not None:
            for n in w.node_tree.nodes:
                if n.type == "BACKGROUND":
                    c = n.inputs.get("Color")
                    black = c is not None and not c.is_linked and not any(v > 0 for v in list(c.default_value)[:3])
                    out.append({"id": "world", "kind": "environment", "intensity": 0.0 if black else float(n.inputs["Strength"].default_value)})
                    break
        return out

    # ---------- armatures ----------
    def rig(self, obj, dg, rigs):
        bones = list(obj.pose.bones)
        rid = obj.name
        if rid not in self.last_rigs:
            order, placed = [], set()

            def place(pb):
                if pb.name in placed:
                    return
                if pb.parent is not None:
                    place(pb.parent)
                placed.add(pb.name)
                order.append(pb)

            for pb in bones:
                place(pb)
            index = {pb.name: i for i, pb in enumerate(order)}
            joints = []
            for pb in order:
                local = pb.bone.matrix_local
                j = {"name": pb.name}
                if pb.parent is not None:
                    j["parent"] = index[pb.parent.name]
                    j["rest"] = mat4_from_rows(self._mul(self._inv(pb.parent.bone.matrix_local), local))
                else:
                    j["rest"] = mat4_from_rows(local)
                lim = self.limit_of(pb)
                if lim:
                    j["limit"] = lim
                joints.append(j)
            self.defs.append(("rig", {"id": rid, "joints": joints}))
            self.last_rigs[rid] = (None, [pb.name for pb in order])
        ev = obj.evaluated_get(dg)
        world = ev.matrix_world
        worlds = [mat4_from_rows(self._mul(world, ev.pose.bones[name].matrix)) for name in self.last_rigs[rid][1]]
        if self.last_rigs[rid][0] != worlds:
            self.last_rigs[rid] = (worlds, self.last_rigs[rid][1])
            rigs[rid] = worlds
        return rid

    @staticmethod
    def _mul(a, b):
        return [[sum(a[r][k] * b[k][c] for k in range(4)) for c in range(4)] for r in range(4)]

    @staticmethod
    def _inv(m):
        return m.inverted()

    def limit_of(self, pb):
        """A single free axis with the other two locked at zero: twist about that axis. Anything else is left out."""
        free = []
        lim = {}
        for c in getattr(pb, "constraints", []):
            if c.type == "LIMIT_ROTATION":
                for a in "xyz":
                    if getattr(c, "use_limit_" + a):
                        lim[a] = (math.degrees(getattr(c, "min_" + a)), math.degrees(getattr(c, "max_" + a)))
        if not lim and getattr(pb, "use_ik_limit_x", None) is not None:
            for a in "xyz":
                if getattr(pb, "use_ik_limit_" + a):
                    lim[a] = (math.degrees(getattr(pb, "ik_min_" + a)), math.degrees(getattr(pb, "ik_max_" + a)))
        if not lim:
            return None
        for a in "xyz":
            lo, hi = lim.get(a, (-180.0, 180.0))
            if not (abs(lo) < 1e-6 and abs(hi) < 1e-6):
                free.append((a, lo, hi))
        if len(free) == 1 and set(lim) == set("xyz"):
            a, lo, hi = free[0]
            return {"axis": [1.0 if a == "x" else 0.0, 1.0 if a == "y" else 0.0, 1.0 if a == "z" else 0.0], "twist_deg": [round(lo, 4), round(hi, 4)], "swing_deg": 0.0}
        self.notes.add("a joint limit on more than one axis is not written (the format limit is one twist axis)")
        return None


def parse_args(argv):
    if "--" in argv:
        argv = argv[argv.index("--") + 1:]
    if not argv or argv[0].startswith("--"):
        raise SystemExit("usage: blender -b scene.blend -P record.py -- OUT.jsonl [--fps N] [--from S] [--to S] [--size WxH] [--camera NAME]")
    out, o, i = argv[0], {}, 1
    while i < len(argv):
        k = argv[i]
        if k not in ("--fps", "--from", "--to", "--size", "--camera") or i + 1 >= len(argv):
            raise SystemExit("unknown or incomplete option %r" % k)
        v = argv[i + 1]
        if k == "--size":
            try:
                w, h = v.lower().split("x")
                o["size"] = [int(w), int(h)]
            except ValueError:
                raise SystemExit("--size takes WxH, like 1920x1080")
        elif k == "--camera":
            o["camera"] = v
        else:
            o[k[2:]] = float(v)
        i += 2
    return out, o


def record_scene(bpy, opts):
    """Returns the Film. bpy is the module (or a stand-in with the same shape)."""
    return Recorder(bpy, opts).run()


def main():
    import bpy  # only inside Blender

    out, opts = parse_args(sys.argv)
    film = record_scene(bpy, opts)
    film.save(out)
    print("%s: wrote %d frames to %s" % (NAME, len(film.samples), os.path.basename(out)))


if __name__ == "__main__":
    main()
