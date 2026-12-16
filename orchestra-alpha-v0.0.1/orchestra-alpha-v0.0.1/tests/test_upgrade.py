import unittest
from tournament import endpoint,rank
class Upgrade(unittest.TestCase):
 def test_endpoint(self):
  self.assertEqual(endpoint('http://127.0.0.1:8080/v1/'),'http://127.0.0.1:8080/v1')
  for u in ('https://example.com','http://127.0.0.1@example.com','file:///tmp/x'):
   with self.assertRaises(ValueError): endpoint(u)
 def test_rank(self):
  self.assertEqual(rank([{'accuracy':0.5,'median_seconds':1},{'accuracy':1,'median_seconds':5}])[0]['accuracy'],1)
