# West Stack terrain pilot

The [1951 USGS Unalaska 1:250,000 topo, product 37029](https://store.usgs.gov/product/37029), locates both analogues. The [public USGS GeoPDF](https://prd-tnm.s3.amazonaws.com/StagedProducts/Maps/HistoricalTopo/PDF/AK/250000/AK_Unalaska_361626_1951_250000_geo.pdf) uses a 200 ft contour interval and NGVD 29 for elevations.

| Analogue | Transfer to Tango |
| --- | --- |
| Hog Island, near 53.906° N, 166.575° W. About 1.45 km long and 91 m above water according to the [NOAA Coast Pilot](https://nauticalcharts.noaa.gov/publications/coast-pilot/files/cp9/CPB9_C07_WEB.pdf#page=21). | A detached, elongated rock with one exposed face and a low shoulder. West Stack retains its fictional survey height of 96 m. Its nominal axis is 860 m long, about 59% of the analogue length. |
| Ballyhoo and Ulakta Head, near 53.914° N, 166.530° W and 53.923° N, 166.514° W. Ballyhoo reaches about 484 m in the [NOAA Coast Pilot](https://nauticalcharts.noaa.gov/publications/coast-pilot/files/cp9/CPB9_C07_WEB.pdf#page=18). | Two shoulders linked by a lower saddle. Tango's mainland spine adds up to 175 m of relief across a 3.9 km reach. |

The measurement source for calibration is the [USGS 3DEP Alaska 5 m bare-earth IfSAR DEM collection](https://data.usgs.gov/datacatalog/data/USGS%3Ae250fffe-ed32-4627-a3e6-9474b6dc6f0b). Calibration requires local tiles or lossless crops for both analogues, their product metadata, and GDAL 3.9 or newer. The worker could not resolve the National Map index, had no local DEM for either site, and had no GDAL tools on PATH. The station arrays still use the pilot's topo and chart evidence. No map image, raster, or bathymetry ships with the pilot. [National Map terms of use](https://www.usgs.gov/faqs/what-are-terms-uselicensing-map-services-and-data-national-map).

Each station specifies distance along the crest, offset of the crest, width on either side, and height. The sampler interpolates stations and evaluates the cross-section relative to its crest. The rock profile has a steep west face, a lower lee shoulder and a short submerged skirt. The seeded skerries rotate and scale the same asymmetric profile. On the mainland the profile adds relief to the dry ground, tapering at the shore and the profile boundary.

## Calibration inputs

Query the [USGS 5 m product index](https://index.nationalmap.gov/arcgis/rest/services/3DEPElevationIndex/MapServer/3/query) by envelope in EPSG:4326. The [Alaska Elevation Portal](https://elevation.alaska.gov/) also supports area-of-interest selection. Select the IfSAR bare-earth DTM. Keep the product metadata with the download so the tile IDs, native resolution, horizontal CRS and vertical datum can be traced back to the source.

| Target | Initial crop envelope in WGS84 (west, south, east, north) |
| --- | --- |
| Hog Island | `-166.600 53.894 -166.551 53.921` |
| Ballyhoo–Ulakta headland | `-166.554 53.900 -166.493 53.942` |

The envelopes overlap near the coast to give both crops room for shoreline endpoints. Set `ISLE_SCRATCH` to a writable temporary directory for the crop and transect files. In a runner worker use its assigned scratch directory. Keep source and cropped rasters out of Git.

With the local source DEM paths in the shell arguments, run the following for each envelope. Substitute the headland bounds and output filename for the second crop. The [GDAL warp options](https://gdal.org/en/stable/programs/gdalwarp.html) align both crops to a 5 m UTM zone 3N grid. Nearest-neighbour reprojection retains the sampled source values. The `-novshift` option disables vertical conversion. Expect geoid-referenced elevations, and record the exact datum, geoid model and units from the tile metadata. The historical map uses NGVD 29 and the Coast Pilot reports heights above water, so compare the measured relief above a local shoreline baseline.

```sh
gdalwarp -t_srs EPSG:32603 -te_srs EPSG:4326 \
  -te -166.600 53.894 -166.551 53.921 -tr 5 5 -tap -r near \
  -ovr NONE -novshift -ot Float32 -dstnodata -9999 \
  "$@" "$ISLE_SCRATCH/hog-island-5m.tif"
```

Trace the crest on each crop and record its UTM coordinates. For Hog Island, sample across the crest through the summit and through both shoulders, extending each line to the water on both sides. On the mainland, sample along the two crests through the saddle and across all three stations. Record the polyline vertices and sample in metres at 5 m intervals. With GDAL 3.9 or newer, a file of space-separated UTM easting/northing pairs can be sampled using [gdallocationinfo](https://gdal.org/en/stable/programs/gdallocationinfo.html).

```sh
gdallocationinfo -geoloc -b 1 -valonly -E -field_sep , \
  "$ISLE_SCRATCH/hog-island-5m.tif" \
  < "$ISLE_SCRATCH/hog-island-stations.txt" > "$ISLE_SCRATCH/hog-island-transects.csv"
```

Use the mapped shoreline to identify the land portion and record the points used to estimate the shoreline baseline. Save the baseline in the source datum, the raw samples and the heights above that baseline. Treat empty and `-9999` samples as gaps and exclude offshore cells from the fit. Tango uses fictional seabed depths. Retain the measured breaks of slope and record the horizontal and vertical scaling used to map them to the authored stations. Keep the 96 m West Stack survey point and the two harbour approaches. Fit the mainland saddle against final ground heights because the authored rise adds to the existing relief.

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

Compare native Preview PNGs against the parent commit at seed 42, minute 5100. Use `--capture-town -8700 800 1600` for the rock, `--capture-town -6800 -250 6200` for the ridge and saddle, and the existing island preset for the full island. Check both harbour approaches. The Preview binary test `terrain::tests::west_stack_mesh_retains_the_shared_cliff_and_water_gap` checks the profile and mesh seam. The `sim_core` library test `geography::exposed_water_and_shelter` checks landmark land/water classifications and sheltered fetch.

Validation at `755590b665f2449dfdd37aec168b00ff3a69ba71` passed `geography::exposed_water_and_shelter` and captured the three native after views. The close view shows the detached rock and its shaded cliff. The peninsula view shows the ridge, but the saddle is hard to identify against the surrounding relief. The island view shows where both harbour towns sit. Parent images and close views of the two approaches were absent from this batch. For the calibrated commit, repeat the western views and capture Reach and Bay at approach scale.

The fine window replaces 630 coarse cells with 10,080 cells at 10 m spacing, adding about 1.45% relative to the full terrain grid. Each mesh builder samples a window of 10,285 vertices. The land mesh adds 18,900 net triangles. Water can add up to the same amount before omitting dry cells. Added asset payload is zero bytes. Three passes over the coarse lattice took about 0.97 s before and 0.54 s after in an optimized standalone regional relief sampler. Preview startup and frame time remain pending.
