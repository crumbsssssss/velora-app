import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from common import *
from mathutils import noise
random.seed(7)
start(1920,1200,160); 
snow=mat('snow',0xDCE8F8,0.75,0,0.2); green=mat('green',0x1F5B45,0.7); green2=mat('green2',0x174838,0.7); wood=mat('wood',0x7A3F2A,0.7); trunk=mat('trunk',0x4A2C20,0.8)
red=mat('red',0xC8202F,0.4); white=mat('white',0xF6F1EA,0.5); gold=mat('gold',0xF0B73C,0.3); glowm=mat('glow',0xFFB84D,0.5,5); coal=mat('coal',0x15161C,0.5); carrot=mat('carrot',0xF07A28,0.5); blue=mat('blue',0x2F6FB5,0.4); leaf=mat('leaf',0x2E8B57,0.4)
bulbs=[mat('b%d'%i,c,0.4,4) for i,c in enumerate((0xFF4545,0xFFC83D,0x4CD97B,0x5AA9FF))]
def ground(x,y):
    far=max(0,y-6)
    return 0.35*noise.noise(Vector((x*.22,y*.22,0)))+0.5*noise.noise(Vector((x*.09,y*.09,3)))+far*0.03+ (0.012*far**1.75)*(0.75+0.7*noise.noise(Vector((x*.07,y*.05,9)))) + 0.018*max(0,abs(x)-4)**1.5
nx,ny=240,220; V=[];F=[]
for j in range(ny):
    for i in range(nx):
        x=-32+64*i/(nx-1); y=-8+46*j/(ny-1); V.append((x,y,ground(x,y)))
for j in range(ny-1):
    for i in range(nx-1):
        a=j*nx+i; F.append((a,a+1,a+nx+1,a+nx))
mesh('g',V,F,snow)
PEAK=mat('peak',0xffffff,0.9,0,0.1); t=PEAK.node_tree; N=t.nodes
g=N.new('ShaderNodeNewGeometry'); q=N.new('ShaderNodeSeparateXYZ'); nz=N.new('ShaderNodeTexNoise'); nz.inputs['Scale'].default_value=.22; nz.inputs['Detail'].default_value=5
a1=N.new('ShaderNodeMath'); a1.operation='MULTIPLY_ADD'; a1.inputs[1].default_value=9; r=N.new('ShaderNodeValToRGB'); dv=N.new('ShaderNodeMath'); dv.operation='DIVIDE'; dv.inputs[1].default_value=26
t.links.new(g.outputs['Position'],q.inputs[0]); t.links.new(g.outputs['Position'],nz.inputs['Vector']); t.links.new(nz.outputs[0],a1.inputs[0]); t.links.new(q.outputs['Z'],a1.inputs[2]); t.links.new(a1.outputs[0],dv.inputs[0]); t.links.new(dv.outputs[0],r.inputs[0])
e=r.color_ramp.elements; e[0].position=.50; e[0].color=lin(0x6F7FB8); e[1].position=.56; e[1].color=lin(0xF2F6FF); t.links.new(r.outputs[0],N['Principled BSDF'].inputs['Base Color'])
t.links.new(r.outputs[0],N['Principled BSDF'].inputs['Emission Color']); N['Principled BSDF'].inputs['Emission Strength'].default_value=.22
# mountains far behind
for bx,by,h,w in ((-22,58,17,17),(-6,64,22,20),(12,60,18,17),(28,60,23,19),(-38,62,21,19),(44,62,18,17)):
    v=[];f=[];n=64;rings=26
    for r in range(rings+1):
        t=r/rings
        for k in range(n):
            a=math.tau*k/n; rr=w*t*(1+.28*noise.noise(Vector((math.cos(a)*1.7+bx,math.sin(a)*1.7,t*2)))); z=h*(1-t)**1.15+1.6*t*(1-t)*4*noise.noise(Vector((math.cos(a)*3*t+bx,math.sin(a)*3*t,5)))
            v.append((bx+rr*math.cos(a),by+rr*math.sin(a),z))
    for r in range(rings):
        for k in range(n): f.append((r*n+k,(r+1)*n+k,(r+1)*n+(k+1)%n,r*n+(k+1)%n))
    mesh('m',v,f,PEAK)
def cone(x,y,z,r1,r2,h,m,n=40,wob=0):
    v=[];
    for k in range(n):
        a=math.tau*k/n; q=1+wob*math.sin(a*8); v.append((x+r1*q*math.cos(a),y+r1*q*math.sin(a),z-(wob*.7*r1*math.sin(a*8))))
    for k in range(n):
        a=math.tau*k/n; v.append((x+r2*math.cos(a),y+r2*math.sin(a),z+h))
    f=[(k,(k+1)%n,n+(k+1)%n,n+k) for k in range(n)]+[tuple(range(n-1,-1,-1)),tuple(range(n,2*n))]
    return mesh('c',v,f,m)
def tree(x,y,s,lights=False):
    z=ground(x,y)-.05; cone(x,y,z,.16*s,.13*s,.6*s,trunk); m=random.choice((green,green2)); 
    for i in range(4):
        r=(1.15-.24*i)*s; h=(1.05-.1*i)*s; zz=z+(.45+.62*i)*s
        cone(x,y,zz,r,.1*s*(i<3)+.01,h,m,48,.07)
        cone(x,y,zz+.30*h,r*.74,.07*s*(i<3)+.012,h*.72+.03*s,snow,48,.10)
        if lights:
            for k in range(11):
                a=math.tau*(k/11+i*.13); q=r*.93; ball((x+q*math.cos(a),y+q*math.sin(a),zz+.09*s),.055*s,bulbs[(k+i)%4])
    if lights: 
        st=[]; 
        for k in range(10):
            a=math.pi/2+math.pi*k/5; q=(.36 if k%2==0 else .15)*s; st.append((q*math.cos(a),q*math.sin(a)))
        zt=z+(.45+.62*3+.75+.24)*s; v=[(x+p,y-.07,zt+q) for p,q in st]+[(x+p,y+.07,zt+q) for p,q in st]
        mesh('star',v,[tuple(range(10)),tuple(range(19,9,-1))]+[(k,k+10,(k+1)%10+10,(k+1)%10) for k in range(10)],glowm,smooth=False)
tree(-5.0,4.2,1.55,True)
for x,y,s in ((-8.2,6.5,1.5),(-10.8,4.6,1.25),(-12.5,9,1.9),(-6.8,10,1.5),(8.8,8.5,1.7),(11,5.6,1.5),(13.5,9.5,2),(1.2,12.5,1.35),(-2.2,13.5,1.5),(10.6,13,1.7),(-15.5,12,1.9),(16.5,12,1.8),(5.6,14.5,1.4),(-9.5,15,1.6),(-0.4,17,1.4),(8,18,1.6),(-14,19,1.9),(14,19,1.9),(3.2,19,1.4),(-5.5,19,1.5),(-19,16,2),(20,17,2)): tree(x,y,s*random.uniform(.9,1.1))
# the house
hx,hy=4.6,6.4; hz=min(ground(hx+a,hy+b) for a in(-1.6,1.6) for b in (-1.3,1.3))-.05
def box(x0,x1,y0,y1,z0,z1,m,bev=.03):
    v=[(x,y,z) for z in(z0,z1) for x,y in((x0,y0),(x1,y0),(x1,y1),(x0,y1))]
    return mesh('b',v,[(3,2,1,0),(4,5,6,7),(0,1,5,4),(1,2,6,5),(2,3,7,6),(3,0,4,7)],m,bev,3)
for i in range(8): 
    tube([(hx-1.75,hy-1.3,hz+.16+.28*i),(hx+1.75,hy-1.3,hz+.16+.28*i)],.155,wood); 
    for sx in(-1.6,1.6): tube([(hx+sx,hy-1.45,hz+.16+.28*i),(hx+sx,hy+1.4,hz+.16+.28*i)],.15,wood)
box(hx-1.6,hx+1.6,hy-1.25,hy+1.3,hz,hz+2.3,wood)
for sg in(-1,1):
    ov=2.15; v=[(hx+sg*ov,hy-1.75,hz+1.95),(hx,hy-1.75,hz+3.75),(hx,hy+1.6,hz+3.75),(hx+sg*ov,hy+1.6,hz+1.95)]; up=(sg*.0,0,.34)
    v+= [(a,b,c+.34) for a,b,c in v]; f=[(0,1,2,3),(4,7,6,5),(0,4,5,1),(1,5,6,2),(2,6,7,3),(3,7,4,0)]; o=mesh('roof',v,f,snow,.14,6); 
    v=[(hx+sg*ov*.97,hy-1.68,hz+1.90),(hx,hy-1.68,hz+3.68),(hx,hy+1.5,hz+3.68),(hx+sg*ov*.97,hy+1.5,hz+1.90)]; mesh('r2',v+[(a,b,c-.1) for a,b,c in v],f,red)
mesh('gable',[(hx-1.6,hy-1.28,hz+2.2),(hx+1.6,hy-1.28,hz+2.2),(hx,hy-1.28,hz+3.65)],[(0,1,2)],wood)
box(hx+.75,hx+1.2,hy-.1,hy+.35,hz+2.6,hz+4.0,mat('brick',0x8E3B32,.8)); box(hx+.68,hx+1.27,hy-.17,hy+.42,hz+4.0,hz+4.18,snow,.07)
box(hx-.32,hx+.32,hy-1.52,hy-1.4,hz+.05,hz+1.35,red); ball((hx+.2,hy-1.56,hz+.7),.05,gold)
tube([(hx+.2*math.cos(t*math.tau/40),hy-1.58,hz+1.02+.2*math.sin(t*math.tau/40)) for t in range(40)],.065,leaf,True)
for sx in(-1.02,1.02):
    box(hx+sx-.33,hx+sx+.33,hy-1.5,hy-1.44,hz+.75,hz+1.4,glowm); 
    for a,b,c,d in((-.36,.36,.70,.76),(-.36,.36,1.38,1.44),(-.36,-.31,.7,1.44),(.31,.36,.7,1.44),(-.02,.02,.7,1.44),(-.36,.36,1.05,1.09)): box(hx+sx+a,hx+sx+b,hy-1.54,hy-1.48,hz+c,hz+d,white,.01)
    box(hx+sx-.42,hx+sx+.42,hy-1.62,hy-1.42,hz+.62,hz+.74,snow,.05)
for sg in(-1,1):
    for k in range(9):
        t=k/8; ball((hx+sg*2.05*(1-t),hy-1.8,hz+1.93+1.72*t-.08*math.sin(math.pi*((t*4)%1))),.075,bulbs[k%4])
# snowman
sx,sy=.1,2.4; sz=ground(sx,sy)
ball((sx,sy,sz+.5),.62,snow,(1,1,.92)); ball((sx,sy,sz+1.3),.45,snow); ball((sx,sy,sz+1.92),.32,snow)
for e in(-.11,.11): ball((sx+e,sy-.29,sz+2.0),.042,coal)
for k in range(3): ball((sx,sy-.44+.035*abs(k-1),sz+1.13+.17*k),.045,coal)
n=cone(0,0,0,.055,.005,.38,carrot,20); n.rotation_euler=(math.radians(90),0,0); n.location=(sx,sy-.28,sz+1.92)
tube([(sx+.35*math.cos(t*math.tau/48),sy+.35*math.sin(t*math.tau/48),sz+1.64+.02*math.sin(3*t)) for t in range(48)],.085,red,True); tube([(sx+.2,sy-.33,sz+1.62),(sx+.25,sy-.5,sz+1.4),(sx+.27,sy-.52,sz+1.12)],.08,red)
cone(sx,sy,sz+2.16,.42,.42,.05,coal); cone(sx,sy,sz+2.2,.27,.25,.42,coal); cone(sx,sy,sz+2.23,.278,.274,.09,red)
for sg in(-1,1): tube([(sx+sg*.4,sy,sz+1.4),(sx+sg*.8,sy-.05,sz+1.68),(sx+sg*1.0,sy-.05,sz+1.95)],.03,trunk); tube([(sx+sg*.8,sy-.05,sz+1.68),(sx+sg*1.02,sy-.05,sz+1.70)],.022,trunk)
# presents
def gift(x,y,s,m,r,rot):
    z=ground(x,y)-.04; root=bpy.data.objects.new('g',None); bpy.context.collection.objects.link(root)
    parts=[box(-s,s,-s,s,0,s*1.5,m),box(-s*1.06,s*1.06,-s*1.06,s*1.06,s*1.25,s*1.62,m),box(-s*.16,s*.16,-s*1.08,s*1.08,0,s*1.65,r,.01),box(-s*1.08,s*1.08,-s*.16,s*.16,0,s*1.65,r,.01)]
    for sg in(-1,1): parts.append(tube([(sg*s*(.32+.30*math.cos(t*math.tau/24)),0,s*(1.85+.2*math.sin(t*math.tau/24))) for t in range(24)],s*.07,r,True))
    for p in parts: p.parent=root
    root.location=(x,y,z); root.rotation_euler=(0,0,rot)
gift(-3.9,2.3,.42,red,gold,.3); gift(-5.2,1.9,.34,blue,white,-.4); gift(-3.0,2.9,.3,leaf,red,.9); gift(-6.4,2.4,.4,white,red,.2)
def cane(x,y,s,flip):
    z=ground(x,y)-.1; P=[(x,y,z+s*1.5*t/14) for t in range(15)]+[(x+flip*s*.3*(1-math.cos(math.pi*t/16)),y,z+s*1.5+s*.3*math.sin(math.pi*t/16)) for t in range(1,18)]
    for i in range(len(P)-1): tube([P[i],P[i+1]],s*.1,red if i//2%2 else white)
for i,(x,y) in enumerate(((2.3,3.5),(2.3,1.9),(6.4,3.6),(7.0,2.0))): cane(x,y,.85,1 if x<4 else -1)
# evening sky
w=bpy.context.scene.world.node_tree; N=w.nodes; tc=N.new('ShaderNodeTexCoord'); sp=N.new('ShaderNodeSeparateXYZ'); r=N.new('ShaderNodeValToRGB'); e=r.color_ramp.elements
e[0].position=0.0; e[0].color=lin(0xE79AA6); e[1].position=.62; e[1].color=lin(0x141F45)
for p,c in ((.10,0xB98BC0),(.24,0x5C6BAE),(.42,0x2A3C78)): x=e.new(p); x.color=lin(c)
w.links.new(tc.outputs['Generated'],sp.inputs[0]); w.links.new(sp.outputs['Z'],r.inputs[0]); w.links.new(r.outputs[0],N['Background'].inputs[0]); N['Background'].inputs[1].default_value=.75
l=area((-14,-4,16),(0,8,0),2600,7,0xBFD2FF)
for at,p,c in (((hx,hy-3,hz+1.1),130,0xFFA040),((-4.6,2.2,2.6),90,0xFFB060)):
    q=bpy.data.lights.new('p','POINT'); q.energy=p; q.color=lin(c)[:3]; q.shadow_soft_size=.5; o=bpy.data.objects.new('p',q); bpy.context.collection.objects.link(o); o.location=at
cam((0,-10.5,3.7),(0,8,3.1),33)
shoot('snow.png')
