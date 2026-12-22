"""prepare.py APP N: fills one app's library from nothing. N is 500, 5000 or pdf (500 and ten papers with their PDFs)."""
from session import *
import json,shutil,sqlite3,urllib.error,urllib.request
a,N=sys.argv[1],sys.argv[2]; h=home(a,N); PDFS=sorted((DATA/'pdfs').glob('*.pdf')); assert len(PDFS)==10
if h.exists(): shutil.rmtree(h)
h.mkdir(parents=True)
def entry(key,title): return f'@article{{{key},\n  title = {{{title}}},\n  author = {{Lee, Jane}},\n  year = {{2024}},\n  journal = {{Signal Processing}},\n}}\n'
bib=''.join(entry(f'lee2024paper{i:04d}',f'Paper {i:04d} on neural signal processing') for i in range(1,(5000 if N=='5000' else 500)+1))
papers=[(f'zqpdf{i:02d}',f'zqpdf {i:02d} {f.stem}',f) for i,f in enumerate(PDFS)] if N=='pdf' else []
s=Session()
try:
    if a=='l':
        L=str(DATA/'apps/lanti/lanti'); e=s.env(h); pj=['--project',str(h/'project')]
        def lib(*c): subprocess.run([L,'lib',*c],env=e,check=True,capture_output=True)
        lib('init',str(h/'project'),'--set-global'); b=h/'refs.bib'
        b.write_text(bib); lib('add',str(b),*pj)
        if papers:
            b.write_text(''.join(entry(k,t) for k,t,_ in papers)); lib('add',str(b),*pj)
            for k,_,f in papers: lib('add',str(f),'--to',k,*pj)
        f=h/'state/reifying.lanti/session.json'; f.parent.mkdir(parents=True,exist_ok=True)
        f.write_text(json.dumps({'version':1,'active':0,'sidebar':False,'sidebar_panel':'outline','tabs':[],'project':str(h/'project'),'window':{'position':[0,0],'size':[1920,1080],'scale':1.0,'maximized':False}}))
        print(a,N,'items',sum(1 for _ in (h/'project/refs').iterdir()),'pdfs',len(list((h/'project/refs').rglob('*.pdf'))))
    else:
        port=23300+{'500':1,'5000':2,'pdf':3}[N]; u=h/'profile/user.js'; u.parent.mkdir(); (h/'data').mkdir(); z='extensions.zotero.'
        prefs={z+'dataDir':str(h/'data'),z+'useDataDir':True,z+'firstRun2':False,z+'firstRunGuidance':False,z+'automaticRepositoryUpdates':False,z+'sync.autoSync':False,
          z+'sync.reminder.setUp.enabled':False,z+'sync.reminder.autoSync.enabled':False,z+'httpServer.enabled':True,z+'httpServer.port':port,'app.update.enabled':False,'datareporting.healthreport.uploadEnabled':False}
        def save(): u.write_text(''.join(f'user_pref("{k}", {json.dumps(v)});\n' for k,v in prefs.items()))
        save(); (h/'profile/xulstore.json').write_text(json.dumps({'chrome://zotero/content/zoteroPane.xhtml':{'main-window':{'screenX':'0','screenY':'0','width':'1920','height':'1080','sizemode':'normal'}}}))
        p=launch(s,a,N)
        def post(ep,data,**k):
            q=urllib.request.Request(f'http://127.0.0.1:{port}/connector/{ep}',data=data,headers={'X-Zotero-Connector-API-Version':'3','User-Agent':'bench',**k}); assert urllib.request.urlopen(q,timeout=580).status==201
        for _ in range(120):
            try: urllib.request.urlopen(f'http://127.0.0.1:{port}/connector/ping',timeout=2); break
            except OSError: sleep(.5)
        sleep(3); s.click(2187,232); sleep(1)   # "You've been upgraded to Zotero ..": Done, or every row sits lower
        post('import?session=refs',bib.encode(),**{'Content-Type':'application/x-bibtex'})
        for k,t,f in papers:   # a BibTeX import by this road leaves files out, so as the browser's button saves them
            post('saveItems',json.dumps(dict(sessionID=k,uri='http://localhost/x',items=[dict(id=k,itemType='journalArticle',title=t,creators=[dict(firstName='Jane',lastName='Lee',creatorType='author')],date='2024',publicationTitle='Signal Processing',tags=[],notes=[],attachments=[])])).encode(),**{'Content-Type':'application/json'})
            post(f'saveAttachment?sessionID={k}',f.read_bytes(),**{'Content-Type':'application/pdf','X-Metadata':json.dumps(dict(id=k+'f',parentItemID=k,title='PDF',url='http://localhost/x.pdf',contentType='application/pdf'))})
        sleep(15 if papers else 3); quit(p,s)   # it reads each PDF's text once
        prefs[z+'httpServer.enabled']=False; save()
        c=sqlite3.connect(f'file:{h}/data/zotero.sqlite?mode=ro',uri=True); one=lambda q:c.execute(q).fetchone()[0]
        print(a,N,'items',one("select count(*) from items where itemTypeID not in (select itemTypeID from itemTypes where typeName in ('attachment','note'))"),'pdfs',one("select count(*) from itemAttachments where contentType='application/pdf'"))
finally: s.end()
