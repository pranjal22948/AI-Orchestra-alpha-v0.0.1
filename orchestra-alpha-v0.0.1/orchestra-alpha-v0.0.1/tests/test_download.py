import unittest
from download_model import download
class DownloadTests(unittest.TestCase):
    def test_bad_hash(self):
        with self.assertRaises(ValueError): download('https://example.com','unused','bad',1)
    def test_http(self):
        with self.assertRaises(ValueError): download('http://example.com','unused','a'*64,1)
