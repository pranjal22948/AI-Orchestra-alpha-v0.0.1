import unittest

import phase5_tournament


class Phase5TournamentTests(unittest.TestCase):
    def test_suite_has_64_tasks_covering_all_16_roles(self):
        self.assertEqual(len(phase5_tournament.SUITE_64), 64)
        roles = {t["role"] for t in phase5_tournament.SUITE_64}
        self.assertEqual(roles, set(phase5_tournament.SPECIALIST_ROLES_16))
        ids = {t["id"] for t in phase5_tournament.SUITE_64}
        self.assertEqual(len(ids), 64)

    def test_experiment_matrix_covers_all_required_dimensions(self):
        m = phase5_tournament.EXPERIMENT_MATRIX
        self.assertEqual(m["concurrency_levels"], [1, 2, 4, 6, 8])
        self.assertEqual(m["kv_cache_configs"], ["q4_0", "q8_0", "f16"])
        self.assertEqual(len(m["single_vs_multi_agent"]), 2)
        self.assertEqual(len(m["thinking_modes"]), 2)
        self.assertGreaterEqual(len(m["context_output_budgets"]), 3)
        self.assertGreaterEqual(len(m["hybrid_offload_profiles"]), 3)

    def test_mock_tournament_runs_and_enforces_provenance(self):
        srv, th = phase5_tournament._start_mock_tournament_server(delay_s=0.005)
        try:
            r = phase5_tournament.run_tournament(
                f"http://127.0.0.1:{srv.server_port}/v1",
                concurrency=4,
                evidence_class="mock",
            )
            self.assertEqual(r["workload_size"], 64)
            self.assertEqual(r["roles_covered"], 16)
            self.assertEqual(r["completed_answer_rate"], 1.0)
            self.assertEqual(r["verified_correctness"], 1.0)
            self.assertEqual(r["rubric_score"], 1.0)
            self.assertGreaterEqual(r["observed_peak_http_concurrency"], 2)
            with self.assertRaises(ValueError):
                phase5_tournament.run_tournament(
                    f"http://127.0.0.1:{srv.server_port}/v1",
                    concurrency=1,
                    evidence_class="physical-measured",
                    provenance={},
                )
        finally:
            srv.shutdown()
            srv.server_close()
            th.join()


if __name__ == "__main__":
    unittest.main()
