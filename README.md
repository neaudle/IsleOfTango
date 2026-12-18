# Isle of Tango

Welcome to the Isle of Tango, a fictional Aleutian community in 2410. Watch the residents of Kettle Reach and Lantern Bay go to work, go fishing, and revise their plans when the weather cuts in. 

This is an intentional monstrosity of AI agent scope creep, built just to see if I could.

## Take the island for a spin

You'll need stable Rust and Cargo. On Windows, you'll also need the MSVC C++ build tools. Open a terminal in the repository root and run:

```powershell
cargo run --release -p sim_preview -- 42
```

The first build takes a while. When the window opens, press **Space** to start or pause the island. Pan with **WASD**, zoom with the mouse wheel, and click a resident to see what they're up to. Change `42` to try another seed. In VS Code, **F5** launches the preview with a random seed.

## Tango in the terminal

Run a week and read the village stories:

```powershell
cargo run -p sim_cli -- --seed 42 --days 7 --stories
```

For a month of voyages, repairs, and other matters of harbor gossip, open the logbook:

```powershell
cargo run -p sim_cli -- --seed 42 --days 30 --logbook
```

Add `--follow "Fulmar"` to keep tabs on one skiff. Everybody needs a dance partner, even a boat with a split seam.

For who fell out, who heard about it and who made it up, read the social ledger (rules and limits in [docs/SOCIAL.md](docs/SOCIAL.md)):

```powershell
cargo run -p sim_cli -- --seed 42 --days 30 --social --limit 3
```

## More island

- [Sample chronicles](docs/CHRONICLES.md)
- [The world of Tango](docs/WORLD.md)
- [Project documentation](docs/README.md)
