# Research ledger

These dated notes record what informed each design, how it was adapted, and what source material was used. They describe the implementation at the time of the entry. See the [feature inventory](FEATURES.md) for current behavior.

## 2026-12-17 / Regional relief and marine access

- [USGS, southern Adak and Kagalaska](https://pubs.usgs.gov/bul/1028m/report.pdf#page=13) describes irregular coasts, stacks, lowlands and volcanic relief. The model combines these forms around local landmarks. No elevation data imported.
- [Red Blob Games, Mapgen4](https://www.redblobgames.com/maps/mapgen4/) demonstrates seed and terrain controls. We combine seeded multiscale variation with fixed settlement inlets and a passage constraint.
- [NOAA, Waves](https://www.noaa.gov/jetstream/ocean/waves) relates wave growth to wind, fetch and duration. We approximate exposure using eight rays, 250 m steps and a 12 km cap. The closure threshold is invented. No swell or duration model.

Original Rust implementation. References informed design only. No external code, tiles or imagery redistributed.

## 2026-12-17 / Returning to depleted sites

[Individual-based foraging example in JASSS](https://www.jasss.org/23/2/7/S6-ODD.pdf#page=17) uses fading memory of patch success to steer revisits. Adapted the time-limited memory principle to failed meal trips. The 90 to 150 minute interval is a simulation choice, with no claim about human behavior. No code or model data copied.

## 2026-12-17 / Meal accounting
[NetLogo Sugarscape 2](https://github.com/NetLogo/models/blob/main/Sample%20Models/Social%20Science/Economics/Sugarscape/Sugarscape%202%20Constant%20Growback.nlogox) separates resource acquisition, personal stock and metabolic use. Applied that distinction to takeaway and eating. Reserve policy and sleep margin are local assumptions. No NetLogo source or assets copied.

## 2026-12-17 / Surface drainage and springs
[RichDEM Priority-Flood](https://github.com/r-barnes/richdem/blob/master/include/richdem/depressions/Barnes2014.hpp) informed spill levels and routing across flats. [Flow accumulation](https://pro.arcgis.com/en/pro-app/3.0/tool-reference/spatial-analyst/flow-accumulation.htm) informed channel selection. [USGS on Dutch Harbor](https://pubs.usgs.gov/of/1995/0411/report.pdf#page=6) describes streams, lakes and shallow groundwater. [USGS on springs](https://www.usgs.gov/water-science-school/science/springs-and-water-cycle) links yield to recharge area and precipitation. Original Rust code. No source code, maps or data imported. Daily rain distribution and yield coefficients are scenario choices.

## 2026-12-17 / Roads and trails

- [Helbing et al., active walkers](https://journals.aps.org/pre/abstract/10.1103/PhysRevE.56.2527) motivated reinforcing traveled ground and letting unused tracks fade. The current implementation changes speed and visibility along generated links. Free choice of shortcuts remains open.
- [Galin et al., Procedural Generation of Roads](https://onlinelibrary.wiley.com/doi/10.1111/j.1467-8659.2009.01612.x) informed weighted path costs and obstacle avoidance. Here a visibility graph routes around oriented building footprints and discounts existing approaches. Grade is still absent.
- [FHWA gravel road guide](https://www.fhwa.dot.gov/construction/pubs/ots15002.pdf#page=35) describes wet damage and spot repairs. Local repair quantities, material choices and thresholds are gameplay assumptions. No source code, imagery or assets copied.
