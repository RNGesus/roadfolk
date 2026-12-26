"""Offline geometry trial. Run from the repository root with an empty scratch directory.

The Rust version's export_trial test wrote the meshes to $ROADFOLK_TRIAL. The Blood port has no exporter.

mise exec blender@5.3.0 -- blender -b --factory-startup --python-exit-code 1 -P docs/concepts/ruins/blender/ring.py
python3 -I docs/concepts/ruins/blender/sheet.py
"""
import math
import os
from pathlib import Path
from math import cos, sin, radians
import bmesh
import bpy
from mathutils import Vector

out = Path(os.environ["ROADFOLK_TRIAL"])
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
scene.render.engine = 'BLENDER_EEVEE'
scene.render.film_transparent = True
scene.render.resolution_percentage = 100
scene.render.resolution_x = scene.render.resolution_y = 720
scene.view_settings.view_transform = 'Standard'
scene.eevee.taa_render_samples = 12


# A common inspection material. Warm sky fill, sun and crevices, without
# baking Roadfolk's live shader or introducing the game's moving effects.
def sandstone():
    material = bpy.data.materials.new("Stone study")
    tree = material.node_tree

    def node(kind, **inputs):
        n = tree.nodes.new("ShaderNode" + kind)
        for key, value in inputs.items():
            wire(value, n.inputs[key])
        return n

    def wire(value, socket):
        if isinstance(value, bpy.types.NodeSocket):
            tree.links.new(value, socket)
        else:
            socket.default_value = value

    def multiply(a, b):
        n = node("VectorMath")
        n.operation = 'MULTIPLY'
        wire(a, n.inputs[0])
        wire(b, n.inputs[1])
        return n.outputs[0]

    def ramp(factor, low, high):
        n = node("ValToRGB", Fac=factor)
        for stop, colour in zip(n.color_ramp.elements, (low, high)):
            stop.color = (*colour, 1)
        return n.outputs[0]

    normal = node("NewGeometry").outputs['Normal']
    sun = node("VectorMath")
    sun.operation = 'DOT_PRODUCT'
    wire(normal, sun.inputs[0])
    wire((-0.45, -0.50, 0.74), sun.inputs[1])
    lighting = ramp(sun.outputs['Value'], (0.32, 0.26, 0.23), (1.16, 1.20, 1.29))
    ao = node("AmbientOcclusion", Distance=4.5)
    shade = ramp(ao.outputs['AO'], (0.19, 0.12, 0.09), (1, 1, 1))
    shade = multiply(shade, shade)
    noise = node("TexNoise", Vector=node("TexCoord").outputs['Object'], Scale=2.3, Detail=2.5)
    grain = ramp(noise.outputs['Fac'], (0.80, 0.77, 0.74), (1.20, 1.23, 1.26))
    colour = multiply(node("ObjectInfo").outputs['Color'], multiply(grain, multiply(lighting, shade)))
    shader = node("Emission", Color=colour)
    wire(shader.outputs[0], tree.nodes.get("Material Output").inputs['Surface'])
    return material


surface = sandstone()


def mesh(name, verts, faces, colour):
    data = bpy.data.meshes.new(name)
    data.from_pydata(verts, [], faces)
    assert not data.validate(), name
    data.update()
    data.materials.append(surface)
    obj = bpy.data.objects.new(name, data)
    scene.collection.objects.link(obj)
    obj.color = (*colour, 1)
    return obj


def stone(tone):
    return tuple(c * tone for c in (0.94, 0.515, 0.255))


# +X to the right, +Y away from the viewer. Undo the game's shore rotation
# and place the origin directly below the centre of the opening.
def local(x, y, z):
    return (0.45 - (x - y) / math.sqrt(2), -5 - (x + y) / math.sqrt(2), z)


def parts(name, transform):
    groups = {}
    for line in (out / (name + ".txt")).read_text().splitlines():
        part, *coords = line.split()
        verts, faces, normals = groups.setdefault(int(part), ({}, [], []))
        values = list(map(float, coords))
        assert len(values) == 18
        corners = [values[i:i+6] for i in (0, 6, 12)]
        face = [verts.setdefault(transform(*p[:3]), len(verts)) for p in corners]
        if len(set(face)) == 3:
            faces.append(face)
            normals.extend(p[3:] for p in corners)
    for part, (verts, faces, normals) in groups.items():
        yield part, list(verts), faces, normals


# Use the actual triangles for both sets of supports and the control.
# The seven crown stones are separate ink parts above the shoulders.
tones = [1.035, 0.96, 1.01, 0.94, 1.02, 0.96, 1.0]
control, support = [], []
for part, verts, faces, _ in parts("body", local):
    bottom, top = min(p[2] for p in verts), max(p[2] for p in verts)
    if top > 37:
        control.append(mesh(f"Control {part}", verts, faces, stone(tones[len(control)])))
    else:
        colour = (0.54, 0.165, 0.075) if 26 < bottom < 27 else stone(0.94)
        support.append(mesh(f"Pier {part}", verts, faces, colour))
assert len(control) == 7
for part, verts, faces, _ in parts("gem", local):
    support.append(mesh("Amber", verts, faces, (0.32, 0.045, 0.001)))


# Seat both arms square on the stones underneath and keep the ring on the
# approved straight upright ellipse in the pier plane (y = 0). A smooth axial
# quarter-turn along the long arc twists the stone section without bowing the
# centreline out of plane, while the short arm rolls gently into the fracture.
def section(angle):
    c, s = cos(radians(angle)), sin(radians(angle))
    if angle < 260:
        t = min(1, max(0, (246 - angle) / 158))
        roll = radians(-90 * t*t * (3 - 2*t))
    else:
        t = min(1, max(0, (angle - 295) / 75))
        roll = radians(-18 * t*t * (3 - 2*t))
    inner = Vector((7.35 * c, 0.0, 41.8 + 7.7 * s))
    outer = Vector((12.45 * c, 0.0, 41.1 + 11.95 * s))
    w = (outer - inner) * 0.5
    # Ease back the corners mid-turn so the rotated diagonal stays inside the
    # straight ellipse envelope without pinching the aperture.
    radius, half = w.length, 2.95 - 0.38 * max(s, 0)**2
    swap = sin(roll)**2
    size = 1 - 0.16 * sin(2*roll)**2
    across = w.normalized()
    back = Vector((0, 1, 0))
    u = (across*cos(roll) + back*sin(roll)) * size * (radius + (half - radius)*swap)
    v = (back*cos(roll) - across*sin(roll)) * size * (half + (radius - half)*swap)
    return (inner+outer)*0.5, u, v


def block(index, start, end, steps):
    verts, faces = [], []
    for row in range(steps + 1):
        t = row / steps
        angle = start + 0.16 + (end - start - 0.32)*t
        centre, u, v = section(angle)
        for x, y in [(-1, -1), (1, -1), (1, 1), (-1, 1)]:
            p = centre + x*u + y*v
            if index == 0:
                # A nearly vertical cut leaves a full block at the high end.
                p.x += (centre.x - p.x - 0.12*x + 0.25*y) * (1-t)**2
            verts.append(p)
        if row:
            for j in range(4):
                a, b = (row - 1)*4 + j, (row - 1)*4 + (j+1) % 4
                faces.append((a, b, b+4, a+4))
    faces.extend([(3, 2, 1, 0), tuple(range(4*steps, 4*(steps+1)))])
    obj = mesh(f"Sandstone {index+1}", verts, faces, stone(tones[index]))
    bevel = obj.modifiers.new("Worn arrises", 'BEVEL')
    bevel.width = (0.42, 0.42, 0.42, 0.38, 0.36, 0.34)[index]
    bevel.angle_limit = radians(28)
    bevel.segments = 1
    return obj


trial = [block(i, *spec) for i, spec in enumerate([
    (72, 108, 8), (108, 151, 10), (151, 204, 12), (204, 250.5, 8),
    (289.5, 332, 8), (332, 370, 6)])]

# Keep the game fracture's three overlapping chipped ledges. Fit the broken
# stone to the wider short arm and carry its roll into the cut.
def fracture():
    verts = []
    for vertex in control[-1].data.vertices:
        x, y, z = vertex.co
        angle = math.degrees(math.atan2(z - 41.5, x)) + 360
        centre, u, v = section(angle)
        c, s = cos(radians(angle)), sin(radians(angle))
        inner = Vector((7.35*c, 0, 41.8 + 7.7*s))
        outer = Vector((12.45*c, 0, 41.1 + 11.95*s))
        w = (outer - inner) * 0.5
        offset = vertex.co - (inner+outer)*0.5
        radial = offset.dot(w)/w.length_squared
        side = y/(2.95 - 0.38*s*s)
        verts.append(centre + radial*u + side*v + offset - radial*w - Vector((0, y, 0)))
    faces = [list(f.vertices) for f in control[-1].data.polygons]
    return mesh("Fracture", verts, faces, stone(1))


# Check the bevelled results, before seating the game fracture.
graph = bpy.context.evaluated_depsgraph_get()
for obj in trial:
    bm = bmesh.new()
    bm.from_mesh(obj.evaluated_get(graph).data)
    assert all(e.is_contiguous for e in bm.edges), obj.name
    assert bm.calc_volume(signed=True) > 0, obj.name
    bm.free()
trial.append(fracture())

camera = bpy.data.objects.new("Orthographic", bpy.data.cameras.new("Camera"))
scene.collection.objects.link(camera)
scene.camera = camera
camera.data.type = 'ORTHO'


def render(name, yaw, pitch, centre, scale):
    y, p = radians(yaw), radians(pitch)
    direction = Vector((sin(y)*cos(p), -cos(y)*cos(p), sin(p)))
    camera.location = Vector(centre) + 60 * direction
    camera.rotation_euler = (-direction).to_track_quat('-Z', 'Y').to_euler()
    camera.data.ortho_scale = scale
    scene.render.filepath = str(out / (name + ".png"))
    bpy.ops.render.render(write_still=True)


for label, hidden in [('current', trial), ('trial', control)]:
    for obj in control + trial:
        obj.hide_render = obj in hidden
    for view, yaw, pitch in [('front', 23, 21), ('right', 90, 6), ('left', -90, 6)]:
        render(label + '-' + view, yaw, pitch, (0, 0, 40.5), 30)

for obj in support + control + trial:
    obj.hide_render = True
for name in ['plain', 'bevel', 'twist']:
    for _, verts, faces, normals in parts(name, lambda *p: p):
        obj = mesh(name, verts, faces, stone(1))
        for poly in obj.data.polygons:
            poly.use_smooth = True
        obj.data.normals_split_custom_set(normals)
        render(name, 32, 24, (1.5, 0.75, 6), 16)
        obj.hide_render = True
