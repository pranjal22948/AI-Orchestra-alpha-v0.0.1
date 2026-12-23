import unittest
from unittest.mock import patch, MagicMock
import json
import sys
from io import StringIO

class TestTelemetryCLI(unittest.TestCase):
    def setUp(self):
        self.maxDiff = None
        
    @patch('telemetry_cli.memory_mib')
    @patch('telemetry_cli.host_live')
    @patch('telemetry_cli.cpu_temps')
    @patch('telemetry_cli.physical_free_gib')
    @patch('telemetry_cli.command')
    def test_human_output(self, mock_command, mock_physical_free_gib, mock_cpu_temps, mock_host_live, mock_memory_mib):
        """Test default human-readable output."""
        mock_memory_mib.return_value = (16384, 8192)
        mock_host_live.return_value = {'cpu': 45.2, 'ac': True}
        mock_cpu_temps.return_value = [65.0, 70.0]
        mock_physical_free_gib.return_value = 123.456
        mock_command.return_value = 'GPU: Tesla [1234/16384 MiB | 45% | 55°C | 80W/125W]'
        
        from telemetry_cli import print_human, collect_telemetry
        
        telemetry = collect_telemetry()
        
        # Capture output
        output = StringIO()
        sys.stdout = output
        print_human(telemetry)
        sys.stdout = sys.__stdout__
        
        lines = output.getvalue().strip().split('\n')
        self.assertEqual(len(lines), 4)
        self.assertIn('RAM: 8192 / 16384 MiB', lines[0])
        self.assertIn('CPU host load: 45.2', lines[0])
        self.assertIn('CPU temperatures: [65.0, 70.0]', lines[1])
        self.assertIn('AC: True', lines[1])
        self.assertIn('Free disk (conservative): 123.5 GiB', lines[2])
        self.assertEqual(lines[3], 'GPU: Tesla [1234/16384 MiB | 45% | 55°C | 80W/125W]')
    
    @patch('telemetry_cli.memory_mib')
    @patch('telemetry_cli.host_live')
    @patch('telemetry_cli.cpu_temps')
    @patch('telemetry_cli.physical_free_gib')
    @patch('telemetry_cli.command')
    def test_json_output(self, mock_command, mock_physical_free_gib, mock_cpu_temps, mock_host_live, mock_memory_mib):
        """Test JSON output mode."""
        mock_memory_mib.return_value = (16384, 8192)
        mock_host_live.return_value = {'cpu': 45.2, 'ac': True}
        mock_cpu_temps.return_value = [65.0, 70.0]
        mock_physical_free_gib.return_value = 123.456
        mock_command.return_value = 'GPU: Tesla [1234/16384 MiB | 45% | 55°C | 80W/125W]'
        
        # Run the script with --json
        output = StringIO()
        sys.stdout = output
        
        # Import the module functions
        from telemetry_cli import collect_telemetry
        
        # Collect telemetry
        telemetry = collect_telemetry()
        
        # Output JSON
        print(json.dumps(telemetry))
        
        sys.stdout = sys.__stdout__
        
        result = output.getvalue().strip()
        
        # Parse JSON
        data = json.loads(result)
        
        # Verify all required keys
        self.assertIn('ram_used_mib', data)
        self.assertIn('ram_total_mib', data)
        self.assertIn('cpu_host_load', data)
        self.assertIn('cpu_temperatures', data)
        self.assertIn('ac_status', data)
        self.assertIn('physical_free_gib', data)
        self.assertIn('gpu', data)
        
        # Verify values
        self.assertEqual(data['ram_used_mib'], 8192)
        self.assertEqual(data['ram_total_mib'], 16384)
        self.assertEqual(data['cpu_host_load'], 45.2)
        self.assertEqual(data['cpu_temperatures'], [65.0, 70.0])
        self.assertEqual(data['ac_status'], True)
        self.assertAlmostEqual(data['physical_free_gib'], 123.456, places=2)
        self.assertEqual(data['gpu'], 'GPU: Tesla [1234/16384 MiB | 45% | 55°C | 80W/125W]')
    
    @patch('telemetry_cli.memory_mib')
    @patch('telemetry_cli.host_live')
    @patch('telemetry_cli.cpu_temps')
    @patch('telemetry_cli.physical_free_gib')
    @patch('telemetry_cli.command')
    def test_human_output_unchanged(self, mock_command, mock_physical_free_gib, mock_cpu_temps, mock_host_live, mock_memory_mib):
        """Test that human output is unchanged from original."""
        mock_memory_mib.return_value = (16384, 8192)
        mock_host_live.return_value = {'cpu': 45.2, 'ac': True}
        mock_cpu_temps.return_value = [65.0, 70.0]
        mock_physical_free_gib.return_value = 123.456
        mock_command.return_value = 'GPU: Tesla [1234/16384 MiB | 45% | 55°C | 80W/125W]'
        
        from telemetry_cli import print_human, collect_telemetry
        
        telemetry = collect_telemetry()
        
        # Capture output
        output = StringIO()
        sys.stdout = output
        print_human(telemetry)
        sys.stdout = sys.__stdout__
        
        lines = output.getvalue().strip().split('\n')
        
        # Expected output should match original format exactly
        expected_lines = [
            'RAM: 8192 / 16384 MiB | CPU host load: 45.2',
            'CPU temperatures: [65.0, 70.0] | AC: True',
            'Free disk (conservative): 123.5 GiB',
            'GPU: Tesla [1234/16384 MiB | 45% | 55°C | 80W/125W]'
        ]
        
        self.assertEqual(lines, expected_lines)

if __name__ == '__main__':
    unittest.main()
