import unittest

import phase5_tournament


class Phase5TournamentTests(unittest.TestCase):
    def test_suite_has_128_tasks_covering_all_16_roles_and_splits(self):
        self.assertEqual(len(phase5_tournament.SUITE_128), 128)
        roles = {t["role"] for t in phase5_tournament.SUITE_128}
        self.assertEqual(roles, set(phase5_tournament.SPECIALIST_ROLES_16))
        ids = {t["id"] for t in phase5_tournament.SUITE_128}
        self.assertEqual(len(ids), 128)
        dev = [t for t in phase5_tournament.SUITE_128 if t["split"] == "dev"]
        held = [t for t in phase5_tournament.SUITE_128 if t["split"] == "held_out"]
        self.assertEqual(len(dev), 96)
        self.assertEqual(len(held), 32)
        # Programmatic answer-key audit: every mock_answer must pass its own evaluator
        # and every arithmetic prompt must match independent AST evaluation.
        import re
        for t in phase5_tournament.SUITE_128:
            ev = t["evaluator"](t["mock_answer"])
            self.assertEqual(ev["correctness"], 1.0, f"Answer key failed self-audit: {t['id']}")
            m = re.search(r"Compute \(([^)]+)\)", t["prompt"])
            if m and "Let X =" not in t["prompt"]:
                expr = t["prompt"].split("Compute ", 1)[1].split(". Reply", 1)[0]
                self.assertEqual(str(eval(expr, {"__builtins__": {}}, {})), t["mock_answer"], t["id"])

    def test_experiment_matrix_covers_all_required_dimensions(self):
        m = phase5_tournament.EXPERIMENT_MATRIX
        self.assertEqual(m["concurrency_levels"], [1, 2, 4, 6, 8])
        self.assertEqual(m["kv_cache_configs"], ["q4_0", "q8_0", "f16"])
        self.assertGreaterEqual(len(m["single_vs_multi_agent"]), 3)
        self.assertEqual(len(m["thinking_modes"]), 2)
        self.assertGreaterEqual(len(m["context_output_budgets"]), 4)
        self.assertGreaterEqual(len(m["hybrid_offload_profiles"]), 3)

    def test_mock_tournament_runs_and_enforces_provenance(self):
        srv, th = phase5_tournament._start_mock_tournament_server(delay_s=0.002)
        try:
            r = phase5_tournament.run_tournament(
                f"http://127.0.0.1:{srv.server_port}/v1",
                concurrency=4,
                evidence_class="mock",
            )
            self.assertEqual(r["workload_size"], 128)
            self.assertEqual(r["dev_tasks"], 96)
            self.assertEqual(r["held_out_tasks"], 32)
            self.assertEqual(r["roles_covered"], 16)
            self.assertEqual(r["completed_answer_rate"], 1.0)
            self.assertEqual(r["verified_correctness"], 1.0)
            self.assertEqual(r["rubric_score"], 1.0)
            self.assertGreater(r["correct_completed_tasks_per_second"], 0.0)
            self.assertIsNotNone(r["latency_stats"])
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
