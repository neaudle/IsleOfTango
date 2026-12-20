# West Stack terrain pilot

The [1951 USGS Unalaska 1:250,000 topo, product 37029](https://store.usgs.gov/product/37029), locates both analogues. The [public USGS GeoPDF](https://prd-tnm.s3.amazonaws.com/StagedProducts/Maps/HistoricalTopo/PDF/AK/250000/AK_Unalaska_361626_1951_250000_geo.pdf) uses a 200 ft contour interval and NGVD 29 for elevations.

| Analogue | Transfer to Tango |
| --- | --- |
| Hog Island, near 53.906° N, 166.575° W. About 1.45 km long and 91 m above water according to the [NOAA Coast Pilot](https://nauticalcharts.noaa.gov/publications/coast-pilot/files/cp9/CPB9_C07_WEB.pdf#page=21). | A detached, elongated rock with one exposed face and a low shoulder. West Stack retains its fictional survey height of 96 m. Its nominal axis is 860 m long, about 59% of the analogue length. |
| Ballyhoo and Ulakta Head, near 53.914° N, 166.530° W and 53.923° N, 166.514° W. Ballyhoo reaches about 484 m in the [NOAA Coast Pilot](https://nauticalcharts.noaa.gov/publications/coast-pilot/files/cp9/CPB9_C07_WEB.pdf#page=18). | Two shoulders linked by a lower saddle. Tango's mainland spine adds up to 175 m of relief across a 3.9 km reach. |

The measurement source for calibration is the [USGS 3DEP Alaska 5 m bare-earth IfSAR DEM collection](https://data.usgs.gov/datacatalog/data/USGS%3Ae250fffe-ed32-4627-a3e6-9474b6dc6f0b). The National Map product query and image-service sample request did not return data in this worker, and there was no local DEM for either analogue. The shipped station arrays are authored from topo and chart evidence. Raster-derived calibration remains pending. No map image, raster, or bathymetry ships with the pilot. [National Map terms of use](https://www.usgs.gov/faqs/what-are-terms-uselicensing-map-services-and-data-national-map).

Each station specifies distance along the crest, offset of the crest, width on either side, and height. The sampler interpolates stations and evaluates the cross-section relative to its crest. The rock profile has a steep west face, a lower lee shoulder and a short submerged skirt. The seeded skerries rotate and scale the same asymmetric profile. On the mainland the profile adds relief to the dry ground, tapering at the shore and the profile boundary.

To calibrate the stations, crop source tiles locally, project into metres in UTM zone 3N, and sample along the crest and across the flanks. Record tile IDs, crop bounds, source vertical datum, the shoreline zero, transect coordinates and downsampling method. Retain the break-of-slope stations and reduced elevations. Tango uses fictional seabed depths.

## Profiles and anchors

Seed 42 elevations are in metres. The last column applies the shared Ground sampler's regional averaging and exact rock profile. The two harbour samples are in the water approaches, outside foundations.

| World x, y (m) | Regional before | Regional after | Ground after |
| --- | ---: | ---: | ---: |
| −8950, 800, west side | 87.2 | −13.8 | −15.7 |
| −8800, 800, west face | 85.0 | 60.0 | 60.0 |
| −8700, 800, West Stack survey point | 84.9 | 96.0 | 96.0 |
| −8600, 800, lee | 83.9 | 35.6 | 35.6 |
| −8400, 800, east side | 80.4 | −14.1 | −16.4 |
| −6650, −720, first mainland ridge | 95.2 | 270.2 | 257.9 |
| −6050, −1050, saddle | 174.1 | 216.1 | 225.4 |
| −5450, −1120, second mainland ridge | 257.2 | 421.2 | 411.8 |
| −3300, −2000, Radar Mast Hill | 690.1 | 690.1 | 687.2 |
| 0, 500, Reach harbour approach | −16.0 | −16.0 | −13.4 |
| 20000, 500, Bay harbour approach | −16.0 | −16.0 | −13.2 |

The landmark coordinates, working harbours, pier and street foundations, airstrip, Needle Peak and Crater Lake retain their existing definitions. Navigation's regional height and Preview's Ground use the same profiles. Preview samples Ground for rock geometry and water depth. Decorative elevation detail fades out over the stack. Across seeds 0–255, 254 had a wet sample on the east transect at y = 800 m. The seeded mainland reaches the stack along that transect in seeds 53 and 202.

## Validation and cost

Compare native Preview PNGs against the parent commit at seed 42, minute 5100. Use --capture-town -8700 800 1600 for the rock, --capture-town -6800 -250 6200 for the ridge and saddle, and the existing island preset for the full island. Check both harbour approaches. The Preview binary test terrain::tests::west_stack_mesh_retains_the_shared_cliff_and_water_gap checks the profile and mesh seam. The deferred sim_core library test geography::exposed_water_and_shelter checks landmark land/water classifications and sheltered fetch.

The fine window replaces 630 coarse cells with 10,080 cells at 10 m spacing, adding about 1.45% relative to the full terrain grid. Each mesh builder samples a window of 10,285 vertices. The land mesh adds 18,900 net triangles. Water can add up to the same amount before omitting dry cells. Added asset payload is zero bytes. Three passes over the coarse lattice took about 0.97 s before and 0.54 s after in an optimized standalone regional relief sampler. Preview startup, frame time and native comparisons remain pending.
