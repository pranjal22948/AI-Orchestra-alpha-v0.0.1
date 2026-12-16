import unittest
from adaptive import policy
from orchestra import limit,settings
class Adaptive(unittest.TestCase):
 def test_profiles(self):
  self.assertEqual(policy(31000)['slots'],2)
  self.assertEqual(policy(63000)['slots'],4)
  self.assertEqual(policy(31000,True)['reserve'],5120)
 def test_pressure(self):
  c=settings(); t=dict(total=31000,ram=20000,vram=4000,temp=60,psi=0)
  self.assertEqual(limit(c,'performance',t),2)
  t['psi']=6; self.assertEqual(limit(c,'performance',t),0)
