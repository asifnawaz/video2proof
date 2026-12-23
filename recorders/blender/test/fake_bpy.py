"""A stand-in for the part of bpy that record.py reads, to test the recorder logic without Blender.
It checks the logic and the film that comes out. It does not check the Blender API: that needs Blender."""
import math


class Matrix:
    def __init__(self, rows):
        self.rows = [list(map(float, r)) for r in rows]

    @staticmethod
    def identity():
        return Matrix([[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]])

    @staticmethod
    def translation(x, y, z):
        return Matrix([[1, 0, 0, x], [0, 1, 0, y], [0, 0, 1, z], [0, 0, 0, 1]])

    @staticmethod
    def rot_x(a):
        c, s = math.cos(a), math.sin(a)
        return Matrix([[1, 0, 0, 0], [0, c, -s, 0], [0, s, c, 0], [0, 0, 0, 1]])

    def __getitem__(self, i):
        return self.rows[i]

    def __matmul__(self, o):
        return Matrix([[sum(self.rows[r][k] * o.rows[k][c] for k in range(4)) for c in range(4)] for r in range(4)])

    def inverted(self):
        # rigid only (enough for the test scene)
        r = self.rows
        t = [r[i][3] for i in range(3)]
        out = [[r[c][i] for c in range(3)] + [0.0] for i in range(3)] + [[0, 0, 0, 1.0]]
        for i in range(3):
            out[i][3] = -sum(out[i][c] * t[c] for c in range(3))
        return Matrix(out)


class Obj:
    def __init__(self, name, type, parent=None):
        self.name, self.type, self.parent = name, type, parent
        self.matrix_world = Matrix.identity()
        self.hide_render = False
        self.hide_viewport = False
        self.modifiers = []
        self.material_slots = []
        self.data = None
        self.bound_box = []
        self.pose = None
        self.constraints = []

    def evaluated_get(self, dg):
        return self


class Slot:
    def __init__(self, m):
        self.material = m


class Vert:
    def __init__(self, co):
        self.co = co


class Tri:
    def __init__(self, v):
        self.vertices = v


class MeshData:
    def __init__(self, name, half):
        self.name = name
        self.shape_keys = None
        h = half
        self.vertices = [Vert((x * h[0], y * h[1], z * h[2])) for z in (-1, 1) for y in (-1, 1) for x in (-1, 1)]
        self.loop_triangles = []

    def calc_loop_triangles(self):
        self.loop_triangles = [Tri(t) for t in [(0, 2, 3), (0, 3, 1), (4, 5, 7), (4, 7, 6), (0, 1, 5), (0, 5, 4), (2, 6, 7), (2, 7, 3), (0, 4, 6), (0, 6, 2), (1, 3, 7), (1, 7, 5)]]


class Socket:
    def __init__(self, value, linked=False):
        self.default_value, self.is_linked = value, linked


class Node:
    def __init__(self, type, inputs=None, image=None, name="node"):
        self.type, self.inputs, self.image, self.name = type, inputs or {}, image, name


class Tree:
    def __init__(self, nodes):
        self.nodes = nodes


class Material:
    def __init__(self, name, nodes):
        self.name, self.use_nodes, self.node_tree = name, True, Tree(nodes)
        self.diffuse_color = (0.8, 0.8, 0.8, 1.0)
        self.blend_method = "OPAQUE"
        self.use_backface_culling = True


class Image:
    def __init__(self, name, filepath, packed=None, source="FILE"):
        self.name, self.filepath, self.packed_file, self.source = name, filepath, packed, source


class Dof:
    use_dof = True
    focus_distance = 6.0
    focus_object = None
    aperture_fstop = 2.8


class CamData:
    clip_start, clip_end, lens, sensor_width, sensor_height, sensor_fit = 0.1, 100.0, 50.0, 36.0, 24.0, "AUTO"
    dof = Dof()


class LightData:
    def __init__(self, type, energy):
        self.type, self.energy, self.color = type, energy, (1.0, 1.0, 1.0)


class Bone:
    def __init__(self, local):
        self.matrix_local = local


class PoseBone:
    def __init__(self, name, parent, local):
        self.name, self.parent, self.bone, self.matrix = name, parent, Bone(local), local
        self.constraints = []


class Constraint:
    type = "LIMIT_ROTATION"

    def __init__(self, free_axis, lo, hi):
        for a in "xyz":
            on = True
            setattr(self, "use_limit_" + a, on)
            setattr(self, "min_" + a, math.radians(lo) if a == free_axis else 0.0)
            setattr(self, "max_" + a, math.radians(hi) if a == free_axis else 0.0)


class Bones(list):
    """Like bpy's collection: a list that is also indexed by name."""

    def __getitem__(self, k):
        return next(b for b in self if b.name == k) if isinstance(k, str) else list.__getitem__(self, k)


class Pose:
    def __init__(self, bones):
        self.bones = Bones(bones)


class Render:
    fps, fps_base, resolution_x, resolution_y, resolution_percentage = 24, 1.0, 1920, 1080, 100


class Units:
    scale_length = 1.0


class Scene:
    def __init__(self):
        self.render, self.unit_settings = Render(), Units()
        self.frame_start, self.frame_end, self.frame_current = 1, 6, 1
        self.objects, self.camera, self.world = [], None, None
        self.on_frame = None

    def frame_set(self, f, subframe=0.0):
        self.frame_current = f
        self.last_frame = f + subframe
        if self.on_frame:
            self.on_frame(f + subframe)


class Context:
    def __init__(self, scene):
        self.scene = scene

    def evaluated_depsgraph_get(self):
        return object()


class Path:
    @staticmethod
    def abspath(p):
        return p


class Data:
    def __init__(self):
        self.objects = {}


def make_cam(scene):
    cam = Obj("Camera", "CAMERA")
    cam.data = CamData()
    cam.matrix_world = Matrix.translation(0, -8, 2) @ Matrix.rot_x(math.radians(90))  # looks along +Y

    def calc(dg, x, y, scale_x=1.0, scale_y=1.0):
        f, near, far, asp = 1 / math.tan(math.radians(40) / 2), 0.1, 100.0, x / y
        return Matrix([[f / asp, 0, 0, 0], [0, f, 0, 0], [0, 0, (far + near) / (near - far), 2 * far * near / (near - far)], [0, 0, -1, 0]])

    cam.calc_matrix_camera = calc
    return cam


def make_scene(missing_texture=True):
    """A cube that slides along x, a plain wall, a point light and a sun, a bone pair with one free axis."""
    sc = Scene()
    cam = make_cam(sc)
    cube = Obj("Cube", "MESH")
    cube.data = MeshData("CubeMesh", (1, 1, 1))
    cube.bound_box = [(v.co[0], v.co[1], v.co[2]) for v in cube.data.vertices]
    tex = Node("TEX_IMAGE", image=Image("clay", "//textures/clay.png"))
    prin = Node("BSDF_PRINCIPLED", {"Base Color": Socket((0.8, 0.2, 0.1, 1.0)), "Alpha": Socket(1.0), "Emission Strength": Socket(0.0), "Emission Color": Socket((0, 0, 0, 1))})
    cube.material_slots = [Slot(Material("Clay", [prin, tex]))]
    wall = Obj("Wall", "MESH")
    wall.data = MeshData("WallMesh", (4, 0.1, 1.5))
    wall.bound_box = [(v.co[0], v.co[1], v.co[2]) for v in wall.data.vertices]
    wall.matrix_world = Matrix.translation(0, 3, 0)
    blob = Obj("Blob", "MESH")  # has a modifier: its bounds change every frame
    blob.data = MeshData("BlobMesh", (1, 1, 1))
    blob.modifiers = ["subsurf"]
    blob.bound_box = [(-1, -1, -1), (1, 1, 1)]
    empty = Obj("Stage", "EMPTY")
    cube.parent = empty
    lamp = Obj("Lamp", "LIGHT")
    lamp.data = LightData("POINT", 800.0)
    lamp.matrix_world = Matrix.translation(2, -2, 4)
    sun = Obj("Sun", "LIGHT")
    sun.data = LightData("SUN", 3.0)
    arm = Obj("Rig", "ARMATURE")
    pelvis = PoseBone("pelvis", None, Matrix.identity())
    knee = PoseBone("knee", pelvis, Matrix.translation(0, 0, -1))
    knee.constraints = [Constraint("x", 0, 140)]
    arm.pose = Pose([knee, pelvis])  # a child listed before its parent
    arm.matrix_world = Matrix.translation(-3, 0, 0)
    sc.objects = [cam, empty, cube, wall, blob, lamp, sun, arm]
    sc.camera = cam

    def on_frame(f):
        cube.matrix_world = Matrix.translation(0.5 * (f - 1), 0, 1)
        s = 1 + 0.1 * (f - 1)
        blob.bound_box = [(-s, -s, -s), (s, s, s)]
        knee.matrix = Matrix.translation(0, 0, -1) @ Matrix.rot_x(math.radians(10 * (f - 1)))

    sc.on_frame = on_frame
    return sc


class Bpy:
    def __init__(self, scene):
        self.context, self.path, self.data = Context(scene), Path(), Data()
        self.data.objects = {o.name: o for o in scene.objects}
