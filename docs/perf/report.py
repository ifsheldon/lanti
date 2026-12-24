"""report.py FILE...: medians and ranges."""
import json,sys,statistics as S
R=[json.loads(l) for f in sys.argv[1:] for l in open(f)]
who={'l':'Lanti','z':'Zotero'}
def line(name,unit,get,rows):
    v={a:[get(q) for q in rows if q['app']==a] for a in 'lz'}; m={a:S.median(v[a]) for a in v}
    print(f"  {name:<26}"+''.join(f"{who[a]} {m[a]:7.1f} {unit} ({min(v[a])}-{max(v[a])}, n={len(v[a])})   " for a in v)+(f"x{m['z']/m['l']:.1f}" if m['l'] else ''))
for n in ('500','5000'):
    r=[q for q in R if q.get('n')==n]
    if r:
        print(n,'references')
        for k,name,u in (('start','start','ms'),('search','search','ms'),('pss','memory','MB'),('gpu','GPU memory','MB'),('cpu','CPU, first 5 s','s')): line(name,u,lambda q:q[k],r)
r=[q for q in R if 'ten' in q]
if r:
    print('ten PDFs')
    for k,name in (('library','library alone'),('one','one open'),('ten','ten open'),('late','ten open, 15 s later')): line(name,'MB',lambda q:q[k][0],r)
    r1=[q for q in r if 'driver' in q]
    if r1: line('ten open, driver files','MB',lambda q:q['driver'],r1); line('ten open, the rest','MB',lambda q:q['ten'][0]-q['driver'],r1)
    line('ten open, GPU memory','MB',lambda q:q['ten'][1],r); line('idle CPU','%',lambda q:q['idle_cpu'],r)
