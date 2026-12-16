"""Real local HTTP and SQLite, deterministic fake telemetry and model."""
import json, pathlib, sqlite3, subprocess, tempfile, threading, time, unittest, urllib.request
from contextlib import contextmanager, closing
from unittest.mock import patch
from http.server import ThreadingHTTPServer
import orchestra, monitor
from mock_inference import Handler

@contextmanager
def server(handler):
    s=ThreadingHTTPServer(('127.0.0.1',0),handler)
    s.fail=False;s.delay=0;s.calls=[];s.fail_on=set();s.invalid=False;s.active=0;s.peak=0;s.guard=threading.Lock()
    t=threading.Thread(target=s.serve_forever,daemon=True);t.start()
    try: yield s
    finally:s.shutdown();s.server_close();t.join()

class Tracking(Handler):
    def do_POST(self):
        with self.server.guard:
            self.server.calls.append(time.monotonic()); n=len(self.server.calls)
            self.server.active+=1;self.server.peak=max(self.server.peak,self.server.active)
        try:
            if n in self.server.fail_on: self.send_error(503);return
            if self.server.invalid:
                self.send_response(200);self.end_headers();self.wfile.write(b'{"choices":[]}');return
            super().do_POST()
        finally:
            with self.server.guard:self.server.active-=1

class Integration(unittest.TestCase):
    def setUp(self):
        self.tmp=tempfile.TemporaryDirectory();self.addCleanup(self.tmp.cleanup)
        self.root=pathlib.Path(self.tmp.name);self.repo=self.root/'repo';self.repo.mkdir();self.state=self.root/'state'
        subprocess.run(['git','init','-q',str(self.repo)],check=True)
        (self.repo/'sample.py').write_text('print("fixture")',encoding='utf-8')
        subprocess.run(['git','-C',str(self.repo),'add','sample.py'],check=True)
        self.c=orchestra.settings();self.c.update(slots=2,context_pool=16384,timeout=2);self.c['profiles']['balanced']=2
        self.telemetry=patch('orchestra.telemetry',return_value=dict(total=32000,ram=24000,vram=8000,temp=50,psi=0));self.telemetry.start();self.addCleanup(self.telemetry.stop)
    def config(self,s):self.c['base_url']=f'http://127.0.0.1:{s.server_port}/v1'
    def run_review(self,resume=False):return orchestra.run(self.repo.resolve(),'review fixture',self.c,'balanced',self.state,resume)
    def test_dag_concurrency_and_resume(self):
        with server(Tracking) as s:
            self.config(s);s.delay=.05;s.fail_on={3}
            with self.assertRaises(RuntimeError):self.run_review()
            with closing(sqlite3.connect(self.state/'state.db')) as db:
                done={r for r, in db.execute('select role from results')}
                self.assertTrue({'architect','planner'}<=done);self.assertLess(len(done),len(orchestra.DAG))
            initial=len(s.calls);s.fail_on.clear();results=self.run_review(True)
            self.assertEqual(set(results),set(orchestra.DAG));self.assertEqual(len(s.calls)-initial,len(orchestra.DAG)-len(done))
            self.assertEqual(s.peak,2);self.assertTrue(all('MOCK ONLY' in r['text'] for r in results.values()))
            with closing(sqlite3.connect(self.state/'state.db')) as db:
                self.assertEqual(db.execute("select count(*) from activity where status='completed'").fetchone()[0],len(orchestra.DAG))
                self.assertEqual(db.execute('select count(*) from results').fetchone()[0],len(orchestra.DAG))
            calls=len(s.calls);self.run_review(True);self.assertEqual(len(s.calls),calls)
            self.assertIn('MOCK ONLY',(self.state/'STATE.md').read_text())
    def test_invalid_response_and_pressure(self):
        with server(Tracking) as s:
            self.config(s);s.invalid=True
            with self.assertRaises(RuntimeError):self.run_review()
            before=len(s.calls)
            with patch('orchestra.telemetry',return_value=dict(total=32000,ram=1,vram=8000,temp=50,psi=0)):
                with self.assertRaisesRegex(RuntimeError,'Resource pressure'):self.run_review(True)
            self.assertEqual(len(s.calls),before)
    def test_timeout(self):
        with server(Tracking) as s:
            self.config(s);s.delay=.25;self.c['timeout']=.05
            with self.assertRaises(RuntimeError):self.run_review()
            time.sleep(.3)
    def test_monitor_http_no_model(self):
        m=monitor.Monitor(self.state,1)
        row,_=monitor.sample(self.state,monitor.cpu());m.history.append(row)
        with server(monitor.handler(m)) as s:
            url=f'http://127.0.0.1:{s.server_port}'
            with urllib.request.urlopen(url,timeout=3) as r:
                body=r.read();self.assertIn(b'Machine &amp; agent monitor',body);self.assertIn(b'Suggested model trials',body)
            with urllib.request.urlopen(url+'/api/status',timeout=3) as r:
                data=json.load(r);self.assertIn('memory_pressure',data['history'][0]);self.assertIn('gpus',data['history'][0]);self.assertIn('candidates',data['model_advice']);self.assertGreaterEqual(len(data['model_advice']['candidates']),11)
            q=urllib.request.Request(url,headers={'Host':'example.invalid'})
            with self.assertRaises(urllib.error.HTTPError) as e:urllib.request.urlopen(q,timeout=3)
            self.assertEqual(e.exception.code,403)
    def test_default_profile(self):self.assertIn(orchestra.settings()['default_profile'],orchestra.settings()['profiles'])
