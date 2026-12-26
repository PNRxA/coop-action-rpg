import os,sys
OUT=os.environ.get("LV_OUT","/home/user/wt-levels/godot/levels")
POOL="TGHKNJIUYQABDEFOMRVXZabcefghijkqstuvwyz"
class Z:
    def __init__(s,id,name,w,h,map,seed,head,biome="eaves"):
        s.id,s.name,s.w,s.h,s.map,s.seed,s.head,s.biome=id,name,w,h,map,seed,head,biome
        s.g=[['#']*w for _ in range(h)]
        s.exits=[];s.legend={};s.places=[];s.notes=[];s.lamps=[];s.air='';s.nodes=[]
    # x1,y1 inclusive everywhere
    def _r(s,x0,y0,x1,y1,c):
        for y in range(y0,y1+1):
            for x in range(x0,x1+1):
                s.g[y][x]=c
    def carve(s,x0,y0,x1,y1): s._r(x0,y0,x1,y1,'.')
    def rock(s,x0,y0,x1,y1): s._r(x0,y0,x1,y1,'#')
    def plank(s,x0,x1,y): s._r(x0,y,x1,y,'=')
    def secret(s,x0,y0,x1,y1): s._r(x0,y0,x1,y1,'?')
    def exit(s,d,to,td,x0,y0,x1,y1):
        s.exits.append((d,to,td)); s._r(x0,y0,x1,y1,str(d))
    def ch(s,spec):
        built={'spawn':'P','shrine':'S','waypoint':'W','chest':'C','pot':'o','crate':'x','lever':'L','deco lantern':'l','deco mushrooms':'m','deco crystal':'*','deco vine':'v','deco skull':'r_','crumble':'~','dust':'d'}
        if spec in built and spec not in('dust','deco skull'): return built[spec]
        if spec not in s.legend:
            if spec=='dust': s.legend[spec]='d'
            else:
                used=set(s.legend.values())
                c=next(c for c in POOL if c not in used and c!='d')
                s.legend[spec]=c
        return s.legend[spec]
    def put(s,x,y,spec,over=False):
        c=s.ch(spec)
        if not over and s.g[y][x]!='.': raise Exception(f"{s.id}: ({x},{y}) is {s.g[y][x]!r}, for {spec}")
        s.g[y][x]=c
    def many(s,y,**kw):
        for spec,xs in kw.items():
            for x in ([xs] if isinstance(xs,int) else xs): s.put(x,y,spec)
    def props(s,y,*a):
        for x,p in a: s.put(x,y,"prop "+p)
    def hang(s,x,y,p):
        while s.g[y-1][x] not in '#': y-=1
        s.put(x,y,'prop '+p)
    def hangs(s,y,*a):
        for x,p in a: s.hang(x,y,p)
    def lamp(s,x,y,how):
        while how=='hang' and s.g[y-1][x] not in '#=': y-=1
        while how=='stand' and s.g[y+1][x] not in '#=': y+=1
        assert s.g[y][x]=='.',(s.id,'lamp',x,y,s.g[y][x])
        n=s.g[y-1][x] if how=='hang' else s.g[y+1][x]
        assert n in '#=',(s.id,'lamp hangs/stands on nothing',x,y,how)
        s.lamps.append([x,y,how])
    def lampline(s,extra=''):
        import json
        p='/home/user/wt-levels/godot/data/atmosphere.json'
        L=open(p).read().split('\n')
        i0=next(i for i,l in enumerate(L) if '"zones": {' in l)
        for i in range(i0,len(L)):
            if L[i].startswith(f'    "{s.id}":'):
                c=',' if L[i].endswith(',') else ''
                L[i]=f'    "{s.id}": {{ {s.air}"lamps": {json.dumps(s.lamps)} }}'+c
        open(p,'w').write('\n'.join(L))
    def dust(s,x0,x1,y):
        for x in range(x0,x1+1): s.put(x,y,'dust')
    def place(s,x,y,spec): s.places.append((x,y,spec))
    def note(s,t): s.notes.append(t)
    def write(s):
        import json
        s.lampline()
        kinds={k.get("key",k.get("id")) for k in json.load(open("/home/user/wt-levels/godot/data/enemies.json"))["kinds"]}
        npcs=json.load(open("/home/user/wt-levels/godot/data/npcs.json")); npcs=json.dumps(npcs)
        nodes=json.load(open("/home/user/wt-levels/godot/data/professions.json"))["nodes"]
        nodes=json.dumps(nodes)
        late=[]
        for spec,c in list(s.legend.items()):
            if spec.startswith("enemy ") and spec.split()[1] not in kinds:
                for y in range(s.h):
                    for x in range(s.w):
                        if s.g[y][x]==c: late.append(f"foe ({x},{y}) {spec}"); s.g[y][x]='.'
                del s.legend[spec]
        if late:
            for spec,c in list(s.legend.items()):
                if spec.startswith("gate room"):
                    for y in range(s.h):
                        for x in range(s.w):
                            if s.g[y][x]==c: late.append(f"({x},{y}) {spec}"); s.g[y][x]='.'
                    del s.legend[spec]
        if s.nodes: s.notes.append("Free for resource nodes: "+", ".join(f"({x},{y}) {k}" for x,y,k in s.nodes)+".") if not any(f'"{k}"' in nodes for _,_,k in s.nodes) else None
        for x,y,k in s.nodes:
            if f'"{k}"' in nodes: s.places.append((x,y,"node "+k))
        s.notes+=late
        for i,n in enumerate(s.notes):
            w=n.split()
            if w[0]=="place" and w[1].isdigit():
                ok={"miniboss":w[4] in kinds,"npc":f'"{w[4]}"' in npcs,"node":f'"{w[4]}"' in nodes}.get(w[3],True)
                if ok: s.notes[i]="!"+n
        L=["// "+l for l in s.head]
        L+=["zone "+s.id,"name "+s.name,"biome "+s.biome,f"map {s.map[0]} {s.map[1]}",f"seed {s.seed}"]
        L+=[f"exit {d} {t} {e}" for d,t,e in s.exits]
        L+=[f"legend {c} {spec}" for spec,c in s.legend.items()]
        for p in s.places:
            if len(p)==4: L.append("// "+p[3])
            L.append(f"place {p[0]} {p[1]} {p[2]}")
        L+=[n[1:] if n[0]=="!" else "// "+n for n in s.notes]
        L+=["grid"]+["".join(r) for r in s.g]+["end"]
        open(f"{OUT}/{s.id}.zone","w").write("\n".join(L)+"\n")
def show(z,x0=0,y0=0,x1=None,y1=None):
    for y in range(y0,(y1 or z.h-1)+1): print(f"{y:3} "+"".join(z.g[y][x0:(x1 or z.w-1)+1]))
