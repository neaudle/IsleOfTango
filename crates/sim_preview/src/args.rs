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
  Explore       click Explore or tap WASD or an arrow to show controls during the opening story
  T             start or pause the island
  Escape        let go of what is followed or inspected; otherwise pause
                  and open the quick menu
  Right arrow   step one minute while paused
  Backspace     return to the previous camera view
  Shift+Backspace  go forward after Back
  Ctrl/⌘+F      find a resident or place
  W A S D       pan the camera; middle mouse drag also pans
  Q / E         turn the camera
  Up / Down     tilt the camera
  Mouse wheel   zoom
  Click         select a resident to see what they are doing
  R             reset the camera
  F5            save or load the island, even while driving
  F12           save a screenshot to target/tango-FRAME.png
  C             switch between free camera and overhead
                  W A S D move, Space rises, Ctrl sinks (E / Q too), hold
                  the right mouse button (or Up / Down) to look, L keeps the
                  mouse looking, wheel sets the speed, Shift is faster,
                  Escape opens the quick menu, P saves a photo without the
                  interface to target/free-camera/ with its pose and a
                  replay command

General flags:
  -h, --help                 print this help and exit
  --ambience                 start with island ambience enabled (macOS)
  --minute M                 start at simulated minute M (default 5060)
  --force-rain               draw rain even when the weather is dry
  --force-snow               draw rain or snow as snow even when it is warm
  --force-wind KMH           draw the sea, surf, windsock and settlement grass for this wind speed
  --clouds off|low|high      world-space cloud quality (default low, the cheap fallback)
  --clouds-report            print cloud height, air conditions and mean frame time every 5 seconds
  --plain                    no rain streaks
  --no-flora                 skip the generated shrub and grass patches
  --no-models                skip the scattered kit models (rocks, bushes, flowers)
  --no-cast                  draw every resident as a block figure, not a modelled design
  --watch-mode               start with only the story strip showing
  --print-falls              list waterfall and cascade sites with their indices
  --window-size W H          set the window size for matched captures (default 1440 900)

Feedback mode (opt-in):
  --feedback-requests FILE   show the developers' questions from FILE (a Markdown table:
                             Priority | Date | Description | Feedback) one at a time, go to
                             the scene each is about and write the answer into FILE;
                             ISLE_FEEDBACK_REQUESTS=FILE does the same

Capture flags (save one PNG under target/ and exit):
  --windowless-capture SHA   render a town, harbor or free-camera still offscreen (see README)
  --capture-town X Z SPAN    town view centred on X,Z, SPAN metres across (target/town.png)
                             a SPAN of 90000 or more opens the island map instead;
                             90000 + S (S under 10000) is the map S metres across at X,Z
  --capture-harbor           the harbour (target/harbor.png)
  --capture-pose EX EY EZ at TX TY TZ FOV
  --capture-pose EX EY EZ angles YAW PITCH FOV
                             screenshot-only free camera at world point EX,EY,EZ (height in
                             metres) aimed at TX,TY,TZ or along YAW (0 = -Z, 90 = +X) and
                             PITCH (up positive, within ±85) in degrees, FOV 10-120 degrees;
                             prints the resolved pose (target/pose.png)
  --game-only                with --capture-pose, leave the interface out, as a free
                             camera photo does
  --capture-resident N       follow resident N with their page open (target/resident.png)
  --capture-room N           inside room N, by index or key (target/room.png)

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
";
