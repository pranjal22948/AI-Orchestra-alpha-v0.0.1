import unittest,threading,json,urllib.request
from readiness import evaluate
from mock_inference import Handler,ThreadingHTTPServer
class Readiness(unittest.TestCase):
    def test_cpu(self):
        r=evaluate(16000,7000,20);self.assertTrue(r['application_ready']);self.assertFalse(r['cpu_inference_candidate']);self.assertEqual(r['slots'],1)
    def test_gpu(self): self.assertEqual(evaluate(32000,18000,30,True)['slots'],2)
    def test_mock(self):
        s=ThreadingHTTPServer(('127.0.0.1',0),Handler);s.fail=False;s.delay=0;t=threading.Thread(target=s.serve_forever,daemon=True);t.start()
        try:
            q=urllib.request.Request('http://127.0.0.1:%d/v1/chat/completions'%s.server_port,data=b'{"messages":[]}');self.assertIn('MOCK ONLY',json.load(urllib.request.urlopen(q))['choices'][0]['message']['content'])
        finally:s.shutdown();s.server_close();t.join()
