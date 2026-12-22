"""speed.py N RUNS OUT: start, search and memory with the library alone, off the frames the compositor puts out.

Search is the search itself. Zotero waits 500 ms after a key for the next one; Enter searches at once, so for Zotero the clock starts at an Enter right after the last key. Lanti searches at the key."""
from session import *
import json
N,RUNS,OUT=sys.argv[1],int(sys.argv[2]),sys.argv[3]
# alternating, and each goes first half of the time
ORDER='lz'*(RUNS-RUNS//2)+'zl'*(RUNS//2)
TERM={'500':'0459','5000':'4597'}[N]
# title of the first row, its number alone, the search box
R={'l':((596,266,860,290),(636,266,676,290),(760,213)),'z':((560,290,800,314),(598,290,638,314),(1715,232))}
def ink(im,box):
    """The glyphs, whatever they are drawn on: a selected row is white on blue."""
    g=im.crop(box).convert('L'); h=g.histogram(); bg=max(range(256),key=h.__getitem__)
    return g.point([255 if abs(i-bg)>55 else 0 for i in range(256)])
def near(a,b):
    from PIL import ImageChops
    n=ImageChops.difference(a,b).histogram()[255]; k=max(b.histogram()[255],1); return n/k
def type_(s,c): s.tap(ord(c))
def search(s,a):
    """The last key. Returns the moment the search was asked for."""
    t=now(); type_(s,TERM[3])
    if a=='z': t=now(); s.tap(0xff0d)
    return t
s=Session(); ref={}
def trial(a,warm=False):
    title,num,box=R[a]; s.clear(); t=now(); p=launch(s,a,N)
    try:
        if warm:
            sleep(7)
            ref[a,0]=ink(s.last(),title); s.last().save(PICS/f'cal-{a}-{N}.png'); assert ref[a,0].histogram()[255]>300,'no title found'
        else:
            start=s.until(lambda im:near(ink(im,title),ref[a,0])<.12,t,20); assert start,'title never came'
            sleep(5)
        m,g,c=mem(p.pid),gpumem(p.pid),cpu(p.pid)
        s.click(*box); sleep(.4)
        for c1 in TERM[:3]: type_(s,c1); sleep(.12)
        s.last().save(PICS/f'typed-{a}-{N}.png') if warm else None; t=search(s,a)
        if warm:
            sleep(2); ref[a,1]=ink(s.last(),num); s.last().save(PICS/f'cal-{a}-{N}-found.png')
            assert near(ink(Image.open(PICS/f'cal-{a}-{N}.png'),num),ref[a,1])>.15,'the search changed nothing'   # else every frame would pass for the result
            return
        found=s.until(lambda im:near(ink(im,num),ref[a,1])<.04,t,6); assert found,'result never came'
        r=dict(app=a,n=N,start=round(start,1),search=round(found,1),pss=round(m,1),gpu=g,cpu=round(c,2)); print(json.dumps(r),flush=True)
        with open(OUT,'a') as f: f.write(json.dumps(r)+'\n')
    except AssertionError: s.last().save(PICS/f'bad-{a}-{N}.png'); raise
    finally: quit(p,s)
try:
    need_gpu(s)
    for a in 'lz': trial(a,True)
    for a in ORDER: trial(a)
finally: s.end()
