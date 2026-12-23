"""Builds a small scene in a real Blender, records it with record.py, renders every object on its own and compares the
recorded boxes with the pixels. Run inside Blender (test_real_blender.py does it when it finds one):

    blender --factory-startup -b --python-exit-code 1 -P recorders/blender/test/real_blender_scene.py -- OUT.jsonl

The scene: a keyframed cube with a texture that does not exist, a child parented to it, a plain wall, a camera that moves
and changes its lens and focuses on an object, a sun, a lamp that goes out, a tube bent by an armature with a one-axis
limit, leaves cut out by alpha (clipped and dithered), a blended pane, a curved modifier, a text, an object that is hidden
in the viewport only and one in a collection that is not rendered. The render is Cycles on the processor, 640 x 360.
"""
import json
import math
import os
import sys
import tempfile

import bpy

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))
sys.dont_write_bytecode = True  # compiled files hold the paths of the machine
import record  # noqa: E402

out = sys.argv[sys.argv.index("--") + 1]
W, H, LAST = 640, 360, 13

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
r = scene.render
r.fps = 24
r.resolution_x, r.resolution_y, r.resolution_percentage = W, H, 100
scene.frame_start, scene.frame_end = 1, LAST


def link(obj, to=None):
    (to or scene.collection).objects.link(obj)
    return obj


def keys(thing, path, first, last):
    for frame, value in ((1, first), (LAST, last)):
        setattr(thing, path, value)
        thing.keyframe_insert(path, frame=frame)


def material(name, color=(0.5, 0.5, 0.5, 1.0)):
    m = bpy.data.materials.new(name)
    if bpy.app.version < (5, 0, 0):
        m.use_nodes = True
    m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = color
    return m, m.node_tree, m.node_tree.nodes["Principled BSDF"]


def cube(name, size, at, to=None):
    bpy.ops.mesh.primitive_cube_add(size=1)
    o = bpy.context.active_object
    o.name = name
    for v in o.data.vertices:
        v.co = [c * s for c, s in zip(v.co, size)]
    o.location = at
    if to is not None:
        for c in list(o.users_collection):
            c.objects.unlink(o)
        to.objects.link(o)
    return o


def pane(name, at, size=1.6):
    bpy.ops.mesh.primitive_plane_add(size=size, rotation=(math.radians(90), 0, 0), location=at)
    o = bpy.context.active_object
    o.name = name
    return o


# an animated cube with a material whose image file is not there, and a child that turns on it
box = cube("Cube", (1.2, 1.2, 1.2), (0, 0, 0))
clay, tree, bsdf = material("Clay", (0.8, 0.2, 0.1, 1.0))
tex = tree.nodes.new("ShaderNodeTexImage")
img = bpy.data.images.new("clay_missing", 4, 4)
img.source = "FILE"
img.filepath = "//textures/clay_missing.png"
tex.image = img
box.data.materials.append(clay)
keys(box, "location", (-3.5, 0, 1), (-1.5, 0.5, 1.4))
keys(box, "rotation_euler", (0, 0, 0), (0.3, 0, 0.9))
box.scale = (1, 1, 1.3)
child = cube("Child", (0.5, 0.5, 0.8), (0, 0, 1.1))
child.parent = box
keys(child, "rotation_euler", (0, 0, 0), (0, 1.0, 0))

cube("Wall", (9, 0.2, 0.6), (0, 4, 4.2))

# a tube of rings bent by an armature: the knee is keyed to 90 degrees and its limit stops it at 60
arm_data = bpy.data.armatures.new("RigData")
arm = link(bpy.data.objects.new("Rig", arm_data))
bpy.context.view_layer.objects.active = arm
bpy.ops.object.mode_set(mode="EDIT")
hip = arm_data.edit_bones.new("hip")
hip.head, hip.tail = (0, 0, 0), (0, 0, 1)
knee = arm_data.edit_bones.new("knee")
knee.head, knee.tail, knee.parent = (0, 0, 1), (0, 0, 2), hip
bpy.ops.object.mode_set(mode="POSE")
pb = arm.pose.bones["knee"]
con = pb.constraints.new("LIMIT_ROTATION")
con.owner_space = "LOCAL"
con.use_limit_x = con.use_limit_y = con.use_limit_z = True
con.max_x = math.radians(60)
pb.rotation_mode = "XYZ"
keys(pb, "rotation_euler", (0, 0, 0), (math.radians(90), 0, 0))
bpy.ops.object.mode_set(mode="OBJECT")
arm.location, arm.rotation_euler = (0.4, 0, 0), (0, 0, math.radians(90))
tube = cube("Leg", (0.4, 0.4, 2), (0, 0, 0))
for v in tube.data.vertices:
    v.co.z += 1
bpy.context.view_layer.objects.active = tube
bpy.ops.object.mode_set(mode="EDIT")
bpy.ops.mesh.select_all(action="SELECT")
bpy.ops.mesh.subdivide(number_cuts=5)
bpy.ops.object.mode_set(mode="OBJECT")
low, high = tube.vertex_groups.new(name="hip"), tube.vertex_groups.new(name="knee")
for v in tube.data.vertices:
    (high if v.co.z > 1 else low).add([v.index], 1.0, "REPLACE")
tube.parent = arm
tube.modifiers.new("Bend", "ARMATURE").object = arm

# two planes of leaves cut out by the alpha of a picture, and a blended pane
leaf = bpy.data.images.new("leaf", 32, 32, alpha=True)
leaf.pixels = [c for y in range(32) for x in range(32) for c in (0.1, 0.6, 0.1, 1.0 if (x - 16) ** 2 + (y - 16) ** 2 < 100 else 0.0)]
leaf.pack()
for name, clip, at in (("Clipped", True, (2.2, 0, 0.9)), ("Dithered", False, (4.0, 0, 0.9))):
    m, tree, bsdf = material(name)
    if hasattr(m, "surface_render_method"):
        m.surface_render_method = "DITHERED"
    else:
        m.blend_method = "CLIP" if clip else "HASHED"
    tex = tree.nodes.new("ShaderNodeTexImage")
    tex.image = leaf
    alpha = tex.outputs["Alpha"]
    if clip:
        cut = tree.nodes.new("ShaderNodeMath")
        cut.operation = "GREATER_THAN"
        tree.links.new(alpha, cut.inputs[0])
        alpha = cut.outputs[0]
    tree.links.new(tex.outputs["Color"], bsdf.inputs["Base Color"])
    tree.links.new(alpha, bsdf.inputs["Alpha"])
    pane(name, at).data.materials.append(m)
fog, tree, bsdf = material("Fog")
bsdf.inputs["Alpha"].default_value = 0.4
if hasattr(fog, "surface_render_method"):
    fog.surface_render_method = "BLENDED"
else:
    fog.blend_method = "BLEND"
pane("Pane", (2.2, 1.5, 2.9), 1.2).data.materials.append(fog)

m, tree, bsdf = material("Mixed")
tex, mix = tree.nodes.new("ShaderNodeTexImage"), tree.nodes.new("ShaderNodeMixShader")
tex.image = leaf
tree.links.new(tex.outputs["Alpha"], mix.inputs[0])
tree.links.new(tree.nodes.new("ShaderNodeBsdfTransparent").outputs[0], mix.inputs[1])
tree.links.new(bsdf.outputs[0], mix.inputs[2])
tree.links.new(mix.outputs[0], tree.nodes["Material Output"].inputs["Surface"])
pane("Mixed", (-5.0, 1, 1.6), 0.9).data.materials.append(m)

# a shape made by a modifier, and a text
stone = cube("Stone", (1.4, 1.4, 1.4), (4.2, 1, 2.9))
stone.modifiers.new("Round", "SUBSURF").levels = 2
stone.modifiers["Round"].render_levels = 2
title = link(bpy.data.objects.new("Title", bpy.data.curves.new("TitleText", "FONT")))
title.data.body = "Next stop"
title.data.extrude = 0.05
title.location, title.rotation_euler = (-1.6, 0, 3.0), (math.radians(90), 0, 0)

# hidden in the viewport only: it is in the render. In a collection that is not rendered: it is not
cube("Ghost", (0.7, 0.7, 0.7), (-4.5, 1, 3.2)).hide_viewport = True
store = bpy.data.collections.new("Store")
scene.collection.children.link(store)
cube("Stored", (0.7, 0.7, 0.7), (-2.9, 1, 3.2), store)
store.hide_render = True

cam_data = bpy.data.cameras.new("Cam")
cam = link(bpy.data.objects.new("Camera", cam_data))
scene.camera = cam
keys(cam, "location", (0, -11, 2.2), (0.8, -11.5, 2.6))
keys(cam, "rotation_euler", (math.radians(88), 0, 0), (math.radians(87), 0.05, 0.05))
keys(cam_data, "lens", 30.0, 34.0)
cam_data.dof.use_dof = True
cam_data.dof.focus_object = box
cam_data.dof.aperture_fstop = 2.8

sun = link(bpy.data.objects.new("Sun", bpy.data.lights.new("Sun", "SUN")))
sun.data.energy = 3.0
sun.rotation_euler = (math.radians(50), 0, math.radians(30))
lamp = link(bpy.data.objects.new("Lamp", bpy.data.lights.new("Lamp", "POINT")))
lamp.location = (2, -4, 5)
keys(lamp.data, "energy", 500.0, 0.0)

# a world without light
scene.world = bpy.data.worlds.new("Night")
if bpy.app.version < (5, 0, 0):
    scene.world.use_nodes = True
next(n for n in scene.world.node_tree.nodes if n.type == "BACKGROUND").inputs["Color"].default_value = (0, 0, 0, 1)
ghost = bpy.data.objects["Ghost"]
keys(ghost, "location", (-4.5, 1, 3.2), (-4.0, 1, 3.4))

film = record.record_scene(bpy, {})
film.save(out)
lines = [json.loads(s) for s in open(out, encoding="utf8")]
node = {n["id"]: n for n in lines if n["type"] == "node"}
mesh = {n["id"]: n for n in lines if n["type"] == "mesh"}
mats = {n["id"]: n for n in lines if n["type"] == "material"}
samples = [n for n in lines if n["type"] == "sample"]
wrong = []


def expect(name, got, want):
    if got != want:
        wrong.append("%s: %r, and %r was expected" % (name, got, want))


# ---------- the pixels
r.engine = "CYCLES"
scene.cycles.device = "CPU"
scene.cycles.samples = 4
scene.cycles.use_denoising = False
scene.cycles.use_adaptive_sampling = False
scene.cycles.pixel_filter_type = "BOX"
r.film_transparent = True
r.use_persistent_data = True
r.threads_mode, r.threads = "FIXED", 4
r.image_settings.file_format = "PNG"
r.image_settings.color_mode = "RGBA"
shot = os.path.join(tempfile.mkdtemp(), "shot.png")


def render():
    r.filepath = shot
    bpy.ops.render.render(write_still=True)
    got = bpy.data.images.load(shot)
    px = list(got.pixels)
    bpy.data.images.remove(got)
    os.remove(shot)
    return px


def ink(px):
    """x0, y0, x1, y1 of the pixels that are not empty, from the top left; None when all are."""
    on = [i for i in range(W * H) if px[4 * i + 3] > 0.05]
    if not on:
        return None
    xs, ys = [i % W for i in on], [H - 1 - i // W for i in on]
    return [min(xs), min(ys), max(xs) + 1, max(ys) + 1]


def mul(m, p):
    return [sum(m[4 * c + row] * p[c] for c in range(4)) for row in range(4)]


shapes = [o for o in scene.objects if o.type in record.MESH_LIKE]
rendered = {o.name: not o.hide_render and o.name != "Stored" for o in shapes}
cam_data.dof.use_dof = False  # a blurred edge is wider than the shape
state, report = {}, []
for k, s in enumerate(samples):
    for name, st in s.get("nodes", {}).items():
        state[name] = {**state.get(name, {}), **st}
    if k not in (0, 5, len(samples) - 1):
        continue
    scene.frame_set(scene.frame_start + k)
    for one in shapes:
        for o in shapes:
            o.hide_render = o is not one or not rendered[one.name]
        px, st, n = ink(render()), state[one.name], node[one.name]
        expect("%s, frame %d, is drawn" % (one.name, k), st.get("visible", True), px is not None)
        if px is None or st.get("visible") is False:
            continue
        b = st.get("bounds", n["bounds"])
        points = mesh[n["mesh"]]["positions"] if "mesh" in n else [[b[i & 1][0], b[i >> 1 & 1][1], b[i >> 2][2]] for i in range(8)]
        at = [mul(s["camera"]["proj"], mul(s["camera"]["view"], mul(st["world"], [*p, 1.0]))) for p in points]
        xs, ys = [(p[0] / p[3] / 2 + 0.5) * W for p in at], [(0.5 - p[1] / p[3] / 2) * H for p in at]
        gap = [px[0] - max(0, min(xs)), px[1] - max(0, min(ys)), min(W, max(xs)) - px[2], min(H, max(ys)) - px[3]]
        report.append({"node": one.name, "frame": k, "mesh": "mesh" in n, "gap": [round(g, 2) for g in gap]})
        print("box", report[-1])
        # a box round a bent or round shape touches it with its faces, not with its corners
        loose = 1.5 if "mesh" in n and one.name not in ("Clipped", "Dithered", "Mixed") else 10 if "mesh" not in n else 25
        if min(gap) < -1.5 or max(gap) > loose:
            wrong.append("%s, frame %d: the box and the pixels differ by %s" % (one.name, k, report[-1]["gap"]))
for o in shapes:
    o.hide_render = False if o.name != "Stored" else o.hide_render

# the recorded focus distance gives the picture that the focus object gives
scene.frame_set(scene.frame_start)
cam_data.dof.use_dof = True
cam_data.dof.aperture_fstop = 0.05
by_object = render()
cam_data.dof.focus_object = None
cam_data.dof.focus_distance = samples[0]["camera"]["lens"]["focus"]
by_number = render()
apart = sum(abs(a - b) for a, b in zip(by_object, by_number)) / len(by_number)
print("focus %.4f, mean difference of the pictures %.6f" % (cam_data.dof.focus_distance, apart))
if apart > 1e-3:
    wrong.append("focus: the recorded distance %.4f gives another picture than the focus object" % cam_data.dof.focus_distance)

# ---------- what is written beside the boxes
expect("the missing texture", [t["loaded"] for t in mats["Clay"]["textures"]], [False])
expect("the picture of the leaves", [t["loaded"] for t in mats["Clipped"]["textures"]], [True])
for name in ("Clipped", "Dithered", "Mixed"):
    expect(name + " has holes", (mats[name].get("holes"), mats[name].get("transparent")), (True, None))
expect("Fog is see-through", (mats["Fog"].get("holes"), mats["Fog"].get("transparent")), (None, True))
expect("the parent", node["Child"].get("parent"), "Cube")
height = sum(abs(samples[k]["camera"]["proj"][5] / samples[k]["camera"]["proj"][0] - W / H) for k in (0, -1))
expect("the lens", [samples[k]["camera"]["lens"]["focal_mm"] for k in (0, -1)] + [round(height, 5)], [30.0, 34.0, 0.0])
expect("a black world gives no light", [li["intensity"] for li in samples[0]["lights"] if li["id"] == "world"], [0.0])
expect("hidden in the viewport as before", ghost.hide_viewport, True)
lamps = [next(li["intensity"] for li in s["lights"] if li["id"] == "Lamp") for s in samples if "lights" in s]
expect("the lamp goes out", (lamps[0], lamps[-1]), (500.0, 0.0))
joints = next(n for n in lines if n["type"] == "rig")["joints"]
expect("the limit", joints[1].get("limit"), {"axis": [1.0, 0.0, 0.0], "twist_deg": [0.0, 60.0], "swing_deg": 0.0})
bones = [s["rigs"]["Rig"] for s in samples if "rigs" in s][-1]
cos = sum(bones[0][4 + i] * bones[1][4 + i] for i in range(3))
expect("the knee stops at its limit", round(math.degrees(math.acos(cos)), 3), 60.0)

print("blender %s: %d boxes compared in %d samples" % (bpy.app.version_string, len(report), len(samples)))
if wrong:
    raise SystemExit("\n".join(["WRONG"] + wrong))
