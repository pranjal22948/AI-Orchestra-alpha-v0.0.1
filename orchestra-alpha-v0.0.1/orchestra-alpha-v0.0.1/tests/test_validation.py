import pathlib,tempfile,unittest,xml.etree.ElementTree as ET
from unittest.mock import patch
from build_guard import rust_version,disk_checks
from windows_sandbox import configuration,stage
class Validation(unittest.TestCase):
    def test_old_rust_rejected(self):
        with patch('build_guard.subprocess.check_output',return_value='rustc 1.85.1'):
            with self.assertRaisesRegex(RuntimeError,'1.88'):rust_version()
        with patch('build_guard.subprocess.check_output',return_value='rustc 1.88.0'):
            self.assertEqual(rust_version(),'rustc 1.88.0')
    def test_disk_block(self):
        with tempfile.TemporaryDirectory() as d:
            with patch('build_guard.WSL',False),patch('build_guard.WINDOWS',False):
                _,errors=disk_checks([d],min_gib=10**6);self.assertTrue(errors)
    def test_wsl_host_disk_block(self):
        with tempfile.TemporaryDirectory() as d:
            with patch('build_guard.WSL',True),patch('build_guard.WINDOWS',False),patch('build_guard.host_live',return_value={'disks':[{'DeviceID':'C:','FreeSpace':2*2**30}]}):
                _,errors=disk_checks([d],min_gib=0);self.assertTrue(any('C:' in x for x in errors))
    def test_vm_config(self):
        r=configuration('C:/fixture & test').getroot()
        self.assertEqual(r.findtext('Networking'),'Disable');self.assertEqual(r.findtext('ClipboardRedirection'),'Disable')
        self.assertEqual(r.findtext('MappedFolders/MappedFolder/ReadOnly'),'true');self.assertEqual(len(r.findall('MappedFolders/MappedFolder')),1)
        self.assertEqual(ET.fromstring(ET.tostring(r)).findtext('MappedFolders/MappedFolder/HostFolder'),'C:/fixture & test')
    def test_vm_staging(self):
        with tempfile.TemporaryDirectory() as d:
            p=pathlib.Path(d);src=p/'fixture';src.mkdir();dst=p/'stage';dst.mkdir();(src/'ok.txt').write_text('hello')
            self.assertEqual(stage(src,dst),(1,5));self.assertEqual((dst/'ok.txt').read_text(),'hello')
            (src/'credential.txt').write_text('synthetic')
            with self.assertRaises(ValueError):stage(src,dst)

    def test_tuning_plan(self):
        from tuning_plan import recommend
        r=recommend(32768,22000,15000,20*2**30)
        self.assertEqual(r['initial_slots'],1);self.assertEqual(r['policy_slot_ceiling'],2);self.assertEqual(r['model_fit'],'unverified')
        self.assertEqual(recommend(16384,3000,None)['initial_slots'],0)
