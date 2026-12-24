"""pdfs.py RUNS OUT: what each app holds with its library alone, then with ten papers open at once."""
from session import *
import json
RUNS,OUT=int(sys.argv[1]),sys.argv[2]; ORDER=('lzzl'*RUNS)[:2*RUNS]
G={'l':dict(box=(760,213),x=720,y=278,dy=32,back=(384,163)),'z':dict(box=(1715,232),x=680,y=302,dy=28,back=(440,195))}
LS=home('l','pdf')/'state/reifying.lanti/session.json'; ZS=home('z','pdf')/'profile/session.json'
def reset(a):
    """No tabs from the run before."""
    if a=='l': j=json.loads(LS.read_text()); j.update(tabs=[],active=0); LS.write_text(json.dumps(j))
    else: ZS.unlink(missing_ok=True)
def tabs(a):
    if a=='l': return len(json.loads(LS.read_text())['tabs'])
    return ZS.read_text().count('"type":"reader')
s=Session()
try:
    need_gpu(s)
    for k,a in enumerate(ORDER):
        g=G[a]; reset(a); p=launch(s,a,'pdf')
        try:
            sleep(7); base=(mem(p.pid),gpumem(p.pid))
            s.click(*g['box']); sleep(.5)
            for c in 'zqpdf': s.tap(ord(c)); sleep(.1)
            sleep(1.5); s.last().save(PICS/f'pdf-{a}-rows.png')
            for i in range(10):
                if i: s.click(*g['back']); sleep(.7)
                s.click(g['x'],g['y']+i*g['dy'],2); sleep(2.2)
                if i==0: s.last().save(PICS/f'pdf-{a}-one.png'); one=(mem(p.pid),gpumem(p.pid))
            sleep(5); s.last().save(PICS/f'pdf-{a}-ten{k}.png'); ten=(mem(p.pid),gpumem(p.pid)); drv=driver(p.pid); c0=cpu(p.pid); sleep(15); late=(mem(p.pid),gpumem(p.pid))
            r=dict(app=a,library=[round(x) for x in base],one=[round(x) for x in one],ten=[round(x) for x in ten],late=[round(x) for x in late],driver=round(drv),idle_cpu=round((cpu(p.pid)-c0)/15*100,1),procs=len(tree(p.pid)))
        finally: quit(p,s)
        r['tabs']=tabs(a); assert r['tabs']==10,f"{r['tabs']} papers open, not 10: see work/pics"; print(json.dumps(r),flush=True); open(OUT,'a').write(json.dumps(r)+'\n')
finally: s.end()
