# Research ledger

## 2026-12-17 / Regional relief and marine access

- [USGS, southern Adak and Kagalaska](https://pubs.usgs.gov/bul/1028m/report.pdf#page=13) describes irregular coasts, stacks, lowlands and volcanic relief. The model combines these forms around local landmarks. No elevation data imported.
- [Red Blob Games, Mapgen4](https://www.redblobgames.com/maps/mapgen4/) demonstrates seed and terrain controls. We combine seeded multiscale variation with fixed settlement inlets and a passage constraint.
- [NOAA, Waves](https://www.noaa.gov/jetstream/ocean/waves) relates wave growth to wind, fetch and duration. We approximate exposure using eight rays, 250 m steps and a 12 km cap. The closure threshold is invented. No swell or duration model.

Original Rust implementation. References informed design only. No external code, tiles or imagery redistributed.
