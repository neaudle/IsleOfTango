#!/usr/bin/env python3
"""Capture the fixed reference scenes of the graphical previewer.

    python scripts/capture-visual.py [--exe target/debug/sim_preview.exe] [--out docs/visual] [scene ...]

Pass --camera SEED MINUTE X Z SPAN for one exact town camera instead of a preset.
Pass --pose SEED MINUTE EX EY EZ TX TY TZ FOV for one exact free-camera shot
(eye and target in world metres, height included; FOV in degrees). Free-camera
scenes also write NAME.pose.json with the build, seed, minute and the pose the
preview actually used, and fail when that pose differs from the request.
Pass --windowless BUILD_SHA with one ordinary town, harbor or free-camera
still on Linux Vulkan. It also saves the full PNG and verified readback metadata.
Each scene is a deterministic seed, minute and camera taken from the previewer's
own --capture-* flags. Output is a half-size PNG per scene plus a verdict line:
a missing file, a panic in the log, or an almost uniform viewport is
reported as FAIL and the script exits non-zero. Appearance is still judged by
looking at the images; this only catches missing assets and rendering failures.

Run with the news-follow-max scene to sample seed 42 from minute 5100 in one
live window, starting the clock when Max is observed. The three full-size
frames and the .camera.json sidecar record the samples at or after 1, 3 and
9 wall-clock seconds. Use those same outputs to review the News camera.
"""
import hashlib, json, math, subprocess, sys, os, pathlib, re

MAC_PYTHONS = ("/opt/homebrew/bin/python3", "/usr/local/bin/python3")


def pillow_python(executable, platform, installed=MAC_PYTHONS):
    """Find an already-installed Mac Python with Pillow without changing PATH."""
    if platform != "darwin":
        return None
    for python in installed:
        if not os.access(python, os.X_OK) or os.path.realpath(python) == os.path.realpath(executable):
            continue
        probe = subprocess.run([python, "-I", "-c", "from PIL import Image"],
                               stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        if probe.returncode == 0:
            return python
    return None


def load_image():
    try:
        from PIL import Image
    except ModuleNotFoundError as exc:
        if exc.name != "PIL":
            raise
        python = pillow_python(sys.executable, sys.platform)
        if python:
            # Apple's command-line Python may be running the service even when
            # the machine has Pillow in Homebrew. Keep the same scene and cwd.
            os.execv(python, [python, "-I", os.path.abspath(__file__), *sys.argv[1:]])
        raise SystemExit("Capture needs Pillow. Run this script with a Python that already has it installed.") from exc
    return Image


SCENES = {
    "construction-inspect": (42, 490, ["--construction", "ready", "--capture-town", "260.125", "430", "56"], "town.png"),
    "construction-requested": (42, 0, ["--construction", "requested", "--capture-town", "260.125", "430", "56"], "town.png"),
    "construction-staged": (42, 0, ["--construction", "unloading", "--capture-town", "260.125", "430", "56"], "town.png"),
    "construction-frame": (42, 0, ["--construction", "frame", "--capture-town", "260.125", "430", "56"], "town.png"),
    "construction-open": (42, 0, ["--construction", "open", "--capture-town", "260.125", "430", "56"], "town.png"),
    "construction-rain": (42, 0, ["--construction", "rain", "--capture-town", "260.125", "430", "56"], "town.png"),
    "construction-paused": (42, 625, ["--construction", "missing-sailcloth", "--capture-town", "260.125", "430", "56"], "town.png"),
    "hydroponics-household-sown": (42, 0, ["--capture-hydroponics", "household-sown"], "room.png"),
    "hydroponics-household-ripe": (42, 0, ["--capture-hydroponics", "household-ripe"], "room.png"),
    "hydroponics-household-kitchen": (42, 0, ["--capture-hydroponics", "household-kitchen"], "room.png"),
    "hydroponics-household-dinner": (42, 0, ["--capture-hydroponics", "household-dinner"], "room.png"),
    "hydroponics-household-cut": (42, 0, ["--capture-hydroponics", "household-cut"], "room.png"),
    "hydroponics-sown": (42, 0, ["--capture-hydroponics", "sown"], "room.png"),
    "hydroponics-seedlings": (42, 0, ["--capture-hydroponics", "seedlings"], "room.png"),
    "hydroponics-leafing": (42, 0, ["--capture-hydroponics", "leafing"], "room.png"),
    "hydroponics-mature": (42, 0, ["--capture-hydroponics", "mature"], "room.png"),
    "hydroponics-ready": (42, 0, ["--capture-hydroponics", "ready"], "room.png"),
    "hydroponics-low-oxygen": (42, 0, ["--capture-hydroponics", "low-oxygen"], "room.png"),
    "hydroponics-cut": (42, 0, ["--capture-hydroponics", "cut"], "room.png"),
    "hydroponics-tending": (42, 0, ["--capture-hydroponics", "tending"], "room.png"),
    "hydroponics-salad": (42, 0, ["--capture-hydroponics", "salad"], "room.png"),
    "hydroponics-dinner": (42, 0, ["--capture-hydroponics", "dinner"], "room.png"),
    "keepsakes-backpack": (42, 0, ["--capture-keepsakes", "backpack"], "resident.png"),
    "keepsakes-tote": (42, 0, ["--capture-keepsakes", "tote"], "resident.png"),
    "keepsakes-shelf": (42, 0, ["--capture-keepsakes", "shelf"], "room.png"),
    # Three-quarter close-ups with survey light and no labels or rain, so the
    # pack on Eva's back, the bag in Finn's left fist and a carried postcard
    # (seed 42's first card, carried on day 1) can be judged.
    "keepsakes-backpack-close": (42, 0, ["--capture-keepsakes", "backpack", "--close", "--plain"], "resident.png"),
    "keepsakes-tote-close": (42, 0, ["--capture-keepsakes", "tote", "--close", "--plain"], "resident.png"),
    "keepsakes-postcard": (42, 0, ["--capture-keepsakes", "postcard"], "resident.png"),
    "keepsakes-postcard-close": (42, 0, ["--capture-keepsakes", "postcard", "--close", "--plain"], "resident.png"),
    "workbench-net-loft": (42, 0, ["--capture-workbench", "net-loft", "--capture-room", "reach-cooperative"], "room.png"),
    "workbench-net-waiting": (42, 0, ["--capture-workbench", "net-waiting", "--capture-room", "reach-cooperative"], "room.png"),
    "workbench-cable-stand": (42, 0, ["--capture-workbench", "cable-stand", "--capture-room", "reach-relay-yard"], "room.png"),
    # name: (seed, minute, preview args, produced file)
    "reach-power-supplied-grid": (42, 1242, ["--reach-power", "supplied", "--capture-town", "350", "330", "590"], "town.png"),
    "reach-power-supplied-workshop": (42, 1242, ["--reach-power", "supplied", "--capture-town", "510", "405", "140"], "town.png"),
    "reach-power-supplied-cafe": (42, 1242, ["--reach-power", "supplied", "--capture-town", "123", "165", "100"], "town.png"),
    "reach-power-outage-grid": (42, 1242, ["--reach-power", "outage", "--capture-town", "350", "330", "590"], "town.png"),
    "reach-power-outage-workshop": (42, 1242, ["--reach-power", "outage", "--capture-town", "510", "405", "140"], "town.png"),
    "reach-power-outage-cafe": (42, 1242, ["--reach-power", "outage", "--capture-town", "123", "165", "100"], "town.png"),
    "reach-repair-with-part": (42, 1295, ["--reach-power", "with-part", "--capture-town", "510", "405", "140"], "town.png"),
    "reach-repair-without-part": (42, 1295, ["--reach-power", "without-part", "--capture-town", "510", "405", "140"], "town.png"),
    "reach-repair-waiting-news": (42, 1295, ["--reach-power", "without-part", "--capture-news"], "news.png"),
    "workshop-before-feeder-fault": (42, 839, ["--capture-town", "510", "405", "140"], "town.png"),
    "workshop-after-feeder-fault": (42, 841, ["--capture-town", "510", "405", "140"], "town.png"),
    "workshop-changed-shift": (42, 1295, ["--reach-power", "with-part", "--capture-chronicle", "--chronicle-cause-chain", "workshop"], "chronicle.png"),
    "reach-repair-news": (42, 1295, ["--reach-power", "with-part", "--capture-news"], "news.png"),
    "island": (42, 5100, ["--capture-town", "10000", "-1500", "34000"], "town.png"),
    "village": (42, 5100, ["--capture-town", "600", "400", "1800"], "town.png"),
    "street": (42, 5100, ["--capture-town", "560", "330", "140"], "town.png"),
    "shop-street": (42, 5100, ["--capture-town", "260", "100", "140"], "town.png"),
    "harbor": (42, 5100, ["--capture-harbor"], "harbor.png"),
    "meadow-hunt-outbound": (42, 0, ["--capture-wildlife", "hunt-outbound"], "wildlife.png"),
    "meadow-hunt-cargo": (42, 0, ["--capture-wildlife", "hunt-cargo"], "wildlife.png"),
    "meadow-hunt-delivery": (42, 0, ["--capture-wildlife", "hunt-delivery"], "wildlife.png"),
    "meadow-hunt-closed": (42, 0, ["--capture-wildlife", "hunt-closed"], "wildlife.png"),
    "meadow-hunt-sparse": (42, 0, ["--capture-wildlife", "hunt-sparse"], "wildlife.png"),
    "wildlife-outbound": (42, 0, ["--capture-wildlife", "outbound"], "wildlife.png"),
    "wildlife-sighting": (42, 0, ["--capture-wildlife", "sighting"], "wildlife.png"),
    "wildlife-haul-out": (42, 0, ["--capture-wildlife", "seals"], "wildlife.png"),
    "wildlife-spring": (42, 0, ["--capture-wildlife", "spring"], "wildlife.png"),
    "wildlife-seabirds": (42, 0, ["--capture-wildlife", "birds"], "wildlife.png"),
    "wildlife-shoals": (42, 0, ["--capture-wildlife", "shoals"], "wildlife.png"),
    "boat-assist": (42, 5100, ["--boat-assist", "--capture-news"], "news.png"),
    "boat-assist-control": (42, 5100, ["--boat-assist-control", "--capture-news"], "news.png"),
    "boat-assist-home": (42, 5203, ["--boat-assist", "--capture-news"], "news.png"),
    "return-visit-news": (42, 0, ["--capture-return-visit", "news", "--capture-news"], "news.png"),
    "return-visit-venue": (42, 0, ["--capture-return-visit", "venue", "--capture-news"], "news.png"),
    "reach-harbor-fleet": (42, 0, ["--capture-town", "45", "460", "115"], "town.png"),
    "bay-harbor-fleet": (42, 0, ["--capture-town", "20045", "460", "115"], "town.png"),
    "harbor-news": (42, 5100, ["--harbor-news", "--capture-news"], "news.png"),
    "harbor-story-log": (42, 0, ["--capture-harbor-story", "log"], "harbor-story.png"),
    "harbor-story-fault": (42, 0, ["--capture-harbor-story", "fault"], "harbor-story.png"),
    "news-follow-max": (42, 5100, ["--capture-news", "--news-max"], "news.png"),
    # News at Max with two residents and a room bookmarked.
    "news-watchlist-max": (42, 5100, ["--capture-news", "--news-max", "--watchlist"], "news.png"),
    # Seed 42's first shared favor (about 08:01): live, then after it ends.
    "news-now": (42, 490, ["--capture-news", "--news-show", "now"], "news.png"),
    # The broadcast camera left on through an ordinary evening: with no live
    # story it frames home meals and bedtimes the residents chose themselves.
    # Each household gets two time-separated frames in target/home-routine-*.
    "home-routines-supper": (42, 1050, ["--capture-news", "--home-routines"], "news.png"),
    "home-routines-bedtime": (42, 1290, ["--capture-news", "--home-routines"], "news.png"),
    "news-then": (42, 520, ["--capture-news", "--news-show", "then"], "news.png"),
    "island-life-supplies": (42, 12240, ["--capture-island-life", "supplies"], "island-life.png"),
    "island-life-harvests": (42, 12240, ["--capture-island-life", "harvests"], "island-life.png"),
    "island-life-work": (42, 12240, ["--capture-island-life", "work"], "island-life.png"),
    "island-life-households": (42, 12240, ["--capture-island-life", "households"], "island-life.png"),
    "island-life-weather-max": (
        42, 12240, ["--capture-island-life", "weather", "--island-life-max"], "island-life.png"
    ),
    # The island chronicle after eight days: a finished week, the week under
    # way and its notable moments; the latest finished day; and the overview
    # while the island runs at Max (crates/sim_preview/src/observer/chronicle.rs).
    "chronicle": (42, 12000, ["--capture-chronicle"], "chronicle.png"),
    "chronicle-search": (
        42, 12000, ["--capture-chronicle", "--chronicle-search", "harbor"], "chronicle.png"
    ),
    "chronicle-trace": (
        42, 12000, ["--capture-chronicle", "--chronicle-search", "harbor", "--chronicle-trace"], "chronicle.png"
    ),
    "chronicle-logbook": (42, 12000, ["--capture-chronicle", "--chronicle-logbook"], "chronicle.png"),
    "chronicle-day": (42, 12000, ["--capture-chronicle", "--chronicle-day"], "chronicle.png"),
    "chronicle-max": (42, 12000, ["--capture-chronicle", "--chronicle-max"], "chronicle.png"),
    "chronicle-week": (42, 12000, ["--capture-chronicle", "--chronicle-week"], "chronicle.png"),
    "chronicle-max-narrow": (
        42, 12000, ["--capture-chronicle", "--chronicle-max", "--window-size", "720", "540"], "chronicle.png"
    ),
    "chronicle-week-max": (42, 12000, ["--capture-chronicle", "--chronicle-week", "--chronicle-max"], "chronicle.png"),
    "chronicle-day-max": (42, 12000, ["--capture-chronicle", "--chronicle-day", "--chronicle-max", "--chronicle-with-news"], "chronicle.png"),
    "chronicle-people-village": (42, 43200, ["--capture-chronicle", "--chronicle-people", "village"], "chronicle.png"),
    "chronicle-people-pair": (42, 43200, ["--capture-chronicle", "--chronicle-people", "pair"], "chronicle.png"),
    "chronicle-people-news": (42, 43200, ["--capture-chronicle", "--chronicle-people", "news"], "chronicle.png"),
    # Seed 988's Lantern Bay surge told whole a day after the apron reopened,
    # long after its news has gone: who moved which crates, the flood, the
    # inspection and who reopened the apron.
    "chronicle-surge-incident": (
        988,
        4600,
        ["--capture-chronicle", "--chronicle-incident"],
        "chronicle.png",
    ),
    "island-chart-ferry-closed": (988, 3300, ["--capture-gangway", "recovery", "--capture-chart"], "chart.png"),
    "island-chart-ferry-reopened": (988, 3430, ["--capture-gangway", "recovery", "--capture-chart"], "chart.png"),
    "island-chart-ferry-control": (988, 3430, ["--capture-gangway", "staffed", "--capture-chart"], "chart.png"),
    "surge-gangway-closed": (988, 3250, ["--capture-gangway", "delayed"], "town.png"),
    "surge-gangway-staged": (988, 3273, ["--capture-gangway", "recovery"], "town.png"),
    "surge-gangway-fitting": (988, 3300, ["--capture-gangway", "recovery"], "town.png"),
    "surge-gangway-recovery": (988, 3430, ["--capture-gangway", "recovery"], "town.png"),
    "surge-gangway-missing-part": (988, 3430, ["--capture-gangway", "missing-part"], "town.png"),
    "surge-gangway-braced": (988, 3250, ["--capture-gangway", "staffed"], "town.png"),
    "repair-meeting-gather": (988, 0, ["--capture-repair-meeting", "gather"], "town.png"),
    "repair-meeting-decided": (988, 0, ["--capture-repair-meeting", "decided"], "town.png"),
    "repair-meeting-control": (988, 0, ["--capture-repair-meeting", "control"], "town.png"),
    # The last two cameras use the same minute, when the surveyed gangway reopens.
    "jetty-gangway-flight": (988, 0, ["--capture-jetty-survey", "flight"], "town.png"),
    "jetty-gangway-open": (988, 0, ["--capture-jetty-survey", "open"], "town.png"),
    "jetty-gangway-shore": (988, 0, ["--capture-jetty-survey", "shore"], "town.png"),
    "spindle-gangway-lift": (988, 0, ["--capture-spindle-salvage", "lift"], "town.png"),
    "spindle-gangway-jack": (988, 0, ["--capture-spindle-salvage", "jack"], "town.png"),
    "spindle-gangway-open": (988, 0, ["--capture-spindle-salvage", "open"], "town.png"),
    "work-tools-forge": (42, 0, ["--capture-room", "bay-forge", "--plain"], "room.png"),
    "work-tools-kelp-shed": (42, 0, ["--capture-room", "bay-kelp-shed", "--plain"], "room.png"),
    "work-tools-co-op": (42, 0, ["--capture-room", "reach-cooperative", "--plain"], "room.png"),
    "work-tools-hall-yard": (42, 0, ["--capture-room", "reach-hall-yard", "--plain"], "room.png"),
    "work-tools-reach-harbour": (42, 0, ["--capture-room", "reach-harbor", "--plain"], "room.png"),
    "work-tools-bay-ferry": (42, 0, ["--capture-room", "bay-ferry", "--plain"], "room.png"),
    # Find ordinary yard duties in the seed, then frame the same fork worker
    # after they switch to the barrow.
    "hall-yard-tools": (42, 0, ["--capture-hall-yard-tools", "pair"], "resident.png"),
    "hall-yard-tools-later": (42, 0, ["--capture-hall-yard-tools", "later"], "resident.png"),
    "house": (42, 5100, ["--capture-building", "home", "3", "110", "0.7"], "town.png"),
    # The same home as `house`, close enough (span under 45) that the preview
    # hides the roof, so the furniture inside shows.
    "home-interior": (42, 5100, ["--capture-building", "home", "3", "30", "0.7"], "town.png"),
    "island-hall-evening": (42, 1067, ["--capture-room", "kitt-hall"], "room.png"),
    "north-cottage-bedrooms": (42, 1560, ["--capture-room", "kitt-cottage-north"], "room.png"),
    # Companion News view at the same seed and minute; Validation must locate
    # the actual shift-end room choices before treating this as their evidence.
    "north-cottage-news": (42, 1560, ["--capture-room", "kitt-cottage-north", "--capture-news"], "news.png"),
    "shopfront": (42, 5100, ["--capture-building", "cafe", "0", "26", "1.2"], "town.png"),
    "resident": (42, 5100, ["--capture-resident", "0", "--close"], "resident.png"),
    "dragon-front": (42, 5100, ["--capture-cast-views", "18", "--cast-front"], "cast-front.png"),
    "dragon-profile": (42, 5100, ["--capture-cast-views", "18"], "cast-profile.png"),
    "dragon-swept-profile": (42, 5100, ["--capture-cast-views", "59"], "cast-profile.png"),
    "overview-gait-1x": (42, 5100, ["--sequence", "--sequence-overview", "--sequence-speed", "1"], "seq-024.png"),
    "overview-gait-5x": (42, 5100, ["--sequence", "--sequence-overview", "--sequence-speed", "5"], "seq-024.png"),
    "overview-gait-10x": (42, 5100, ["--sequence", "--sequence-overview", "--sequence-speed", "10"], "seq-024.png"),
    "overview-gait-paused": (42, 5100, ["--sequence", "--sequence-overview", "--sequence-speed", "0"], "seq-024.png"),
    "dragon-sequence": (42, 5100, ["--capture-resident", "18", "--sequence"], "seq-024.png"),
    "bear-profile": (42, 5100, ["--capture-cast-views", "31"], "cast-profile.png"),
    "seal-profile": (42, 5100, ["--capture-cast-views", "30"], "cast-profile.png"),
    "resident-trip": (42, 5251, ["--capture-resident", "26"], "resident.png"),
    # Eva Holt (resident 0) at home in Tern on day 3, 12:20, straightening the
    # dusty cupboard (11:50-12:55): an idle hour at home made into a named
    # household chore (crates/sim_core/src/chores/pottering.rs), stood at the shelf.
    "resident-pottering": (42, 5060, ["--capture-resident", "0", "--close"], "resident.png"),
    "night": (42, 3 * 1440 + 22 * 60, ["--capture-town", "640", "380", "300"], "town.png"),
    "midsummer": (42, 262900, ["--capture-town", "440", "370", "700"], "town.png"),
    "autumn": (42, 394000, ["--capture-town", "440", "370", "700"], "town.png"),
    # Lantern Bay at village distance, one minute after the seed 42 lamp pickup.
    # Centre (20260, 250) is the Pier walk room, content/rooms/bay/0040-bay-pier-walk.toml, which
    # content/world/settlements/0001-bay.toml names as the settlement centre.
    "bay": (42, 2078, ["--capture-town", "20260", "250", "1800"], "town.png"),
    # Lantern Bay at street distance (span 140), minute 5100. Same centre from
    # content/rooms/bay/0040-bay-pier-walk.toml.
    "bay-street": (42, 5100, ["--capture-town", "20260", "250", "140"], "town.png"),
    # Ground-level three-quarter view of the same Pier walk at the same seed
    # and minute: eye 2 m up at the walk's landward corner, looking across it
    # toward the pier. Pair it with bay-street for layout.
    "bay-street-ground": (42, 5100, ["--capture-pose", "20247", "2", "241", "at", "20268", "1", "256", "55"], "pose.png"),
    # Match the housing frontage and ferry approach in ordinary play.
    "bay-housing-to-ferry": (42, 5100, ["--capture-town", "20147", "315", "340"], "town.png"),
    "bay-housing-to-ferry-ground": (42, 5100, ["--capture-pose", "20234", "2", "265", "at", "20050", "1", "370", "55"], "pose.png"),
    # Lantern Bay's harbour approach road at street distance, minute 5100: the
    # civic road from the Ferry hub (content/rooms/bay/0043-bay-ferry.toml,
    # 20040 370) north to the Kelp shed door (0044-bay-kelp-shed.toml,
    # 20040 500), with the Working apron (0087) beside it.
    "bay-harbor-road": (42, 5100, ["--capture-town", "20040", "440", "160"], "town.png"),
    # Ground-level view of that road at the same seed and minute: eye 2 m up
    # on the levelled road just north of the Ferry hub, looking up it to the
    # Kelp shed. Street and room foundations sit at height 0, so the eye is
    # 2 m above ground. Pair it with bay-harbor-road for layout.
    "bay-harbor-road-ground": (42, 5100, ["--capture-pose", "20031", "2", "414", "at", "20044", "3", "495", "55"], "pose.png"),
    # Natural south bank outside the dredged slip; bay-street is inland.
    "reach-waterfront-land": (42, 5100, ["--capture-waterfront", "reach"], "town.png"),
    "reach-waterfront-water": (42, 5100, ["--capture-waterfront", "reach", "--from-water"], "town.png"),
    "bay-waterfront-land": (42, 5100, ["--capture-waterfront", "bay"], "town.png"),
    "bay-waterfront-water": (42, 5100, ["--capture-waterfront", "bay", "--from-water"], "town.png"),
    "bay-shore": (42, 5100, ["--capture-town", "20030", "620", "200"], "town.png"),
    # Storm Cape Light, minute 5100. (27700, -4300) is the Lighthouse yard,
    # content/rooms/light/0066-light-yard.toml.
    "lighthouse": (42, 5100, ["--capture-town", "27700", "-4300", "700"], "town.png"),
    # Match the toolbar reveal on the baseline and candidate. The water
    # view reverses the same camera around the tower on the candidate.
    "lighthouse-arrival": (42, 5100, ["--capture-settlement", "light"], "town.png"),
    "lighthouse-arrival-water": (42, 5100, ["--capture-settlement", "light", "--from-water"], "town.png"),
    "lighthouse-night": (42, 5700, ["--capture-settlement", "light"], "town.png"),
    "lighthouse-night-water": (42, 5700, ["--capture-settlement", "light", "--from-water"], "town.png"),
    # Preview finds the first fog after the ordinary delivery and uses that
    # same minute for the empty-cabinet control. The minute argument is unused.
    "lamp-fog-stocked-arrival": (42, 0, ["--capture-lamp-fog", "stocked", "--capture-settlement", "light"], "town.png"),
    "lamp-fog-stocked-chart": (42, 0, ["--capture-lamp-fog", "stocked", "--capture-chart"], "chart.png"),
    "lamp-fog-control-arrival": (42, 0, ["--capture-lamp-fog", "empty-cabinet", "--capture-settlement", "light"], "town.png"),
    "lamp-fog-control-chart": (42, 0, ["--capture-lamp-fog", "empty-cabinet", "--capture-chart"], "chart.png"),
    "lighthouse-wide": (42, 5100, ["--capture-settlement", "light", "wide"], "town.png"),
    "alder-cut": (42, 650, ["--capture-settlement", "alder-cut"], "town.png"),
    "driftbank-switchback-chart": (42, 650, ["--capture-chart"], "chart.png"),
    "driftbank-arrival": (42, 650, ["--capture-settlement", "driftbank"], "town.png"),
    "switchback-arrival": (42, 780, ["--capture-settlement", "switchback"], "town.png"),
    # Kittiwake Island's own arrival shot: a low look across the water.
    "wash-water-shortage": (42, 0, ["--capture-wash-water", "shortage", "--capture-town", "17555", "9430", "205"], "town.png"),
    "wash-water-carrying": (42, 0, ["--capture-wash-water", "carrying", "--capture-town", "17500", "9400", "220"], "town.png"),
    "wash-water-restored": (42, 0, ["--capture-wash-water", "restored", "--capture-town", "17575", "9435", "125"], "town.png"),
    "kittiwake-arrival": (42, 5100, ["--capture-settlement", "kittiwake"], "town.png"),
    # Matched calm/wind pair from the workshop follow camera: seed 42 minute
    # 9480 blows 47 km/h from the east. Beach rye round the Workshop lies
    # over westward, pale, with gusts sweeping it, except in the building's
    # lee; `--force-wind 0` is the same place in still air (crates/sim_preview/src/wind_grass.rs).
    # While someone works inside, the Workshop's orange "open" flag and the
    # canvas sheet on its back-yard post stream west in the open and hang limp
    # in calm or with a wall close upwind (crates/sim_preview/src/storefront.rs).
    "wind-workshop": (42, 9480, ["--capture-resident", "39"], "resident.png"),
    "wind-workshop-calm": (42, 9480, ["--capture-resident", "39", "--force-wind", "0"], "resident.png"),
    "wind-workshop-sequence": (42, 9480, ["--capture-resident", "39", "--sequence"], "seq-024.png"),
    "wind-workshop-calm-sequence": (42, 9480, ["--capture-resident", "39", "--sequence", "--force-wind", "0"], "seq-024.png"),
    # Matched windy shoreline pair: same seed, minute, span and a forced
    # 60 km/h wind (`--force-wind` changes only the drawn sea). At Storm Cape
    # the breakers gather on the projecting rocks east of the Cape rocks room
    # (content/rooms/light/0073-light-rocks.toml) with dark water between
    # them; Lantern Bay's natural south bank keeps its short sheltered wash.
    "cape-surf": (42, 5100, ["--capture-town", "29070", "-4300", "300", "--force-wind", "60"], "town.png"),
    "bay-surf": (42, 5100, ["--capture-town", "20030", "620", "300", "--force-wind", "60"], "town.png"),
    # Kittiwake Island, minute 5100. (17500, 9300) is the Boat shed,
    # content/rooms/kittiwake/0079-kitt-boatshed.toml.
    "kittiwake": (42, 5100, ["--capture-town", "17500", "9300", "700"], "town.png"),
    # Hill path above Kettle Reach at street distance, minute 5100. (600, 250)
    # is content/rooms/reach/0011-reach-hill-path.toml.
    "hillside": (42, 5100, ["--capture-town", "600", "250", "140"], "town.png"),
    # The Lookout trail junction at the same distance and minute. (880, 444) is
    # content/rooms/reach/0038-reach-lookout.toml, inside the hillside trail
    # region in scene.rs::on_reach_hillside. With `hillside` it frames both
    # junctions the walking-surface pass joined; `street` (560, 330) shows neither.
    "lookout-junction": (42, 5100, ["--capture-town", "880", "444", "140"], "town.png"),
    # The Kettle Reach burn at approach distance: its whole valley from the
    # western fell to the sea beside the village, with the spur east of it.
    # The catchment is `terrain::REACH_BURN` in crates/sim_preview/src/terrain.rs;
    # `village` shows the same stream's lower reach closer in, and `bay` is the
    # unshaded control.
    "reach-valley": (42, 5100, ["--capture-town", "-300", "-500", "3600"], "town.png"),
    # The island's biggest waterfall (`falls::sites`, crates/sim_preview/src/falls.rs)
    # from downstream: close up, then at normal play zoom. `--print-falls`
    # lists every falls and cascade with its position; `--capture-falls N SPAN`
    # frames the Nth (or the biggest cascade step for `cascade`).
    "falls-close": (42, 5100, ["--capture-falls", "0", "60"], "town.png"),
    "falls": (42, 5100, ["--capture-falls", "0", "600"], "town.png"),
    "cascade-close": (42, 5100, ["--capture-falls", "cascade", "40"], "town.png"),
    # Kettle Reach cafe at breakfast: 07:30 on day 3 (day = minute // 1440,
    # time of day = minute % 1440), so minute 3 * 1440 + 450 = 4770.
    "breakfast": (42, 3 * 1440 + 7 * 60 + 30, ["--capture-building", "cafe", "0", "26", "1.2"], "town.png"),
    # Village camera on a stormy day, minute 39600 (day 27, 12:00).
    # UNCONFIRMED: no seed 42 storm minute is documented in
    # crates/sim_core/src/storms.rs or the tests, so this is a late-January
    # weather sample that may not show a storm.
    "storm": (42, 39600, ["--capture-town", "600", "400", "1800"], "town.png"),
    # Ash Dunn shaping a basalt blank while Tao Li watches in Reach.
    "harbor-help": (42, 0, ["--capture-harbor-help"], "harbor-help.png"),
    "bay-salt-on-time": (42, 0, ["--capture-market-salt", "on-time", "--capture-room", "bay-market"], "room.png"),
    "bay-salt-waiting": (42, 0, ["--capture-market-salt", "waiting", "--capture-room", "bay-market"], "room.png"),
    "bay-salt-reopened": (42, 0, ["--capture-market-salt", "reopened", "--capture-room", "bay-market"], "room.png"),
    "bay-salt-incident": (42, 0, ["--capture-market-salt", "serving", "--capture-room", "bay-market", "--capture-news"], "news.png"),
    "bay-salt-incident-control": (42, 0, ["--capture-market-salt", "no-salt", "--capture-room", "bay-market", "--capture-news"], "news.png"),
    "bay-salt-incident-max": (42, 0, ["--capture-market-salt", "collected", "--capture-news", "--news-max"], "news.png"),
    "bay-freight-loading": (42, 0, ["--capture-freight", "loading"], "resident.png"),
    "bay-freight-loaded": (42, 0, ["--capture-freight", "loaded"], "resident.png"),
    "bay-freight-delivered": (42, 0, ["--capture-freight", "delivered"], "resident.png"),
    "bay-freight-stalled": (26, 0, ["--capture-freight", "stalled", "--capture-news"], "news.png"),
    "bay-freight-roadside-help": (26, 0, ["--capture-freight", "roadside-help"], "resident.png"),
    "bay-freight-return": (42, 0, ["--capture-freight", "return"], "resident.png"),
    # Both Lantern Bay shops short of salt at once: a depot vehicle on one road
    # while the other shop is served too or still waits (studs and flag).
    "bay-freight-two-routes": (42, 0, ["--capture-freight-routes", "both-routes"], "resident.png"),
    # The truck driving back by the depot with the shed's bags still aboard.
    # Only reached when the market's hand loads first and shares the load.
    "bay-freight-detour": (42, 0, ["--capture-freight-routes", "detour"], "resident.png"),
    "bay-freight-shed-road": (42, 0, ["--capture-freight-routes", "shed-road"], "resident.png"),
    "reach-repair-room": (42, 3410, ["--capture-room", "reach-repair-room"], "room.png"),
    # Close view of the authored vise on that bench, so the model itself is checkable.
    "reach-repair-vise": (42, 3410, ["--capture-room", "reach-repair-room", "--capture-close", "vise"], "room.png"),
    # Counter dishes: each eating house shows its own menu's dish models.
    "service-bakery-control": (42, 721, ["--service-availability", "control", "--capture-room", "bay-bakery"], "room.png"),
    "service-bakery-interrupted": (42, 721, ["--service-availability", "interrupted", "--capture-room", "bay-bakery"], "room.png"),
    "service-ferry-control": (42, 721, ["--service-availability", "control", "--capture-room", "reach-harbor"], "room.png"),
    "service-ferry-interrupted": (42, 721, ["--service-availability", "interrupted", "--capture-room", "reach-harbor"], "room.png"),
    "movement-crowd-cafe": (42, 0, ["--movement-crowd", "cafe", "--capture-room", "reach-cafe"], "room.png"),
    "movement-crowd-ferry": (42, 0, ["--movement-crowd", "ferry", "--capture-town", "40", "370", "80"], "town.png"),
    "reach-co-op-storefront-day": (42, 3540, ["--capture-building", "reach-co-op-shop", "0", "95"], "town.png"),
    "reach-co-op-storefront-night": (42, 3060, ["--capture-building", "reach-co-op-shop", "0", "95"], "town.png"),
    "reach-co-op-pantry": (42, 4770, ["--capture-room", "reach-co-op-shop"], "room.png"),
    "bay-market-pantry": (42, 4770, ["--capture-room", "bay-market"], "room.png"),
    "reach-cafe-counter": (42, 3 * 1440 + 11 * 60, ["--capture-room", "reach-cafe"], "room.png"),
    "reach-cafe-counter-stocked": (42, 11 * 60, ["--capture-room", "reach-cafe"], "room.png"),
    "light-mess-counter": (42, 3 * 1440 + 11 * 60, ["--capture-room", "light-mess"], "room.png"),
    "bay-bakery-counter": (42, 3 * 1440 + 11 * 60, ["--capture-room", "bay-bakery"], "room.png"),
    "kitt-hall-counter": (42, 11 * 60, ["--capture-room", "kitt-hall"], "room.png"),
    # Seed 42 transactions from the Bay specialty shops scenario.
    "bay-specialty-bakery": (42, 417, ["--capture-room", "bay-bakery"], "room.png"),
    "bay-specialty-market": (42, 6895, ["--capture-room", "bay-market"], "room.png"),
    "bay-specialty-forge": (42, 2299, ["--capture-room", "bay-forge"], "room.png"),
    "reach-ridge-run": (42, 0, ["--capture-exercise", "run"], "resident.png"),
    "reach-ridge-buddy-run": (42, 0, ["--capture-exercise", "buddy-run"], "resident.png"),
    "reach-hill-workout": (42, 0, ["--capture-exercise", "workout"], "resident.png"),
    "reach-field-football-shot": (42, 0, ["--capture-field-game", "shot"], "room.png"),
    "reach-field-football-winner": (42, 0, ["--capture-field-game", "winner"], "room.png"),
    "reach-table-game-turn": (42, 0, ["--capture-table-game", "turn"], "room.png"),
    "reach-table-game-winner": (42, 0, ["--capture-table-game", "winner"], "room.png"),
    "clinic-queue": (42, 0, ["--capture-clinic", "queue"], "room.png"),
    "clinic-closed": (42, 0, ["--capture-clinic", "closed"], "room.png"),
    # Lantern Bay service vehicles: the 07:20 shuttle with two commuters, the
    # works crew at the downed line, the care van held by one visit while a
    # second patient waits, and the no-spare-pole control at 09:20.
    "transport-shuttle": (42, 0, ["--capture-transport", "shuttle"], "resident.png"),
    "transport-works": (42, 0, ["--capture-transport", "works"], "resident.png"),
    "transport-care-busy": (42, 0, ["--capture-transport", "care-busy"], "resident.png"),
    "transport-control": (42, 0, ["--capture-transport", "control"], "resident.png"),
    "bench-lesson": (42, 3410, ["--capture-bench-lesson"], "room.png"),
    "resident-roster-control": (42, 480, ["--roster-lifecycle", "--roster-control", "--capture-resident", "2"], "resident.png"),
    "resident-roster-edited": (42, 480, ["--roster-lifecycle", "--capture-resident", "2"], "resident.png"),
    "resident-roster-arrival": (42, 480, ["--roster-lifecycle", "--capture-resident", "91"], "resident.png"),
    "cart-assembly-inspection": (42, 0, ["--capture-cart-assembly", "inspection"], "room.png"),
    "cart-assembly-wheelset": (42, 0, ["--capture-cart-assembly", "wheelset"], "room.png"),
    "cart-assembly-joining": (42, 0, ["--capture-cart-assembly", "joining"], "room.png"),
    "cart-assembly-carry": (42, 0, ["--capture-cart-assembly", "carry"], "resident.png"),
    "cart-assembly-blocked": (42, 0, ["--capture-cart-assembly", "blocked"], "room.png"),
    "reach-cart-habit-before": (42, 0, ["--capture-cart-assembly", "habit-before"], "room.png"),
    "reach-cart-habit-after": (42, 0, ["--capture-cart-assembly", "habit-after"], "room.png"),
    "reach-cart-habit-result": (42, 0, ["--capture-cart-assembly", "habit-result"], "room.png"),
    "reach-cart-habit-encounter": (42, 0, ["--capture-cart-assembly", "habit-encounter"], "room.png"),
    "reach-cart-freight-waiting": (42, 0, ["--capture-cart-assembly", "freight-waiting"], "room.png"),
    "reach-cart-freight-road": (42, 0, ["--capture-cart-assembly", "freight-road"], "resident.png"),
    "reach-cart-freight-joining": (42, 0, ["--capture-cart-assembly", "freight-joining"], "room.png"),
    # Tao Li handling registry drill #21 at the Workshop bench. The cabinet
    # holds the same drill at minute 2245 and again at minute 2366. Its first
    # capture (at 1aaef28bd427) failed only because every native capture then
    # crashed building the water pipeline on Metal, fixed by b01ea0a.
    "workshop-drill": (42, 2250, ["--capture-resident", "39", "--close"], "resident.png"),
    # Lost and found handoff: Zoe Hill (resident 48) one minute after taking
    # her reading spectacles out of the Market tool cabinet, where Lin Oka
    # left them after Sue Ware named her (day 38, 14:52 = minute 55612).
    # The caption over her names the cabinet, the finder and the witness.
    "lost-found": (42, 38 * 1440 + 14 * 60 + 53, ["--capture-resident", "48"], "resident.png"),
}

# Seconds each scene may run before it is reported as timed out. A debug build
# is slow to fast-forward and to load the wide views. Scenes not listed in
# TIMEOUTS get DEFAULT_TIMEOUT.
DEFAULT_TIMEOUT = 600
TIMEOUTS = {
    "autumn": 1200,  # minute 394000 takes far longer to simulate than 5100
    "storm": 1200,  # minute 39600 simulates about eight times longer than 5100
    "lost-found": 1200,  # minute 55613 simulates longer than the storm scene
}


def scene_verdict(im):
    # Keep the toolbar and edge panels out of the world sample.
    dx, dy = im.width // 5, im.height // 5
    world = im.crop((dx, dy, im.width - dx, im.height - dy))
    # Allow a little dithering and isolated marks on a blank background.
    # Even one channel with detail in 0.5% of the sample can show a small
    # island or dim buildings against an otherwise uniform sea or night sky.
    pixels = world.width * world.height
    for band in world.split():
        histogram = band.histogram()
        peak = histogram.index(max(histogram))
        near_peak = sum(histogram[max(0, peak - 2):peak + 3])
        if pixels - near_peak >= pixels * 0.005:
            return "ok"
    return "FAIL (world viewport nearly uniform)"


def camera_scene(fields):
    """The exact camera can be shared without changing the game's world or camera presets."""
    if len(fields) != 5:
        raise ValueError("--camera requires SEED MINUTE X Z SPAN")
    seed, minute, x, z, span = map(int, fields)
    if not (0 <= seed < 2**32 and 0 <= minute <= 525600 and -100000 <= x <= 100000 and
            -100000 <= z <= 100000 and 10 <= span <= 50000):
        raise ValueError("camera seed, minute, coordinates or span are out of range")
    return seed, minute, ["--capture-town", str(x), str(z), str(span)], "town.png"


POSE_PREFIX = "Free camera pose: "
POSE_NUMBER = r"-?[0-9]{1,6}(\.[0-9]{1,2})?"


def pose_scene(fields):
    """One exact free-camera shot: SEED MINUTE EX EY EZ TX TY TZ FOV, typed and bounded."""
    import re
    if len(fields) != 9:
        raise ValueError("--pose requires SEED MINUTE EX EY EZ TX TY TZ FOV")
    if not all(re.fullmatch(r"[0-9]{1,10}", f) for f in fields[:2]):
        raise ValueError("pose seed and minute must be whole numbers")
    if not all(re.fullmatch(POSE_NUMBER, f) for f in fields[2:]):
        raise ValueError("pose coordinates and FOV must be decimal numbers with at most two places")
    seed, minute = int(fields[0]), int(fields[1])
    eye, target, fov = [float(f) for f in fields[2:5]], [float(f) for f in fields[5:8]], float(fields[8])
    if not (0 <= seed < 2**32 and 0 <= minute <= 525600):
        raise ValueError("pose seed or minute is out of range")
    if any(abs(p[0]) > 100000 or abs(p[2]) > 100000 or not -50 <= p[1] <= 5000 for p in (eye, target)):
        raise ValueError("pose eye or target is out of range")
    if math.dist(eye, target) < 0.5 or not 10 <= fov <= 120:
        raise ValueError("pose eye and target must be 0.5 m apart and FOV 10-120 degrees")
    return seed, minute, ["--capture-pose", *fields[2:5], "at", *fields[5:8], fields[8]], "pose.png"


def requested_pose(extra):
    """The eye, target and FOV a --capture-pose argv asks for, or None for the angle form."""
    i = extra.index("--capture-pose")
    fields = extra[i + 1:i + 9]
    if len(fields) != 8 or fields[3] != "at":
        return None
    return [float(f) for f in fields[:3]], [float(f) for f in fields[4:7]], float(fields[7])


def pose_metadata(stdout, seed, minute, extra):
    """The pose the preview printed, checked against the request: never a silent fallback."""
    lines = [line[len(POSE_PREFIX):] for line in stdout.splitlines() if line.startswith(POSE_PREFIX)]
    if len(lines) != 1:
        raise ValueError("missing free camera pose metadata")
    pose = json.loads(lines[0])
    if pose.get("seed") != seed or pose.get("minute") != minute or pose.get("projection") != "perspective":
        raise ValueError("free camera used a different seed, minute or projection")
    asked = requested_pose(extra)
    if asked is not None:
        eye, target, fov = asked
        got = [*pose["eye"], *pose["target"], pose["fov_deg"]]
        if pose.get("form") != "at" or any(abs(a - b) > 0.011 for a, b in zip([*eye, *target, fov], got)):
            raise ValueError("free camera used a different pose than requested")
    return pose


WINDOWLESS_PREFIX = "Windowless capture: "


def windowless_viewport(extra):
    """Use the existing still's camera arguments and logical viewport."""
    viewport = (1440, 900)
    if extra[-3:-2] == ["--window-size"]:
        viewport = tuple(map(int, extra[-2:]))
        extra = extra[:-3]
    if not (640 <= viewport[0] <= 4096 and 480 <= viewport[1] <= 4096):
        raise ValueError("windowless viewport out of range")
    if extra[-1:] == ["--game-only"] and extra[:1] == ["--capture-pose"]:
        extra = extra[:-1]
    if not extra or len(extra) != {"--capture-town": 4, "--capture-harbor": 1,
                                   "--capture-pose": 9}.get(extra[0]):
        raise ValueError("windowless replay requires one ordinary town, harbor or free-camera still")
    return viewport


def windowless_metadata(stdout, sha, preset, im):
    seed, minute, extra, _ = preset
    viewport = windowless_viewport(extra)
    samples = [line[len(WINDOWLESS_PREFIX):] for line in stdout.splitlines()
               if line.startswith(WINDOWLESS_PREFIX)]
    if len(samples) != 1:
        raise ValueError("missing or ambiguous windowless readback metadata")
    report = json.loads(samples[0])
    if (report["build"], report["seed"], report["minute"]) != (sha, seed, minute):
        raise ValueError("windowless frame used a different build, seed or minute")
    if tuple(report["viewport"]) != viewport or im.size != viewport:
        raise ValueError("windowless frame used a different viewport")
    if report["adapter"] != {"backend": "Vulkan", "device_type": "DiscreteGpu", "vendor": 4318}:
        raise ValueError("windowless evidence requires a discrete NVIDIA Vulkan adapter")
    camera = report["camera"]

    def matches(values, expected, tolerance=0.011):
        return (len(values) == len(expected)
                and all(math.isfinite(a) and abs(a - b) <= tolerance for a, b in zip(values, expected)))

    if extra[0] == "--capture-pose":
        pose = pose_metadata(stdout, seed, minute, extra)
        eye, target, fov = requested_pose(extra) or (pose["eye"], pose["target"], pose["fov_deg"])
        ray = [t - e for e, t in zip(eye, target)]
        forward = [axis / math.hypot(*ray) for axis in ray]
        correct = (matches(camera["eye"], eye) and matches(camera["target"], target)
                   and matches([camera["fov_deg"]], [fov])
                   and matches(camera["forward"], forward, 0.001))
    else:
        if extra[0] == "--capture-harbor":
            x, z, span = 39, 323, 165
        else:
            x, z, span = map(float, extra[1:4])
        correct = matches([*camera["target"], camera["span"]], [x, 0, z, span])
    if not correct:
        raise ValueError("windowless frame used a different camera")
    return report


def build_id():
    """The checked-out commit, so the stored pose names the exact build."""
    try:
        sha = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True, timeout=10,
                                      stderr=subprocess.DEVNULL).strip()
        return sha if len(sha) == 40 else None
    except (OSError, subprocess.SubprocessError):
        return None


def news_max_metadata(stdout, sequence):
    prefix = "News Max frame "
    samples = [json.loads(line[len(prefix):]) for line in stdout.splitlines()
               if line.startswith(prefix)]
    if [sample["image"] for sample in samples] != [frame.name for frame in sequence]:
        raise ValueError("incomplete or misordered News Max metadata")
    minute, elapsed = -1, 0
    for sample, offset in zip(samples, (1, 3, 9)):
        if (not math.isfinite(sample["elapsed_seconds"]) or sample["minute"] <= minute
                or sample["elapsed_seconds"] < max(offset, elapsed + 1)
                or sample["rate"] != "Max" or sample["news"] is not True
                or sample["follow_stories"] is not True or sample["camera_mode"] != "news director"):
            raise ValueError("invalid News Max sampling state")
        minute, elapsed = sample["minute"], sample["elapsed_seconds"]
    return samples


def overview_gait_metadata(stdout, sequence, rate):
    prefix = "Overview sequence frame "
    samples = [json.loads(line[len(prefix):]) for line in stdout.splitlines()
               if line.startswith(prefix)]
    if [sample["image"] for sample in samples] != [frame.name for frame in sequence]:
        raise ValueError("incomplete or misordered overview gait metadata")
    first = samples[0]
    if any(sample["resident"] != first["resident"] or sample["rate"] != rate
           or sample["span"] != first["span"] or not sample["walking"] for sample in samples):
        raise ValueError("overview sequence changed walker, rate, span or action")
    poses = {(tuple(sample["position"]), sample["phase"]) for sample in samples}
    if rate == 0 and len(poses) != 1:
        raise ValueError("overview walker moved while paused")
    if rate != 0 and (len({position for position, _ in poses}) < 2
                      or len({phase for _, phase in poses}) < 2):
        raise ValueError("overview sequence did not sample both travel and gait")
    return samples


def main():
    args = sys.argv[1:]
    if "-h" in args or "--help" in args:
        print(__doc__)
        print("Named scenes: " + ", ".join(SCENES))
        return
    exe, out = "target/debug/sim_preview.exe", "docs/visual"
    if exe.endswith(".exe") and os.name != "nt":
        exe = exe[: -len(".exe")]
    names = []
    custom = None
    windowless = None
    while args:
        a = args.pop(0)
        if a == "--exe": exe = args.pop(0)
        elif a == "--out": out = args.pop(0)
        elif a == "--windowless":
            windowless = args.pop(0) if args else ""
        elif a == "--camera":
            try:
                custom = camera_scene(args[:5])
            except ValueError as exc:
                raise SystemExit(str(exc)) from exc
            del args[:5]
        elif a == "--pose":
            if custom:
                raise SystemExit("--pose cannot be combined with --camera or another --pose")
            try:
                custom = pose_scene(args[:9])
            except ValueError as exc:
                raise SystemExit(str(exc)) from exc
            del args[:9]
        else: names.append(a)
    if custom and names:
        raise SystemExit("--camera or --pose cannot be combined with named scenes")
    custom_name = "free-pose" if custom and "--capture-pose" in custom[2] else "custom"
    if windowless is not None:
        if not re.fullmatch(r"[0-9a-f]{40}", windowless) or windowless != build_id():
            raise SystemExit("--windowless requires the full SHA of the checked-out build")
        if sys.platform != "linux" or (not custom and (len(names) != 1 or names[0] not in SCENES)):
            raise SystemExit("--windowless requires Linux and one known still")
        try:
            windowless_viewport((custom if custom else SCENES[names[0]])[2])
        except ValueError as exc:
            raise SystemExit(str(exc)) from exc
    names = [custom_name] if custom else names or [name for name in SCENES if "-max" not in name]
    Image = load_image()
    pathlib.Path(out).mkdir(parents=True, exist_ok=True)
    # Preview writes here even when its executable was built elsewhere.
    pathlib.Path("target").mkdir(exist_ok=True)
    bad = 0
    for name in names:
        preset = custom if custom else SCENES[name]
        seed, minute, extra, produced = preset
        native_png = pathlib.Path(out) / f"{name}.native.png"
        native_report = pathlib.Path(out) / f"{name}.native.json"
        if windowless:
            for path in (native_png, native_report, pathlib.Path(out) / f"{name}.png"):
                path.unlink(missing_ok=True)
        sidecar = pathlib.Path(out) / f"{name}.camera.json"
        sidecar.unlink(missing_ok=True)
        pose_sidecar = pathlib.Path(out) / f"{name}.pose.json"
        pose_sidecar.unlink(missing_ok=True)
        pose_record = None
        src = pathlib.Path("target") / produced
        src.unlink(missing_ok=True)
        sequence = []
        if "--news-max" in extra:
            sequence = [pathlib.Path("target") / f"news-max-{frame}.png" for frame in (1, 2, 3)]
        elif "--sequence" in extra:
            sequence = [pathlib.Path("target") / f"seq-{frame:03}.png" for frame in range(24, 121, 12)]
        for frame in sequence:
            frame.unlink(missing_ok=True)
        try:
            argv = [os.path.abspath(exe), str(seed), "--minute", str(minute), *extra]
            options = {}
            if windowless:
                argv.extend(["--windowless-capture", windowless])
                env = {key: value for key, value in os.environ.items()
                       if key not in {"DISPLAY", "WAYLAND_DISPLAY", "WGPU_ADAPTER_NAME"}}
                options["env"] = dict(env, WGPU_BACKEND="vulkan")
            r = subprocess.run(argv, capture_output=True, text=True,
                               timeout=TIMEOUTS.get(name, DEFAULT_TIMEOUT), **options)
        except subprocess.TimeoutExpired:
            bad += 1
            print(f"{name:10s} seed {seed} minute {minute}: FAIL (timed out)")
            continue
        log = r.stdout + r.stderr
        verdict = "ok"
        readback = None
        if "panicked" in log or r.returncode != 0:
            verdict = f"FAIL (preview exit {r.returncode})" if r.returncode else "FAIL (preview panic)"
            # Preserve a bounded reason in Validation's stderr log, not the full renderer output.
            lines = [line.strip() for line in r.stderr.splitlines() if line.strip()]
            if not lines:
                lines = [line.strip() for line in r.stdout.splitlines() if "panicked" in line]
            for line in lines[-4:]:
                print(f"{name}: {line[:240]}", file=sys.stderr)
        elif not src.exists():
            verdict = "FAIL (no screenshot)"
        elif any(not frame.exists() for frame in sequence):
            verdict = "FAIL (incomplete capture sequence)"
        else:
            try:
                with Image.open(src) as frame:
                    im = frame.convert("RGB")
                verdict = scene_verdict(im)
                if verdict == "ok" and windowless:
                    readback = windowless_metadata(r.stdout, windowless, preset, im)
                if verdict == "ok" or not windowless:
                    im.resize((im.width // 2, im.height // 2), Image.LANCZOS).save(
                        pathlib.Path(out) / f"{name}.png", optimize=True)
            except (OSError, ValueError, KeyError, TypeError) as error:
                verdict = f"FAIL ({error})"
        if verdict == "ok":
            metadata = {"scene": name, "seed": seed, "minute": minute, "argv": extra}
            if "--capture-waterfront" in extra:
                prefix = "Waterfront camera: "
                camera = next((line[len(prefix):] for line in r.stdout.splitlines()
                               if line.startswith(prefix)), None)
                if camera is None:
                    verdict = "FAIL (missing waterfront camera metadata)"
                else:
                    fields = camera.split()
                    metadata["camera"] = {
                        key: float(value) for key, value in zip(fields[::2], fields[1::2])
                    }
            if "--capture-transport" in extra:
                prefix = "Transport capture saved "
                saved = next((line[len(prefix):] for line in r.stdout.splitlines()
                              if line.startswith(prefix)), None)
                if saved is None:
                    verdict = "FAIL (transport renderer exited without confirming the save)"
                else:
                    sample = json.loads(saved)
                    metadata["minute"] = sample["minute"]
                    metadata["transport"] = sample
            if "--capture-pose" in extra:
                try:
                    pose_record = {"scene": name, "build": build_id(), "seed": seed, "minute": minute,
                                   "argv": extra, "pose": pose_metadata(r.stdout, seed, minute, extra)}
                except (ValueError, KeyError, TypeError) as error:
                    verdict = f"FAIL ({error})"
            if "--capture-lamp-fog" in extra:
                prefix = "Lamp fog capture "
                sample = next((line[len(prefix):] for line in r.stdout.splitlines()
                               if line.startswith(prefix)), None)
                if sample is None:
                    verdict = "FAIL (missing lamp fog capture metadata)"
                else:
                    metadata.update(json.loads(sample))
            if "--capture-hall-yard-tools" in extra:
                prefix = "Hall yard capture "
                sample = next((line[len(prefix):] for line in r.stdout.splitlines()
                               if line.startswith(prefix)), None)
                if sample is None:
                    verdict = "FAIL (missing hall yard capture metadata)"
                else:
                    metadata.update(json.loads(sample))
            if sequence:
                try:
                    if "--news-max" in extra:
                        metadata["samples"] = news_max_metadata(r.stdout, sequence)
                    elif "--sequence-overview" in extra:
                        rate = int(extra[extra.index("--sequence-speed") + 1])
                        metadata["samples"] = overview_gait_metadata(r.stdout, sequence, rate)
                    metadata["sample_directory"] = name
                    sample_dir = pathlib.Path(out) / name
                    sample_dir.mkdir(exist_ok=True)
                    for frame in sequence:
                        with Image.open(frame) as image:
                            if scene_verdict(image.convert("RGB")) != "ok":
                                raise ValueError(f"blank viewport in {frame.name}")
                            if "--sequence-overview" in extra:
                                (sample_dir / frame.name).write_bytes(frame.read_bytes())
                            else:
                                image.save(sample_dir / frame.name)
                except (ValueError, KeyError, OSError) as error:
                    verdict = f"FAIL ({error})"
            if verdict == "ok":
                sidecar.write_text(json.dumps(metadata) + chr(10), encoding="utf-8")
                if readback:
                    image = src.read_bytes()
                    native_png.write_bytes(image)
                    readback.update(scene=name, argv=extra, sha256=hashlib.sha256(image).hexdigest())
                    native_report.write_text(json.dumps(readback) + "\n", encoding="utf-8")
                if pose_record:
                    pose_sidecar.write_text(json.dumps(pose_record) + chr(10), encoding="utf-8")
        bad += verdict != "ok"
        print(f"{name:10s} seed {seed} minute {metadata['minute'] if verdict == 'ok' else minute}: {verdict}")
    sys.exit(1 if bad else 0)

if __name__ == "__main__":
    main()
