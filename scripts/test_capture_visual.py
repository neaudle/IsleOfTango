"""Run with python -m unittest scripts/test_capture_visual.py."""

import contextlib
import io
import json
import os
import runpy
import tempfile
import unittest
from unittest import mock
from pathlib import Path

from PIL import Image, ImageDraw, ImageStat

capture = runpy.run_path(str(Path(__file__).with_name("capture-visual.py")))
scene_verdict = capture["scene_verdict"]
pillow_python = capture["pillow_python"]


class CaptureTests(unittest.TestCase):
    @mock.patch("subprocess.run")
    @mock.patch("os.access", return_value=True)
    def test_mac_capture_selects_different_python_with_pillow(self, _access, run):
        run.side_effect = [mock.Mock(returncode=1), mock.Mock(returncode=0)]
        installed = ("/bin/python3", "/first/python3", "/second/python3")
        self.assertIsNone(pillow_python("/bin/python3", "win32", installed))
        run.assert_not_called()
        self.assertEqual(pillow_python("/bin/python3", "darwin", installed), "/second/python3")
        self.assertEqual([call.args[0][0] for call in run.call_args_list], list(installed[1:]))
        self.assertTrue(all(call.args[0][1] == "-I" for call in run.call_args_list))

    def test_flat_world_with_busy_hud(self):
        frame = Image.new("RGB", (320, 200), "#4788bd")
        draw = ImageDraw.Draw(frame)
        draw.rectangle((0, 0, 319, 23), fill="#102030")
        for x in range(0, 320, 40):
            draw.rectangle((x, 2, x + 37, 21), outline="cyan")
            draw.text((x + 3, 4), "Town", fill="white")

        # The old whole-frame check passes even when only the HUD drew.
        self.assertGreaterEqual(sum(ImageStat.Stat(frame).stddev) / 3, 6)
        self.assertIn("FAIL", scene_verdict(frame))
        draw.rectangle((158, 98, 161, 101), fill="white")
        self.assertIn("FAIL", scene_verdict(frame))

    def test_dim_buildings_at_night(self):
        frame = Image.new("RGB", (320, 200), (6, 8, 14))
        draw = ImageDraw.Draw(frame)
        for x in range(80, 240, 32):
            draw.rectangle((x, 88, x + 19, 113), fill=(10, 12, 18))
        self.assertEqual(scene_verdict(frame), "ok")

    def test_small_island_in_wide_sea(self):
        frame = Image.new("RGB", (320, 200), "#4788bd")
        ImageDraw.Draw(frame).ellipse((104, 80, 127, 91), fill="#667748")
        self.assertEqual(scene_verdict(frame), "ok")

    def test_bay_street_and_shore_are_different_named_views(self):
        self.assertEqual(capture["SCENES"]["bay-shore"],
                         (42, 5100, ["--capture-town", "20030", "620", "200"], "town.png"))
        self.assertNotEqual(capture["SCENES"]["bay-street"][2], capture["SCENES"]["bay-shore"][2])

    def test_surf_pair_matches_seed_minute_span_and_wind(self):
        cape, bay = capture["SCENES"]["cape-surf"], capture["SCENES"]["bay-surf"]
        self.assertEqual(cape[:2], bay[:2])
        self.assertEqual(cape[2][3:], bay[2][3:])
        self.assertIn("--force-wind", cape[2])

    def test_news_max_sequence_requires_bounded_ordered_live_samples(self):
        sequence = [Path(f"news-max-{index}.png") for index in (1, 2, 3)]
        samples = [
            {"image": frame.name, "minute": minute, "elapsed_seconds": elapsed,
             "event": event, "subject": "Harbor", "story_phase": "earlier",
             "news": True, "follow_stories": True, "camera_mode": "news director",
             "rate": "Max"}
            for frame, minute, elapsed, event in zip(sequence, (5200, 5260, 5500),
                                                      (1.1, 3.2, 9.4), (42, 42, 57))
        ]

        def parse(frames):
            log = "\n".join("News Max frame " + json.dumps(frame) for frame in frames)
            return capture["news_max_metadata"](log, sequence)

        self.assertEqual(parse(samples), samples)
        for invalid in (samples[:2], samples + samples[:1],
                        [samples[0], dict(samples[1], minute=5200), samples[2]],
                        [samples[0], dict(samples[1], elapsed_seconds=2), samples[2]],
                        [samples[0], dict(samples[1], rate="500×"), samples[2]]):
            with self.assertRaises(ValueError):
                parse(invalid)

    def test_failed_preview_preserves_the_last_stderr_reason(self):
        reason = "Market salt scene reopened was not reached"
        with tempfile.TemporaryDirectory() as root:
            previous = os.getcwd()
            os.chdir(root)
            try:
                err, out = io.StringIO(), io.StringIO()
                result = mock.Mock(returncode=1, stdout="unrelated stdout",
                                   stderr="old detail\n" + "noise\n" * 5 + reason + "\n")
                with mock.patch("sys.argv", ["capture-visual.py", "bay-salt-reopened"]), \
                        mock.patch("subprocess.run", return_value=result), \
                        contextlib.redirect_stderr(err), contextlib.redirect_stdout(out), \
                        self.assertRaises(SystemExit) as failure:
                    capture["main"]()
                self.assertEqual(failure.exception.code, 1)
                self.assertIn("FAIL (preview exit 1)", out.getvalue())
                self.assertIn("bay-salt-reopened: " + reason, err.getvalue())
                self.assertNotIn("old detail", err.getvalue())
                self.assertNotIn("unrelated stdout", err.getvalue())
                self.assertEqual(len(err.getvalue().splitlines()), 4)
            finally:
                os.chdir(previous)

    def test_custom_view_passes_exact_coordinates_and_records_them(self):
        with tempfile.TemporaryDirectory() as root:
            previous = os.getcwd()
            os.chdir(root)
            try:
                self.assertFalse(Path("target").exists())

                def render(args, **_):
                    self.assertEqual(args[1:], ["42", "--minute", "5100", "--capture-town", "20030", "620", "200"])
                    frame = Image.new("RGB", (320, 200), "#4788bd")
                    ImageDraw.Draw(frame).rectangle((110, 80, 200, 150), fill="#667748")
                    frame.save("target/town.png")
                    return mock.Mock(returncode=0, stdout="", stderr="")

                with mock.patch("sys.argv", ["capture-visual.py", "--out", "files",
                                             "--camera", "42", "5100", "20030", "620", "200"]), \
                        mock.patch("subprocess.run", side_effect=render), self.assertRaises(SystemExit) as result:
                    capture["main"]()
                self.assertEqual(result.exception.code, 0)
                actual = json.loads(Path("files/custom.camera.json").read_text())
                self.assertEqual(actual, {"scene": "custom", "seed": 42, "minute": 5100,
                                           "argv": ["--capture-town", "20030", "620", "200"]})
                self.assertTrue(Path("files/custom.png").exists())
            finally:
                os.chdir(previous)
