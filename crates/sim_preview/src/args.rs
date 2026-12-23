//! The preview's command line: the seed in the first argument, `--help`, and
//! the help text that names every flag the preview reads.

/// The seed used when none is given, or when the first argument is a flag.
pub const DEFAULT_SEED: u64 = 42;

/// What the first argument asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Seed {
    /// Use this seed.
    Fixed(u64),
    /// Pick a random seed.
    Random,
}

/// What the command line asks the preview to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Launch {
    /// Open the window with this seed.
    Run(Seed),
    /// Print the help text and exit 0.
    Help,
    /// The first argument is neither a seed nor a flag; print it and exit 2.
    BadSeed(String),
}

/// Reads the arguments after the program name. `--help` or `-h` anywhere asks
/// for help. Otherwise no argument gives 42, `random` a random seed, a whole
/// number that seed, and a first argument starting with `--` gives 42 (capture
/// commands run that way). Anything else is a mistyped seed.
pub fn parse_launch(args: &[String]) -> Launch {
    if args.iter().any(|a| a == "--help" || a == "-h") {
        return Launch::Help;
    }
    match args.first().map(String::as_str) {
        None => Launch::Run(Seed::Fixed(DEFAULT_SEED)),
        Some("random") => Launch::Run(Seed::Random),
        Some(flag) if flag.starts_with("--") => Launch::Run(Seed::Fixed(DEFAULT_SEED)),
        Some(value) => match value.parse::<u64>() {
            Ok(seed) => Launch::Run(Seed::Fixed(seed)),
            Err(_) => Launch::BadSeed(value.to_string()),
        },
    }
}

/// The short usage printed after a mistyped seed.
pub const USAGE: &str = "usage: sim_preview [SEED | random] [FLAGS...]
       sim_preview --help    lists the controls and every flag";

/// The full `--help` text.
pub const HELP: &str = "Isle of Tango preview: draws one island and runs its residents.

usage: sim_preview [SEED | random] [FLAGS...]

Seed (first argument):
  (none)        seed 42
  NUMBER        that seed, a whole number such as 7 or 123456
  random        a random seed, printed at start
  --FLAG ...    a first argument that is a flag keeps seed 42

Controls:
  Space         start or pause the island
  Right arrow   step one minute while paused
  Backspace     return to the previous camera view
  Ctrl/⌘+F      find a resident or place
  W A S D       pan the camera; middle mouse drag also pans
  Q / E         turn the camera
  Up / Down     tilt the camera
  Mouse wheel   zoom
  Click         select a resident to see what they are doing
  R             reset the camera
  F9            switch the ground between generated and photo detail
  F12           save a screenshot to target/tango-FRAME.png
  C             switch between free camera and overhead; Escape leaves free camera
                  W A S D move, E / Q rise and fall, hold the right mouse
                  button (or Up / Down) to look, wheel sets the speed,
                  Shift is faster, P saves a photo without the interface to
                  target/free-camera/ with its pose and a replay command

General flags:
  -h, --help                 print this help and exit
  --ambience                 start with island ambience enabled (macOS)
  --minute M                 start at simulated minute M (default 5060)
  --force-rain               draw rain even when the weather is dry
  --force-snow               draw rain or snow as snow even when it is warm
  --force-wind KMH           draw the sea, surf, windsock and settlement grass for this wind speed
  --clouds off|low|high      world-space cloud quality (default low, the cheap fallback)
  --clouds-report            print cloud height, air conditions and mean frame time every 5 seconds
  --plain                    no rain streaks; with --capture-resident also survey light and no labels
  --no-flora                 skip the generated shrub and grass patches
  --no-models                skip the scattered kit models (rocks, bushes, flowers)
  --no-cast                  draw every resident as a block figure, not a modelled design
  --pip                      open the picture-in-picture view at start
  --watch-mode               start with the compact observer interface
  --roster-lifecycle         preview the village after a resident leaves and another joins
    --roster-control         use the original village roster for comparison
  --construction MOMENT     Hall yard (unloading, frame, open, rain, ready, missing-sailcloth)
  --cart-assembly STOCK      Reach cart order (ready, missing-wheelset, freight,
                             freight-missing-cable, freight-cancelled, habit, or habit-control)
  --hydroponics STAGE       Visit the salad bed (household, household-cut, sown, seedlings, leafing, mature, ready, low-oxygen, tending, cut, salad, dinner)
  --capture-hydroponics STAGE   Capture the same view (target/room.png)
  --reach-power BRANCH       Reach shifts (supplied, outage, with-part, without-part)
  --service-availability STAGE  compare the bakery and ferry (control, interrupted)
  --movement-crowd PLACE     start at the crowded Reach doorway or landing (cafe, ferry)
  --print-falls              list waterfall and cascade sites with their indices
  --window-size W H          set the window size for matched captures (default 1440 900)
  --scenario FILE            open a sim_doctor scenario file's intervention run at the end of its
                             window, following its resident, with the Log showing what differs
    --scenario-control       open the same file's matched control run instead

Capture flags (save a PNG under target/ and exit):
  --windowless-capture SHA   render an exact town, harbor or free-camera still offscreen;
                             use scripts/capture-visual.py --windowless SHA for proof
  --capture                  tour of set views, saved as target/tango-FRAME.png
  --capture-waterfront PORT frame the street approach and pier at reach or bay (target/town.png)
  --from-water              reverse the waterfront view to face land
  --capture-town X Z SPAN    town view centred on X,Z, SPAN metres across (target/town.png)
  --capture-pose EX EY EZ at TX TY TZ FOV
  --capture-pose EX EY EZ angles YAW PITCH FOV
                             screenshot-only free camera at world point EX,EY,EZ (height in
                             metres) aimed at TX,TY,TZ or along YAW (0 = -Z, 90 = +X) and
                             PITCH (up positive, within ±85) in degrees, FOV 10-120 degrees;
                             prints the resolved pose (target/pose.png)
  --game-only                with --capture-pose, leave the interface out, as a free
                             camera photo does
  --capture-settlement KEY [wide]
                             settlement toolbar view, optionally wide (target/town.png)
  --capture-falls N SPAN     look upstream at site N, or use cascade for the largest cascade
                             SPAN metres across (target/town.png)
  --capture-keepsakes VIEW   backpack, tote, postcard (a carrier in hand), or shelf;
                             add --close --plain for a clean close-up
  --capture-workbench VIEW   net-loft, net-waiting or cable-stand; pair with --capture-room
  --capture-room N           inside room N (target/room.png)
  --capture-close vise       with --capture-room, frame the repair-bench vise up close
  --capture-lamp-fog stocked|empty-cabinet
                             open the Bay ferry fog scene and report its delay
  --capture-harbor-help     meal shared after a ferry cancellation (target/harbor-help.png)
  --capture-freight STAGE    depot truck at loading, loaded, stalled, roadside-help, return, or delivered
  --capture-freight-routes STAGE
                             Bay freight routes at both-routes, detour, or shed-road
  --freight-supper BRANCH    Sill House supper (delivered or missed)
  --capture-market-salt STAGE
                             market salt at on-time, waiting, collected, reopened, serving, or no-salt
  --capture-jetty-survey STAGE  frame Jetty’s flight, the open ferry, or the shore crew (flight, open, shore)
  --capture-spindle-salvage STAGE  frame the amphibious lift, shore jack, or open ferry (lift, jack, open)
  --capture-gangway CREW     frame the Bay landing (staffed, delayed, recovery, missing-part, seed 988)
  --capture-repair-meeting STAGE
                             Pier walk repair meeting (gather, decided, control: no spare pin)
  --capture-transport STAGE  Bay service vehicles (shuttle, works, care-busy, control)
  --capture-exercise STAGE   follow a resident on a run or during a workout (run, workout)
  --capture-wash-water STAGE  Kittiwake water service (shortage, carrying, restored)
  --capture-clinic STAGE     Reach Clinic during a queue or closed shift (queue, closed)
  --capture-bench-lesson     active chisel lesson at the requested minute (target/room.png)
  --capture-cart-assembly STAGE
                             inspection, wheelset, joining, blocked, carry,
                             freight-waiting, freight-road, freight-cancelled, freight-joining,
                             habit-before, habit-after, habit-result, or habit-encounter
  --capture-building KIND N SPAN [YAW]
                             the Nth ground-floor room whose building matches KIND
                             (\"home\" = household halls, \"any\" = all), SPAN metres, optional yaw
  --capture-ferry N          follow resident N's current ferry (target/ferry.png)
  --capture-cast-views N     three-quarter and profile view of resident N (target/cast-*.png)
    --cast-front             save a front view in place of the three-quarter view
  --capture-resident N       follow resident N (target/resident.png)
  --roster-lifecycle         use the opening roster edit fixture
    --close                  close-up camera at eye level
    --behind                 with --close, look from behind the resident
    --sequence               save frames of the captured resident (target/seq-NNN.png)
    --sequence-dir DIR       save sequence frames in DIR (default target)
    --sequence-overview      with --sequence, keep one walker centred in the overview camera
    --sequence-resident N    with --sequence-overview, follow resident N instead of the longest walk
    --sequence-speed N       use N× speed for that capture (default 20, overview 1)
    --sequence-step N        save every N frames (default 12)
    --sequence-last-frame N  stop saving at frame N (20–3600, default 120)
  --capture-hall-yard-tools pair|later  find active yard duties in the seed (target/resident.png)
  --capture-harbor           the harbour (target/harbor.png)
  --capture-roads            top-down road map (target/roads.png)
  --capture-chart            the island chart (target/chart.png)
  --capture-view-history     resident → room → Back; save three target/view-history-*.png frames
  --capture-finder           search, inspect and locate; save three target/finder-*.png frames
  --capture-windsock         Kittiwake mast in two frames (target/windsock*.png)
  --capture-harbor-floats    Reach mooring row in two frames (target/harbor-floats*.png)
  --capture-wildlife STAGE   outbound, sighting, seals, spring, birds, or shoals
  --capture-field-game STAGE  football shot or winner (target/room.png)
  --capture-table-game STAGE  table game turn or winner (target/room.png)
  --boat-assist              start from Tess’s seed-42 breakdown at South Shoals
  --boat-assist-control      use the same breakdown with no ready boats at the slip
  --capture-harbor-story log|fault  Capture the mended skiff story or its original fault
  --harbor-news              Tess rows her broken skiff home and tells Ira at the Harbor
  --capture-news             the news feed with the auto-camera (target/news.png)
  --capture-return-visit news|venue
                             with --capture-news, show the return visit in News or at its venue
  --news-max                 with --capture-news, record the auto-camera at Max speed
    --news-local             show the Around town section in that news capture
    --home-routines          with --capture-news, save two frames of each home routine the
                             auto-camera picks at an ordinary speed (target/home-routine-*.png)
    --watchlist              pin two residents and a room and open the watchlist
    --news-show then|now     show the top help story from where it happened or its resident now
  --capture-island-life TAB  supplies, harvests, work, households or weather (target/island-life.png)
    --island-life-max        show the tab at maximum simulation speed
  --capture-chronicle        the island chronicle overview (target/chronicle.png)
    --chronicle-logbook      show the island logbook
    --chronicle-people VIEW  show the social ledger (village, pair, or news)
    --chronicle-places       show storied places by settlement
    --chronicle-week         open the current week instead
    --chronicle-with-news    leave News open beside the Chronicle
    --chronicle-day          open the latest finished day instead
    --chronicle-incident     open the latest incident (a Lantern Bay surge) instead
    --chronicle-max          run the island at Max speed while it is shown
    --chronicle-stories      open the island's Stories instead
    --chronicle-life N       open resident N's own days instead
    --chronicle-search WORDS open the history search for WORDS instead
    --chronicle-trace        with --chronicle-search, open the newest match with a kept cause and consequence

Playtest flags (drive this window from a harness; ordinary Preview only):
  --playtest TOKEN           read JSON commands on stdin bound to TOKEN (8-64 letters, digits,
                             - or _); replies start with \"Playtest: \"; captures and the
                             session log go to target/playtest/TOKEN/
    --playtest-build SHA     required: the full commit this binary was built from
                             (ISLE_BUILD_COMMIT); scene and capture flags are refused

  --isolated-playtester-v1 MAILBOX BUILD_SHA
                             open ordinary Preview for a private Runner playtest
    --windowless             optional last argument: draw that playtest off screen, with
                             no desktop window

Benchmark flags (measure, save target/frame-bench-rN.json and exit; use a release build):
  --frame-bench              warm the harbour, then time frames paused, at 20x and at Max
    --frame-bench-matrix     also the crowded cafe, the whole island and Follow+News
    --frame-bench-news       compare log, main live view and PIP on one paused live incident
    --frame-bench-roster R   village, island (default) or a resident count
    --frame-bench-no-vsync   present without VSync to show headroom

Diagnostic flags (print text and exit):
  --list-carriers            residents carrying goods and residents at a pastime
  --list-events              count of kernel events by system and kind
  --scan-social              print residents walking together and groups talking
  --trace-resident N         print each change in resident N's act, room or bag
  --until M                  with --scan-social or --trace-resident, stop at minute M
";

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn preview_args_no_argument_gives_42() {
        assert_eq!(parse_launch(&[]), Launch::Run(Seed::Fixed(42)));
    }

    #[test]
    fn preview_args_number_gives_that_seed() {
        assert_eq!(parse_launch(&args(&["42"])), Launch::Run(Seed::Fixed(42)));
        assert_eq!(
            parse_launch(&args(&["123456789", "--capture"])),
            Launch::Run(Seed::Fixed(123_456_789))
        );
    }

    #[test]
    fn preview_args_random_asks_for_a_random_seed() {
        assert_eq!(parse_launch(&args(&["random"])), Launch::Run(Seed::Random));
    }

    #[test]
    fn preview_args_flag_first_gives_42() {
        assert_eq!(
            parse_launch(&args(&["--capture-town", "600", "400", "1800"])),
            Launch::Run(Seed::Fixed(42))
        );
        assert_eq!(
            parse_launch(&args(&["--minute", "900"])),
            Launch::Run(Seed::Fixed(42))
        );
    }

    #[test]
    fn preview_args_mistyped_seed_is_rejected() {
        assert_eq!(
            parse_launch(&args(&["4z"])),
            Launch::BadSeed("4z".to_string())
        );
        assert_eq!(
            parse_launch(&args(&["-5"])),
            Launch::BadSeed("-5".to_string())
        );
        assert_eq!(
            parse_launch(&args(&["Random"])),
            Launch::BadSeed("Random".to_string())
        );
    }

    #[test]
    fn preview_args_help_wins_anywhere() {
        assert_eq!(parse_launch(&args(&["--help"])), Launch::Help);
        assert_eq!(parse_launch(&args(&["-h"])), Launch::Help);
        assert_eq!(parse_launch(&args(&["4z", "--help"])), Launch::Help);
        assert_eq!(parse_launch(&args(&["7", "-h"])), Launch::Help);
    }

    /// Every `"--flag"` string literal the preview's sources compare arguments
    /// with must appear in the help text, so a new flag cannot hide.
    #[test]
    fn preview_args_help_names_every_flag_the_sources_read() {
        let sources = [
            include_str!("main.rs"),
            include_str!("ambient.rs"),
            include_str!("clouds.rs"),
            include_str!("flora.rs"),
            include_str!("kenney.rs"),
            include_str!("cc0.rs"),
            include_str!("observer.rs"),
            include_str!("pip.rs"),
            include_str!("panel.rs"),
            include_str!("bridge.rs"),
            include_str!("water.rs"),
            include_str!("streams.rs"),
            include_str!("frame_bench.rs"),
            include_str!("playtest.rs"),
            include_str!("playtest/mailbox.rs"),
            include_str!("playtest/presentation.rs"),
        ];
        let mut flags = Vec::new();
        for src in sources {
            for piece in src.split('"').skip(1).step_by(2) {
                let name = piece.trim_start_matches("--");
                if piece.starts_with("--")
                    && !name.is_empty()
                    && name.chars().all(|c| c.is_ascii_lowercase() || c == '-')
                    && !name.ends_with('-')
                {
                    flags.push(piece.to_string());
                }
            }
        }
        assert!(flags.len() >= 20, "found only {flags:?}");
        for flag in flags {
            let listed = HELP
                .split(|c: char| c.is_whitespace() || c == ',')
                .any(|word| word == flag);
            assert!(listed, "--help does not list {flag}");
        }
    }
}
