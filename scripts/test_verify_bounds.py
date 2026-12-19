"""No Rust compilation is needed to exercise package selection and hard limits."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import verify


class VerifyBoundsTests(unittest.TestCase):
    def test_unit_builds_only_requested_package(self):
        popen = subprocess.Popen
        with patch.object(verify, "Slot", return_value=verify.Gate()), patch(
            "verify.subprocess.Popen",
            side_effect=lambda args, **kw: popen([sys.executable, "-c", "print('not a Cargo record')"], **kw),
        ) as launch:
            self.assertEqual(verify.compile_tests(True, crates=["sim_preview"]), [])
        argv = launch.call_args.args[0]
        self.assertEqual(argv[argv.index("-p"):], ["-p", "sim_preview"])

    def test_compiler_timeout_ends_silent_process(self):
        popen = subprocess.Popen
        with patch.object(verify, "Slot", return_value=verify.Gate()), patch.dict(
            os.environ, ISLE_TEST_BUILD_TIMEOUT="0.2"
        ), patch("verify.subprocess.Popen",
                 side_effect=lambda args, **kw: popen([sys.executable, "-c", "import time; time.sleep(20)"], **kw)):
            with self.assertRaisesRegex(TimeoutError, "test compilation exceeded"):
                verify.compile_tests(False, crates=["sim_core"])

    def test_test_duration_is_reported_but_not_a_default_failure(self):
        flags = verify.test_time_flags("unit", False, {})
        self.assertIn("--report-time", flags)
        self.assertNotIn("--ensure-time", flags)
        env = {"ISLE_TEST_BUDGET_UNIT": "10000,30000"}
        self.assertIn("--ensure-time", verify.test_time_flags("unit", False, env))
        self.assertNotIn("--ensure-time", verify.test_time_flags("integration", False, env))
        self.assertNotIn("--ensure-time", verify.test_time_flags("unit", True, env))

    def test_wait_for_build_slot_is_finite(self):
        with tempfile.TemporaryDirectory() as td, patch.object(verify, "LOCKDIR", td), patch.dict(
            verify.SLOTS, build=1
        ), patch.dict(os.environ, ISLE_SLOT_TIMEOUT="0"):
            with verify.Slot("build"):
                with self.assertRaisesRegex(TimeoutError, "no build slot"):
                    with verify.Slot("build"):
                        self.fail("another lock holder must not be interrupted")


if __name__ == "__main__":
    unittest.main()
