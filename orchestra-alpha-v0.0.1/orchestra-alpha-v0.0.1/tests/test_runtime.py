import tempfile, pathlib, sqlite3, unittest, urllib.request
from contextlib import closing
from runtime import run_lock, event, atomic_text, local_open, NoRedirect
from monitor import activity
class Runtime(unittest.TestCase):
    def test_lock(self):
        with tempfile.TemporaryDirectory() as d:
            with run_lock(pathlib.Path(d)):
                with self.assertRaises(RuntimeError):
                    with run_lock(pathlib.Path(d)): pass
    def test_events(self):
        with tempfile.TemporaryDirectory() as d:
            p=pathlib.Path(d)
            with closing(sqlite3.connect(p/'state.db')) as db:
                event(db,'run','planner','running'); event(db,'run','planner','completed')
            self.assertEqual(activity(p)[0]['status'],'completed')
            atomic_text(p/'state.md','ok'); self.assertEqual((p/'state.md').read_text(),'ok')
    def test_transport(self):
        with self.assertRaises(ValueError): local_open(urllib.request.Request('http://example.com'),1)
        with self.assertRaises(ValueError): NoRedirect().redirect_request(None,None,None,None,None,None)
