"""A real GNOME Wayland session on the GPU, without a screen: windows, input, and the frames its compositor puts out."""
import os,sys,time,subprocess,tempfile,signal,threading,collections,re
from pathlib import Path
import gi
gi.require_version('Gst','1.0'); gi.require_version('GstApp','1.0')
from gi.repository import Gst,GstApp,Gio,GLib
from PIL import Image
DATA=Path(os.environ['LANTI_PERF']); WORK=DATA/'work'; PICS=WORK/'pics'
now=time.monotonic; sleep=time.sleep
NV='/usr/share/vulkan/icd.d/nvidia_icd.json'
W,H=2560,1440
class Session:
    """Call inside dbus-run-session with XDG_RUNTIME_DIR already private (see `perf`)."""
    def __init__(s,hz=60):
        s.rt=Path(os.environ['XDG_RUNTIME_DIR']); s.procs=[]
        log=open(s.rt/'session.log','w')
        def run(*c,**e):
            p=subprocess.Popen(c,stdout=log,stderr=log,env={**os.environ,**e}); s.procs.append(p); return p
        run('/usr/bin/pipewire'); sleep(.4); run('/usr/bin/wireplumber'); sleep(.4)
        run('/usr/bin/gnome-shell','--headless','--wayland','--no-x11','--virtual-monitor',f'{W}x{H}@{hz}','--wayland-display','wl-bench')
        t=now()
        while not (s.rt/'wl-bench').exists():
            if now()-t>30: raise RuntimeError('no compositor: '+(s.rt/'session.log').read_text()[-1500:])
            sleep(.1)
        s.bus=Gio.bus_get_sync(Gio.BusType.SESSION)
        for _ in range(100):
            try: rd=s.call('RemoteDesktop','/org/gnome/Mutter/RemoteDesktop','org.gnome.Mutter.RemoteDesktop','CreateSession')[0]; break
            except GLib.Error: sleep(.2)
        s.rd=rd
        sid=s.call('RemoteDesktop',rd,'org.freedesktop.DBus.Properties','Get',GLib.Variant('(ss)',('org.gnome.Mutter.RemoteDesktop.Session','SessionId')))[0]
        s.sc=s.call('ScreenCast','/org/gnome/Mutter/ScreenCast','org.gnome.Mutter.ScreenCast','CreateSession',GLib.Variant('(a{sv})',({'remote-desktop-session-id':GLib.Variant('s',sid)},)))[0]
        s.stream=s.call('ScreenCast',s.sc,'org.gnome.Mutter.ScreenCast.Session','RecordMonitor',GLib.Variant('(sa{sv})',('',{'cursor-mode':GLib.Variant('u',0)})))[0]
        loop=GLib.MainLoop(); node=[]
        s.bus.signal_subscribe(None,'org.gnome.Mutter.ScreenCast.Stream','PipeWireStreamAdded',s.stream,None,0,lambda *a:(node.append(a[5][0]),loop.quit()))
        GLib.timeout_add(8000,loop.quit)
        s.call('RemoteDesktop',rd,'org.gnome.Mutter.RemoteDesktop.Session','Start'); loop.run()
        s.frames=collections.deque(maxlen=400); s.spare=[]; s.cv=threading.Condition()
        Gst.init(None)
        s.pipe=Gst.parse_launch(f'pipewiresrc path={node[0]} always-copy=true ! video/x-raw,format=BGRx ! appsink name=a emit-signals=true sync=false max-buffers=64 drop=false')
        s.pipe.get_by_name('a').connect('new-sample',s.on); s.pipe.set_state(Gst.State.PLAYING)
        sleep(1.5); s.tap(0xff1b)   # out of the overview GNOME starts in
        s.move(2400,1300); sleep(1)   # the pointer is made at its first event, and a click right after is lost
    def call(s,svc,path,iface,m,args=None):
        r=s.bus.call_sync('org.gnome.Mutter.'+svc,path,iface,m,args,None,0,8000,None); return r.unpack()
    def on(s,a):
        t=now(); b=a.emit('pull-sample').get_buffer(); ok,m=b.map(Gst.MapFlags.READ)
        if m.size>=W*H*4:
            f=s.spare.pop() if s.spare else bytearray(W*H*4); f[:]=memoryview(m.data)[:W*H*4]
            with s.cv: s.frames.append((t,f)); s.cv.notify_all()
        b.unmap(m); return Gst.FlowReturn.OK
    def rds(s,m,sig,*v): s.call('RemoteDesktop',s.rd,'org.gnome.Mutter.RemoteDesktop.Session',m,GLib.Variant(sig,v))
    def key(s,sym,down): s.rds('NotifyKeyboardKeysym','(ub)',sym,down)
    def tap(s,*syms):
        for k in syms: s.key(k,True)
        for k in reversed(syms): s.key(k,False)
    def move(s,x,y): s.rds('NotifyPointerMotionAbsolute','(sdd)',s.stream,x,y)
    def click(s,x,y,n=1):
        s.move(x,y); sleep(.05)
        for _ in range(n): s.rds('NotifyPointerButton','(ib)',0x110,True); s.rds('NotifyPointerButton','(ib)',0x110,False)
    def last(s):
        with s.cv: f=s.frames[-1]
        return Image.frombuffer('RGB',(W,H),f[1],'raw','BGRX',0,1)
    def clear(s):
        """Keeps their memory for the next ones: given back, it holds up the next frame for about 1 ms for each of these (README, pitfall 18)."""
        with s.cv: s.spare.extend(f for _,f in s.frames); s.frames.clear()
    def until(s,ok,t0,limit):
        """ms from t0 to the first frame that shows it."""
        seen=t0
        while True:
            with s.cv:
                todo=[f for f in s.frames if f[0]>seen]
                if not todo:
                    if now()-t0>limit: return None
                    s.cv.wait(.05); continue
            for t,b in todo:
                seen=t
                if ok(Image.frombuffer('RGB',(W,H),b,'raw','BGRX',0,1)): return (t-t0)*1000
    def env(s,home):
        h=str(home); (WORK/'fake').mkdir(exist_ok=True); PICS.mkdir(exist_ok=True); (Path(h)/'.cache').mkdir(parents=True,exist_ok=True); e=dict(os.environ)
        for k in('DISPLAY','XAUTHORITY','READER_GPU','LIBGL_ALWAYS_SOFTWARE'): e.pop(k,None)
        e.update(WAYLAND_DISPLAY='wl-bench',GDK_BACKEND='wayland',MOZ_ENABLE_WAYLAND='1',VK_DRIVER_FILES=NV,VK_ICD_FILENAMES=NV,READER_DISABLE_UPDATES='1',GTK_USE_PORTAL='0',NO_AT_BRIDGE='1',LANTI_NET_FAKE=str(WORK/'fake'),RUNE_DIRS_ROOT=h,HOME=h,XDG_DATA_HOME=h+'/.local/share',XDG_CONFIG_HOME=h+'/.config',XDG_STATE_HOME=h+'/.local/state',XDG_CACHE_HOME=h+'/.cache')
        return e
    def end(s):
        s.pipe.set_state(Gst.State.NULL)
        for p in reversed(s.procs):
            p.terminate()
            try: p.wait(5)
            except subprocess.TimeoutExpired: p.kill(); p.wait()
def tree(pid):
    kids=collections.defaultdict(list)
    for d in Path('/proc').iterdir():
        if d.name.isdigit():
            try: kids[int(re.sub(r'.*\) \S ','',(d/'stat').read_text()).split()[0])].append(int(d.name))
            except (OSError,IndexError,ValueError): pass
    out=[pid]
    for q in out: out+=kids[q]
    return out
def mem(pid):
    t=0
    for q in tree(pid):
        try: t+=next(int(l.split()[1]) for l in open(f'/proc/{q}/smaps_rollup') if l.startswith('Pss:'))
        except (OSError,StopIteration): pass
    return t/1024
DRIVER=re.compile(r'nvidia|libcuda|/(libGL|libEGL|libOpenGL|libgbm|libdrm|libvulkan|libgallium|libLLVM|dri/)',re.I)
def driver(pid):
    """The part of mem() that is the graphics driver's files: NVIDIA's, and the system's own that come with them (Mesa, LLVM). What the driver allocates besides can't be told from the app's."""
    t=0
    for q in tree(pid):
        ours=False
        try:
            for l in open(f'/proc/{q}/smaps'):
                if re.match(r'[0-9a-f]+-[0-9a-f]+ ',l): ours=bool(DRIVER.search(l.split(None,5)[5] if len(l.split(None,5))>5 else ''))
                elif ours and l.startswith('Pss:'): t+=int(l.split()[1])
        except OSError: pass
    return t/1024
def cpu(pid):
    t=0
    for q in tree(pid):
        try: f=re.sub(r'.*\) \S ','',open(f'/proc/{q}/stat').read()).split(); t+=int(f[10])+int(f[11])
        except OSError: pass
    return t/os.sysconf('SC_CLK_TCK')
def gpumem(pid):
    """What the driver says these processes hold on the GPU (one pool with the system's memory on this machine)."""
    x=subprocess.run(['nvidia-smi','-q','-d','PIDS'],capture_output=True,text=True).stdout; ids=set(tree(pid)); t=0
    for b in x.split('Process ID')[1:]:
        q=int(re.search(r': (\d+)',b)[1]); m=re.search(r'Used GPU Memory\s*: (\d+) MiB',b)
        if q in ids and m: t+=int(m[1])
    return t
NAME={'l':'Lanti','z':'Zotero'}
def home(app,N): return WORK/f'{NAME[app].lower()}-{N}'
def cmd(app,N):
    if app=='l': return [str(DATA/'apps/lanti/lanti-desktop')]
    return [str(DATA/'apps/zotero/zotero'),'-no-remote','-profile',str(home(app,N)/'profile')]
def need_gpu(s):
    """Without the card both apps draw on the CPU and say nothing."""
    if 'Created gbm renderer' not in (s.rt/'session.log').read_text(): sys.exit('no GPU: the compositor could not open /dev/dri (see README)')
def launch(s,app,N,**e):
    h=home(app,N); log=open(h/'run.log','w')
    return subprocess.Popen(cmd(app,N),env={**s.env(h),**e},stdout=log,stderr=log)
def quit(p,s=None):
    """As closing the window would: Ctrl+Q, then a signal if that does nothing."""
    if s: s.key(0xffe3,True); s.key(0x71,True); s.key(0x71,False); s.key(0xffe3,False)
    try: p.wait(8)
    except subprocess.TimeoutExpired:
        for q in reversed(tree(p.pid)):
            try: os.kill(q,signal.SIGTERM)
            except OSError: pass
        p.wait(8)
    sleep(.4)
