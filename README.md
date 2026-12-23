# Isle of Tango

Isle of Tango is a small world you can watch. It takes place in 2410, after Terminal Tango, on a fictional island in the Aleutians. People go to work, run errands, help their neighbors, and change their plans when the weather turns. You don't direct their day. You can follow someone, watch a town, or speed up time and see what happens.

This is an intentional monstrosity of AI agent scope creep, built just to see if I could. It's still a work in progress.

The ambition is emotional and physical maximalism: a place where a customer remembers a meal, a mechanic remembers a difficult repair, a friend has a favorite possession, and a mundane choice can turn into an extraordinary story. The island is not meant to be relentlessly cozy or relentlessly grim. Its people, ingenious machines, peculiar habits, strange old places and weather belong together.

## Take the island for a spin

Install stable Rust and Cargo. On Windows, you'll also need the MSVC C++ build tools. Open a terminal in this folder and run:

```sh
cargo run --release -p sim_preview -- 42
```

The first build takes a while. Ordinary play opens on a live tour of the island at 10×. Choose **Play stories** to start another tour. **Next story** changes the scene. **Follow this resident** or **Stay here** keeps you with a person or place. Press **Backspace** to return to your previous view.

Press **Space** to pause or resume time. Click a resident and press **F** to follow them. The number `42` picks this version of the island; change it for a different one.

| What you want to do | How |
| --- | --- |
| Pause or resume | **Space** |
| Advance one minute while paused | **Right arrow** |
| Change speed | **1–9**: 1×, 5×, 10×, 50×, 100×, 200×, 500×, 1000×, or Max |
| Find a person or place | **Ctrl/⌘+F** |
| Go back to the previous camera view | **Backspace** |
| Stop following and close the inspector | **Escape** |
| Move or zoom the camera | **WASD** or middle-drag to move; scroll to zoom |

**Feedback** is available in either layout. With a private feedback folder configured, you can attach a marked screenshot or submit a note alone. The note includes the seed, time and current story. Check **Sent notes** for updates.

Choose **Watch** for a simpler view or **Inspect** for the full controls. Neither changes the speed or who you're following. Hover over **?** for the rest of the shortcuts. Shortcuts don't fire while you type in a text box.

In VS Code, **Run and Debug → Isle of Tango → F5** starts with a random island. The **Run Island** build task uses seed 42.

<a id="read-the-island"></a>

## Tango in the terminal

You can also run the island without graphics. These commands read a week of village stories and a month of harbor activity:

```sh
cargo run -p sim_cli -- --seed 42 --days 7 --stories
cargo run -p sim_cli -- --seed 42 --days 30 --logbook
```

Use `--follow "Ada Cho"` to read one resident's day, `--social` to see relationships and disputes, or `--help` for the full list. To check a run for problems, start with the [diagnostics guide](docs/DOCTOR.md).

## Read more

- [The island and its history](docs/WORLD.md)
- [How residents spend their day](docs/SIMULATION.md)
- [Short stories from Tango](docs/story-references/README.md)
- [What's implemented](docs/FEATURES.md) and [what's planned](ROADMAP.md)
- [Project docs](docs/README.md), including [how the code fits together](docs/ARCHITECTURE.md) and [how to build and test it](docs/BUILD.md)
