import unittest
from orchestra import settings,limit,DAG,ROLES
class Core(unittest.TestCase):
 def test_limits(self):
  c=settings(); self.assertEqual(limit(c,'performance',dict(ram=32000,vram=4000,temp=60)),4); self.assertEqual(limit(c,'balanced',dict(ram=100,vram=4000,temp=60)),0); self.assertEqual(limit(c,'gaming',dict(ram=32000,vram=4000,temp=60)),0)
 def test_graph(self):
  done=set()
  while len(done)<len(DAG):
   ready={r for r,d in DAG.items() if r not in done and set(d)<=done}; self.assertTrue(ready); done|=ready
  self.assertTrue(set(DAG)<=set(ROLES))
