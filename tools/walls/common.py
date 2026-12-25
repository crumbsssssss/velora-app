import bpy, math, random, sys, os
from mathutils import Vector
OUT=os.path.dirname(os.path.abspath(__file__))+'/'
def lin(h):
    c=[((h>>s)&255)/255 for s in (16,8,0)]
    return tuple((x/12.92 if x<=0.04045 else ((x+0.055)/1.055)**2.4) for x in c)+(1,)
def mat(name,h,rough=0.45,emit=0,spec=0.5):
    m=bpy.data.materials.new(name); m.use_nodes=True
    b=m.node_tree.nodes['Principled BSDF']; b.inputs['Base Color'].default_value=lin(h); b.inputs['Roughness'].default_value=rough
    b.inputs['Specular IOR Level'].default_value=spec
    if emit: b.inputs['Emission Color'].default_value=lin(h); b.inputs['Emission Strength'].default_value=emit
    return m
def start(w,h,samples=64,clear=False):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s=bpy.context.scene; s.render.engine='CYCLES'; s.cycles.samples=samples; s.cycles.use_denoising=True
    try:
        p=bpy.context.preferences.addons['cycles'].preferences
        for kind in ('OPTIX','CUDA'):
            try:
                p.compute_device_type=kind; p.get_devices()
                if any(d.type==kind for d in p.devices):
                    for d in p.devices: d.use=d.type==kind
                    s.cycles.device='GPU'; break
            except Exception: pass
    except Exception as e: print(e)
    print('device',s.cycles.device)
    s.render.resolution_x=w; s.render.resolution_y=h; s.render.film_transparent=clear
    s.view_settings.view_transform='Standard'
    s.render.image_settings.file_format='PNG'; s.render.image_settings.color_mode='RGBA' if clear else 'RGB'
    s.world=bpy.data.worlds.new('w'); s.world.use_nodes=True
    return s
def world(h,power):
    b=bpy.context.scene.world.node_tree.nodes['Background']; b.inputs[0].default_value=lin(h); b.inputs[1].default_value=power
def cam(at,to,lens=50):
    c=bpy.data.cameras.new('c'); c.lens=lens; o=bpy.data.objects.new('c',c); bpy.context.collection.objects.link(o); o.location=at
    o.rotation_euler=(Vector(to)-Vector(at)).to_track_quat('-Z','Y').to_euler(); bpy.context.scene.camera=o; return o
def area(at,to,power,size,h=0xffffff):
    l=bpy.data.lights.new('l','AREA'); l.energy=power; l.size=size; l.color=lin(h)[:3]; o=bpy.data.objects.new('l',l); bpy.context.collection.objects.link(o); o.location=at
    o.rotation_euler=(Vector(to)-Vector(at)).to_track_quat('-Z','Y').to_euler(); return o
def mesh(name,v,f,m,bevel=0,seg=4,smooth=True):
    d=bpy.data.meshes.new(name); d.from_pydata(v,[],f); d.update(); o=bpy.data.objects.new(name,d); bpy.context.collection.objects.link(o); d.materials.append(m)
    if smooth:
        for p in d.polygons: p.use_smooth=True
    if bevel:
        b=o.modifiers.new('b','BEVEL'); b.width=bevel; b.segments=seg; b.limit_method='ANGLE'; b.harden_normals=True
    return o
def shoot(name):
    bpy.context.scene.render.filepath=OUT+name; bpy.ops.render.render(write_still=True)
def tube(points,r,m,cyclic=False):
    c=bpy.data.curves.new('t','CURVE'); c.dimensions='3D'; c.bevel_depth=r; c.bevel_resolution=8; c.use_fill_caps=True
    s=c.splines.new('POLY'); s.points.add(len(points)-1); s.use_cyclic_u=cyclic
    for p,q in zip(s.points,points): p.co=(*q,1)
    o=bpy.data.objects.new('t',c); bpy.context.collection.objects.link(o); c.materials.append(m); return o
def ball(at,r,m,scale=(1,1,1)):
    bpy.ops.mesh.primitive_uv_sphere_add(segments=48,ring_count=24,radius=r,location=at); o=bpy.context.object; o.scale=scale; o.data.materials.append(m); bpy.ops.object.shade_smooth(); return o
