"""Local transport and durable runtime events. No model selection changes."""
import contextlib, json, os, pathlib, sqlite3, time, urllib.request, urllib.parse
class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self,*args,**kwargs):
        raise ValueError('Inference redirects forbidden')
def local_open(req, timeout):
    u=urllib.parse.urlsplit(req.full_url)
    if u.scheme!='http' or u.hostname not in ('127.0.0.1','::1','localhost') or u.username or u.password or u.query or u.fragment:
        raise ValueError('Local inference only')
    return urllib.request.build_opener(urllib.request.ProxyHandler({}),NoRedirect()).open(req,timeout=timeout)
@contextlib.contextmanager
def run_lock(state):
    state=pathlib.Path(state)
    state.mkdir(parents=True,exist_ok=True,mode=0o700)
    with open(state/'run.lock','a') as f:
        try:
            if os.name=='nt':
                import msvcrt
                f.seek(0); msvcrt.locking(f.fileno(),msvcrt.LK_NBLCK,1)
            else:
                import fcntl
                fcntl.flock(f,fcntl.LOCK_EX|fcntl.LOCK_NB)
        except OSError: raise RuntimeError('Another run owns this state directory') from None
        yield

def event(db,run,role,status):
    db.execute('create table if not exists activity (run text, role text, status text, updated real, primary key(run,role))')
    db.execute('insert or replace into activity values (?,?,?,?)',(run,role,status,time.time())); db.commit()

def interrupt_running(db,run,roles):
    """Mark any active roles as interrupted when execution stops early."""
    now=time.time()
    db.execute('create table if not exists activity (run text, role text, status text, updated real, primary key(run,role))')
    for role in roles:
        db.execute("update activity set status='interrupted', updated=? where run=? and role=? and status='running'",(now,run,role))
    db.commit()

def atomic_text(path,text):
    import tempfile
    fd,name=tempfile.mkstemp(dir=path.parent)
    try:
        with os.fdopen(fd,'w',encoding='utf-8') as f: f.write(text); f.flush(); os.fsync(f.fileno())
        os.replace(name,path)
    finally:
        if os.path.exists(name): os.unlink(name)
