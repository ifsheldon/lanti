"""ready.py APP N: two starts with nothing timed. The driver's compiled pipelines go to disk, and work/pics/ready-* shows what the scripts will click.

Not part of prepare.py: started again in the session it was filled in, Zotero stays at its loading bar (not looked into); in a new one it doesn't."""
from session import *
a,N=sys.argv[1],sys.argv[2]; s=Session()
try:
    need_gpu(s)
    for w in (12,6): p=launch(s,a,N); sleep(w); s.last().save(PICS/f'ready-{a}-{N}.png'); quit(p,s)
finally: s.end()
