import json
import pathlib
import tempfile
import unittest
from unittest.mock import patch
from model_recommend import recommend, hardware, scenario, benchmark_template, apply_benchmarks

class ModelAdviceTests(unittest.TestCase):
    def setUp(self):
        # Synthetic hardware tests must not depend on a user's live RAM policy.
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        root = pathlib.Path(directory.name)
        (root / 'config').mkdir()
        self.settings_file = root / 'config/settings.json'
        self.settings_file.write_text(json.dumps({'min_ram_mib': 8192}), encoding='utf-8')
        patcher = patch('model_recommend.ROOT', root)
        patcher.start()
        self.addCleanup(patcher.stop)

    def test_benchmark_respects_higher_configured_reserve(self):
        h = scenario('legion-32')
        h['simulated'] = False
        b = benchmark_template(h)
        b['operator_attested'] = True
        b['rows'] = [dict(id='rana-9b-q6', engine='llama.cpp', quant='Q6_K',
            fit_mode='gpu-candidate', engine_version='fixture', artifact_sha256='b'*64,
            trials=12, accuracy=.9, median_tokens_s=25, median_ttft_s=.5,
            min_available_ram_mib=10000, guard_passed=True, peak_gpu_c=70,
            min_free_vram_mib=2000)]
        self.assertEqual(apply_benchmarks(recommend(h), b)['suggested_measured_trial'], 'rana-9b-q6')
        self.settings_file.write_text(json.dumps({'min_ram_mib': 10240}), encoding='utf-8')
        report = recommend(h)
        self.assertEqual(report['host_reserve_mib'], 10240)
        self.assertIsNone(apply_benchmarks(report, b)['suggested_measured_trial'])

    def test_gpu_target_and_basalt(self):
        r=recommend(scenario('legion-32')); by={c['id']:c for c in r['candidates']}
        self.assertEqual(r['suggested_first_trial'],'rana-9b-q4')
        self.assertEqual(by['qwen4-35b-basalt']['fit_status'],'blocked')
        self.assertEqual(by['qwen4-35b-q4']['fit_status'],'blocked')
        self.assertEqual(by['qwen38-27b-q4']['fit_status'],'offload-experimental')
        self.assertEqual(by['qwen35-27b-q4']['fit_status'],'offload-experimental')
        self.assertTrue(all(not c['local_fit_verified'] for c in r['candidates']))
    def test_cpu_and_disk(self):
        h=hardware(16384,15000,69,os_kind='windows');r=recommend(h)
        self.assertEqual(r['suggested_first_trial'],'qwen3-4b-q4')
        h['disk_free_gib']=2.6;self.assertIsNone(recommend(h)['suggested_first_trial'])
        self.assertTrue(all(not c['new_download_storage_ok'] for c in recommend(h)['candidates']))
    def test_wsl_unknown_host(self):
        h=hardware(32768,25000,100,os_kind='wsl');self.assertIsNone(recommend(h)['suggested_first_trial'])
    def test_benchmark_evidence(self):
        h=hardware(16384,15000,69,os_kind='windows',cpu='test');r=recommend(h);b=benchmark_template(h);b['operator_attested']=True
        row=dict(id='qwen3-4b-q4',engine='llama.cpp',quant='Q4_K_M',fit_mode='cpu-candidate',engine_version='fixture',artifact_sha256='a'*64,trials=12,accuracy=.9,median_tokens_s=10,median_ttft_s=.5,min_available_ram_mib=9000,guard_passed=True)
        b['rows']=[row]; self.assertEqual(apply_benchmarks(r,b)['suggested_measured_trial'],row['id'])
        b['mode']='mock';self.assertIsNone(apply_benchmarks(r,b)['suggested_measured_trial'])
        b['mode']='real';row['min_available_ram_mib']=100;self.assertIsNone(apply_benchmarks(r,b)['suggested_measured_trial'])
        row['min_available_ram_mib']=9000;b['hardware_identity']['cpu']='other';self.assertIsNone(apply_benchmarks(r,b)['suggested_measured_trial'])
    def test_simulated_and_unknown_gpu(self):
        h=scenario('legion-32');b=benchmark_template(h);b['operator_attested']=True;self.assertEqual(apply_benchmarks(recommend(h),b)['status'],'unverified')
        h=hardware(32768,24000,100,'NVIDIA RTX 5080',16000,gpu_total=None);self.assertFalse(any(c['fit_status']=='gpu-candidate' for c in recommend(h)['candidates']))

    def test_gpu_benchmark_order_and_thermal_guard(self):
        h=scenario('legion-32');h['simulated']=False;r=recommend(h);b=benchmark_template(h);b['operator_attested']=True
        common=dict(engine='llama.cpp',fit_mode='gpu-candidate',engine_version='fixture',artifact_sha256='b'*64,trials=12,accuracy=.9,median_tokens_s=20,median_ttft_s=.5,min_available_ram_mib=10000,guard_passed=True,peak_gpu_c=70,min_free_vram_mib=2000)
        q4=dict(common,id='rana-9b-q4',quant='Q4_K_M');q6=dict(common,id='rana-9b-q6',quant='Q6_K',median_tokens_s=25)
        b['rows']=[q4,q6];self.assertEqual(apply_benchmarks(r,b)['suggested_measured_trial'],q6['id'])
        q6['peak_gpu_c']=81;self.assertEqual(apply_benchmarks(r,b)['suggested_measured_trial'],q4['id'])
        q4['accuracy']=.5;self.assertIsNone(apply_benchmarks(r,b)['suggested_measured_trial'])
