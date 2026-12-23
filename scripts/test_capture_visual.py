"""Run with python -m unittest scripts/test_capture_visual.py."""

import contextlib
import hashlib
import math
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


class WindowlessCaptureTests(unittest.TestCase):
    SHA = "a" * 40
    PRESET = capture["SCENES"]["bay-shore"]
    REPORT = {
        "build": SHA, "seed": 42, "minute": 5100, "viewport": [1440, 900],
        "camera": {"target": [20030, 0, 620], "span": 200},
        "adapter": {"backend": "Vulkan", "device_type": "DiscreteGpu", "vendor": 4318},
    }

    def test_capture_reuses_named_argv_and_rejects_wrong_readback(self):
        def run(report, size=(1440, 900), draw_world=True):
            with tempfile.TemporaryDirectory() as root, contextlib.chdir(root):
                def render(args, *, env, **_):
                    self.assertEqual(args[1:], [
                        "42", "--minute", "5100", *self.PRESET[2], "--windowless-capture", self.SHA,
                    ])
                    self.assertEqual(env["WGPU_BACKEND"], "vulkan")
                    self.assertNotIn("DISPLAY", env)
                    if size:
                        frame = Image.new("RGB", size, "#4788bd")
                        if draw_world:
                            ImageDraw.Draw(frame).rectangle((520, 320, 900, 550), fill="#667748")
                        frame.save("target/town.png")
                    return mock.Mock(returncode=0, stdout="Windowless capture: " + json.dumps(report),
                                     stderr="")

                with mock.patch("sys.platform", "linux"), \
                        mock.patch("sys.argv", ["capture-visual.py", "--out", "files",
                                                 "--windowless", self.SHA, "bay-shore"]), \
                        mock.patch("subprocess.run", side_effect=render), \
                        mock.patch("subprocess.check_output", return_value=self.SHA), \
                        contextlib.redirect_stdout(io.StringIO()), self.assertRaises(SystemExit) as result:
                    capture["main"]()
                if result.exception.code == 0:
                    metadata = json.loads(Path("files/bay-shore.camera.json").read_text())
                    self.assertEqual(metadata, {"scene": "bay-shore", "seed": 42, "minute": 5100,
                                                "argv": self.PRESET[2]})
                    with Image.open("files/bay-shore.png") as image:
                        self.assertEqual(image.size, (720, 450))
                    native = json.loads(Path("files/bay-shore.native.json").read_text())
                    self.assertEqual(native["sha256"], hashlib.sha256(
                        Path("files/bay-shore.native.png").read_bytes()).hexdigest())
                else:
                    self.assertEqual(list(Path("files").iterdir()), [])
                return result.exception.code

        self.assertEqual(run(self.REPORT), 0)
        for change in ({"build": "b" * 40}, {"seed": 988}, {"minute": 5060},
                       {"camera": {"target": [20029, 0, 620], "span": 200}},
                       {"viewport": [720, 450]}, {"adapter": {"backend": "Metal"}}):
            with self.subTest(change=change):
                self.assertEqual(run(dict(self.REPORT, **change)), 1)
        self.assertEqual(run(self.REPORT, (1000, 750)), 1)
        self.assertEqual(run(self.REPORT, None), 1)
        self.assertEqual(run(self.REPORT, draw_world=False), 1)

    def test_free_pose_requires_matching_rendered_eye_and_direction(self):
        preset = capture["SCENES"]["bay-street-ground"]
        eye, target, fov = capture["requested_pose"](preset[2])
        ray = [t - e for e, t in zip(eye, target)]
        forward = [axis / math.hypot(*ray) for axis in ray]
        pose = {"seed": 42, "minute": 5100, "form": "at", "projection": "perspective",
                "eye": eye, "target": target, "fov_deg": fov}
        report = dict(self.REPORT, camera=dict(pose, forward=forward))
        frame = Image.new("RGB", (1440, 900))
        prefix = "Free camera pose: " + json.dumps(pose) + "\nWindowless capture: "
        check = capture["windowless_metadata"]
        self.assertEqual(check(prefix + json.dumps(report), self.SHA, preset, frame), report)
        report["camera"]["forward"] = [0, 0, 1]
        with self.assertRaisesRegex(ValueError, "different camera"):
            check(prefix + json.dumps(report), self.SHA, preset, frame)


class FreeCameraTests(unittest.TestCase):
    POSE = ["42", "5100", "20247", "2", "241", "20268", "1", "256", "55"]

    def run_pose(self, report):
        """Run --pose with a fake preview that prints `report`; return (exit code, out dir)."""
        def render(args, **_):
            self.assertEqual(args[1:], ["42", "--minute", "5100", "--capture-pose", "20247", "2", "241",
                                        "at", "20268", "1", "256", "55"])
            frame = Image.new("RGB", (320, 200), "#4788bd")
            ImageDraw.Draw(frame).rectangle((110, 80, 200, 150), fill="#667748")
            frame.save("target/pose.png")
            return mock.Mock(returncode=0, stdout="Free camera pose: " + json.dumps(report) + "\n", stderr="")

        with mock.patch("sys.argv", ["capture-visual.py", "--out", "files", "--pose", *self.POSE]), \
                mock.patch("subprocess.run", side_effect=render), \
                mock.patch("subprocess.check_output", return_value="a" * 40 + "\n"), \
                contextlib.redirect_stdout(io.StringIO()), self.assertRaises(SystemExit) as result:
            capture["main"]()
        return result.exception.code

    def report(self, **changes):
        base = {"seed": 42, "minute": 5100, "form": "at", "eye": [20247.0, 2.0, 241.0],
                "target": [20268.0, 1.0, 256.0], "yaw_deg": 54.46, "pitch_deg": -2.21, "fov_deg": 55.0,
                "eye_above_ground": 1.9, "projection": "perspective"}
        return {**base, **changes}

    def in_temp(self, body):
        with tempfile.TemporaryDirectory() as root:
            previous = os.getcwd()
            os.chdir(root)
            try:
                body()
            finally:
                os.chdir(previous)

    def test_free_pose_records_build_seed_minute_and_resolved_pose(self):
        def body():
            self.assertEqual(self.run_pose(self.report()), 0)
            camera = json.loads(Path("files/free-pose.camera.json").read_text())
            self.assertEqual(set(camera), {"scene", "seed", "minute", "argv"})
            self.assertEqual(camera["argv"][0], "--capture-pose")
            pose = json.loads(Path("files/free-pose.pose.json").read_text())
            self.assertEqual(pose["build"], "a" * 40)
            self.assertEqual((pose["seed"], pose["minute"]), (42, 5100))
            self.assertEqual(pose["pose"]["eye"], [20247.0, 2.0, 241.0])
            self.assertTrue(Path("files/free-pose.png").exists())
        self.in_temp(body)

    def test_free_pose_rejects_a_different_pose_or_minute_instead_of_falling_back(self):
        for wrong in (self.report(eye=[20247.0, 30.0, 241.0]), self.report(minute=5101),
                      self.report(projection="orthographic"), self.report(fov_deg=60.0)):
            def body():
                self.assertEqual(self.run_pose(wrong), 1)
                self.assertFalse(Path("files/free-pose.camera.json").exists())
                self.assertFalse(Path("files/free-pose.pose.json").exists())
            self.in_temp(body)

    def test_free_pose_arguments_are_typed_and_bounded(self):
        pose_scene = capture["pose_scene"]
        seed, minute, argv, produced = pose_scene(self.POSE)
        self.assertEqual((seed, minute, produced), (42, 5100, "pose.png"))
        self.assertEqual(argv[4], "at")
        for bad in (self.POSE[:8], [*self.POSE[:8], "nan"], [*self.POSE[:8], "200"],
                    [*self.POSE[:5], "20247", "2", "241", "55"], ["42", "5100", "1e3", *self.POSE[3:]],
                    ["42", "5100", "20247", "2", "241;rm", *self.POSE[5:]], ["-1", *self.POSE[1:]]):
            with self.assertRaises(ValueError):
                pose_scene(bad)

    def test_bay_ground_views_share_their_overview_seed_and_minute(self):
        for overview, pose in (("bay-street", "bay-street-ground"),
                               ("bay-harbor-road", "bay-harbor-road-ground")):
            with self.subTest(pose=pose):
                street, ground = capture["SCENES"][overview], capture["SCENES"][pose]
                self.assertEqual(street[:2], ground[:2])
                self.assertEqual(street[2][0], "--capture-town")
                self.assertEqual(ground[2][0], "--capture-pose")
                capture["pose_scene"]([str(street[0]), str(street[1]), *ground[2][1:4], *ground[2][5:]])
                # The eye stands within the overview's square.
                x, z, span = (float(v) for v in street[2][1:4])
                ex, ez = float(ground[2][1]), float(ground[2][3])
                self.assertLessEqual(abs(ex - x), span / 2)
                self.assertLessEqual(abs(ez - z), span / 2)
