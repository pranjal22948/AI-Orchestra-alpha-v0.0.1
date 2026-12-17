"""Loopback-only deterministic test fixture. Never a real model."""
import argparse,json,time
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
class Handler(BaseHTTPRequestHandler):
    def do_POST(self):
        if self.path!='/v1/chat/completions': self.send_error(404);return
        try:
            n=int(self.headers.get('Content-Length','0'))
            if not 0<n<=1048576: raise ValueError()
            data=json.loads(self.rfile.read(n)); assert isinstance(data['messages'],list)
        except (ValueError,KeyError,AssertionError): self.send_error(400);return
        if self.server.fail: self.send_error(503);return
        time.sleep(self.server.delay)
        b=json.dumps({'choices':[{'message':{'content':'MOCK ONLY: deterministic review fixture; no inference performed.'}}],'usage':{'prompt_tokens':0,'completion_tokens':0}}).encode();self.send_response(200);self.send_header('Content-Type','application/json');self.send_header('Content-Length',str(len(b)));self.end_headers()
        try: self.wfile.write(b)
        except (BrokenPipeError,ConnectionResetError): pass
    def log_message(self,*args): pass
if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--port',type=int,default=8080);p.add_argument('--fail',action='store_true');p.add_argument('--delay',type=float,default=0.05);a=p.parse_args();s=ThreadingHTTPServer(('127.0.0.1',a.port),Handler);s.fail=a.fail;s.delay=max(0,min(a.delay,30));print('MOCK ONLY',flush=True);s.serve_forever()
