"""Run with python -m unittest scripts/test_capture_visual.py."""

import runpy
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
