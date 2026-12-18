# Scope Creep Simulator — Master feature wishlist

Watch an ordinary day without intervening. Pick a resident, follow a journey and trace what changed because of it. The [roadmap](../ROADMAP.md) groups this work into eight milestones. [Implemented features](FEATURES.md) and [run evidence](../PROGRESS.md) describe what works today.

Each checkbox describes the full scope of a capability. An open item may have a working first version. Keep simulated developments separate from [established canon](WORLD.md).

## Current focus

Follow a walk from home to the harbor. Inspect a shared stretch, compare a well-used path with an abandoned one, then trace a repair to the worker, shift and materials it cost. Start with [Settlement generation](#area-4), [Transportation and logistics](#area-21), [Utilities and infrastructure](#area-22), [Observer interface](#area-30).

## Contents

- **Island and settlements** · [Geography and terrain](#area-1) · [Weather and climate](#area-2) · [Ecology](#area-3) · [Settlement generation](#area-4) · [Buildings and interiors](#area-5)
- **Objects and bodies** · [Physical objects and materials](#area-6) · [Inventory and containment](#area-7) · [Character embodiment](#area-8) · [Physical interactions](#area-9)
- **People and everyday life** · [Character cognition and decision-making](#area-10) · [Memory and knowledge](#area-11) · [Emotions and psychology](#area-12) · [Relationships and social behavior](#area-13) · [Communication and information](#area-14) · [Domestic life](#area-15) · [Skills, hobbies, and personal projects](#area-16)
- **Production and public services** · [Crafting and manufacturing](#area-17) · [Food systems](#area-18) · [Economy and commerce](#area-19) · [Occupations and workplaces](#area-20) · [Transportation and logistics](#area-21) · [Utilities and infrastructure](#area-22) · [Healthcare and emergency services](#area-23)
- **Institutions and history** · [Governance and institutions](#area-24) · [Culture and community](#area-25) · [Terminal Tango-specific systems](#area-26) · [History and persistent world development](#area-27) · [Emergent storytelling](#area-28)
- **Observing and participating** · [Visualization and rendering](#area-29) · [Observer interface](#area-30) · [Audio and ambience](#area-31) · [Optional player interaction](#area-32)
- **Experiments and development** · [Simulation experimentation](#area-33) · [Simulation architecture and performance](#area-34) · [Content creation and extensibility](#area-35) · [Autonomous development infrastructure](#area-36)

[Research library](#research-reference-library) · [Backlog rules](#standing-instructions-for-the-backlog)

## Island and settlements

<a id="area-1"></a>
### 1. Geography and terrain

- [ ] Procedurally generated Aleutian archipelago
- [ ] Irregular coastlines, bays, peninsulas, and offshore islands (first version: geography.rs seeded sea stacks and skerries off the coast, 0.1-0.4 km wide and up to about 100 m high; they keep the harbour mouths, the southern passage and the surveyed shoals open. Limits: placement ignores bathymetry, no names, and nothing yet uses them for shelter or nesting)
- [ ] Volcanic mountains, calderas, ridgelines, and valleys (first version: geography.rs seeded rough lava fields running downhill from every third cone, plus seeded cinder cones with crater floors on the uplands, kept 1.9 km from surveyed sites; the drainage model fills the craters as tarns. Limits: tarns are unnamed and not yet used by ecology or water supply; more than about nine candidates cut roads off on some seeds)
- [ ] Geologically plausible terrain generation
- [ ] Erosion, sediment deposition, and drainage basins
- [ ] Rivers, streams, lakes, ponds, and wetlands
- [ ] Waterfalls, rapids, and seasonal waterways
- [ ] Beaches, coastal cliffs, and tidal flats (first version: geography.rs seeded stretches of sheer sea cliff, nearly vertical within a few tens of metres of the sea, and shallow tidal shelves to 3 m deep, both kept away from the two harbours. Limits: no beaches, no tide-driven flooding of the flats, nothing walks or nests on cliffs, and cliff and flat stretches are noise patches rather than geology)
- [ ] Ocean bathymetry and underwater terrain
- [ ] Soil composition, fertility, and permeability
- [ ] Terrain-dependent movement costs (first version: regional road planner charges grade quadratically and forbids water and cliffs; residents' own walking is not yet affected)
- [ ] Natural construction suitability
- [ ] Landslides, flooding, earthquakes, and volcanic activity
- [ ] Optional real-world elevation data import
- [ ] Persistent geographical changes
- [ ] Named geographical features with local histories
- [ ] Exploration and discovery (first version: four wild rooms 62-65 in content/rooms/wild/, reached by real roads that wear with use; settlements name a `trail` and a `shore` room and hobbies use venue kinds trail/shore; seed 42 21 days via test `wild_places_are_walked_out_to`: 6-9 residents and 6,000-14,700 pastime minutes per place; 14 residents out at once at minute 8300 (`--list-carriers`, `--capture-room 63/64`); contrast: before this, those hobbies were done in the town's market walk. Limits: only leisure uses them, no discovery or knowledge of places yet, rooms must be at z=0 (no grade model), distances 0.7-1.5 km)
- [ ] Multiple islands with independent settlements

<a id="area-2"></a>
### 2. Weather and climate

- [ ] Geographically informed Aleutian climate
- [ ] Atmospheric pressure and moving weather fronts
- [ ] Wind direction, speed, and terrain sheltering (first version: wind.rs bearing plus upwind-relief exposure multiplier; the ferry still uses the regional speed)
- [ ] Orographic precipitation and rain shadows
- [ ] Temperature variation by elevation (first version: conditions.rs 6.5 C per km lapse)
- [ ] Humidity, fog, and visibility (first version: conditions.rs humidity percent, visibility class and metres)
- [ ] Rain, sleet, snow, and hail (first version: conditions.rs precipitation kind by elevation lapse; not consumed by plans)
- [ ] Snow accumulation and melting (first version: conditions.rs snow depth by elevation, derived from the last 30 days)
- [ ] Ground freezing and thawing (first version: conditions.rs three-day mean temperature test; the island base climate rarely freezes at sea level)
- [ ] Seasonal daylight variation (first version: sky.rs day length by latitude and date)
- [ ] Sunrise, sunset, twilight, and moon phases (first version: sky.rs derives daylight, sun altitude, twilight and an 8-phase moon from latitude and clock; not yet consumed by plans or the observer)
- [ ] Ocean currents, tides, and waves (first version: tides.rs semi-diurnal tide with spring/neap and wind-driven wave height and sea state; no currents, not yet consumed by plans)
- [ ] Storm systems and coastal exposure
- [ ] Local microclimates
- [ ] Weather forecasting with uncertainty (first version: forecast.rs window forecast whose skill fades to climatology by four days; no characters read it yet)
- [ ] Character awareness of forecasts (first version: forecast.rs 06:00/18:00 wind bulletin, `planning.rs::heed_bulletin`; seed 42 60 days wind suspensions 594 to 365 and 563 `weather/heed` events, e.g. day 59 Nora Tan rests at Sill instead of staying out when 49 km/h is expected against the ferry's 48; contrast: no bulletin means every resident walks into the closed ferry. Limits: one shared bulletin, wind only, ferry legs only, nobody hears or tells it)
- [ ] Weather-dependent activities and transportation (first version: ferry crossings and evening homecomings follow the bulletin; sea hauls, rain and fog do not)
- [ ] Long-term climate variation

<a id="area-3"></a>
### 3. Ecology

- [ ] Regionally appropriate flora and fauna
- [ ] Maritime tundra and grassland ecosystems
- [ ] Plant growth, reproduction, and dormancy
- [ ] Soil nutrient cycles
- [ ] Decomposition and organic waste
- [ ] Insect populations
- [ ] Bird migration and nesting
- [ ] Marine mammal populations
- [ ] Fish populations and spawning cycles
- [ ] Predator-prey relationships
- [ ] Animal territories and feeding behavior
- [ ] Individual animals where appropriate
- [ ] Domesticated animals and pets
- [ ] Animal personalities and learned behavior
- [ ] Wildlife encounters with inhabitants
- [ ] Invasive species
- [ ] Habitat disturbance and recovery
- [ ] Fishing pressure and population recovery
- [ ] Environmental contamination
- [ ] Conservation efforts
- [ ] Ecological succession

<a id="area-4"></a>
### 4. Settlement generation

- [ ] Organic village layouts
- [ ] Historically layered settlement development
- [ ] Terrain-aware road and path placement (first version for the wider island: `geography/network.rs` plans a regional network by least-cost search over the relief, a 22.5 km settlement road under 12% grade plus tracks to each reachable landmark; seed 42 `sim_cli --days 0 --roads` lists 8 routes, 68 km, West Stack cut off as a sea stack; `sim_preview 42 --minute 5100 --capture-town 10000 -1500 34000` draws it; contrast: seed 7 leaves Needle Peak and both shoal landings unreached; limits: derived and not yet walked by residents, so no wear, traffic or repair, bridges over narrow gaps and demand-weighted loops now exist, no fords or tunnels, 200 m lattice relaxed into curves)
- [ ] Residential neighborhoods
- [ ] Commercial and industrial areas
- [ ] Harbors and waterfront infrastructure
- [ ] Public squares and gathering spaces
- [ ] Gardens and greenhouses
- [ ] Parks and recreational areas
- [ ] Community facilities
- [ ] Abandoned and repurposed structures
- [ ] Historical military remnants and infrastructure consistent with canon
- [ ] Property boundaries
- [ ] Land ownership and usage rights
- [ ] Settlement expansion driven by actual demand
- [ ] Building addresses and local place names
- [ ] Architectural variation between construction periods
- [ ] Informal paths formed by repeated pedestrian traffic and reclaimed through disuse

<a id="area-5"></a>
### 5. Buildings and interiors

- [ ] Multi-floor buildings
- [ ] Functional room layouts
- [ ] Doors, windows, stairs, and corridors
- [ ] Furniture and interior decoration (workers now take bench, desk, front or walking-route places by duty, but no counters, desks or shelves are drawn)
- [ ] Functional kitchens, bathrooms, and bedrooms
- [ ] Workshops with specialized equipment
- [ ] Shops with physical merchandise
- [ ] Warehouses with actual stored goods
- [ ] Building access permissions
- [ ] Locks and keys
- [ ] Indoor temperature and humidity
- [ ] Heating, ventilation, and insulation
- [ ] Indoor and outdoor lighting
- [ ] Water and electrical connections
- [ ] Sound transmission between rooms
- [ ] Dirt, clutter, and cleanliness
- [ ] Structural deterioration
- [ ] Building maintenance and renovation
- [ ] Construction using physical materials
- [ ] Personalized living spaces
- [ ] Buildings changing purpose over time
- [ ] Building histories including owners, occupants and changes of use

## Objects and bodies

<a id="area-6"></a>
### 6. Physical objects and materials

- [ ] Persistent individual item instances
- [ ] Data-driven item definitions
- [ ] Material composition
- [ ] Mass, dimensions, and volume
- [ ] Mechanical strength and flexibility
- [ ] Thermal properties
- [ ] Electrical properties
- [ ] Moisture absorption
- [ ] Corrosion and oxidation
- [ ] Wear, damage, and degradation
- [ ] Cleanliness and contamination
- [ ] Temperature-dependent item behavior
- [ ] Modular components and assemblies
- [ ] Interchangeable parts
- [ ] Item compatibility
- [ ] Manufacturing quality
- [ ] Repairability
- [ ] Customization and modification
- [ ] Item provenance and handmade attribution
- [ ] Ownership history
- [ ] Sentimental value
- [ ] Unique handmade objects
- [ ] Efficient aggregate representations for bulk resources
- [ ] Material conservation
- [ ] Thousands of meaningful item definitions over time

<a id="area-7"></a>
### 7. Inventory and containment

- [ ] Nested containers
- [ ] Shelves, cabinets, drawers, and lockers
- [ ] Bags, pockets, and backpacks
- [ ] Physical inventory locations
- [ ] Volume and weight constraints
- [ ] Container opening and closing
- [ ] Liquid containers
- [ ] Partial quantities
- [ ] Stacking and sorting
- [ ] Personal inventories
- [ ] Household inventories
- [ ] Physical commercial inventories
- [ ] Shared equipment storage
- [ ] Hand occupancy
- [ ] Worn equipment
- [ ] Item reservations
- [ ] Ownership and access permissions
- [ ] Lost and misplaced objects
- [ ] Character memory of item locations
- [ ] Individual organization preferences
- [ ] Automatic restocking
- [ ] Physical hauling and delivery

<a id="area-8"></a>
### 8. Character embodiment

- [ ] Individual physical characteristics
- [ ] Biological and mechanical embodiment
- [ ] Hunger and thirst
- [ ] Fatigue and sleep
- [ ] Circadian rhythms
- [ ] Nutrition and dietary preferences
- [ ] Thermal comfort
- [ ] Hygiene
- [ ] Strength and endurance
- [ ] Dexterity and coordination
- [ ] Physical reach
- [ ] Posture and body orientation
- [ ] Sitting, standing, and lying down
- [ ] Walking, running, climbing, and swimming
- [ ] Carrying and lifting
- [ ] Clothing and protective equipment
- [ ] Physical exertion and recovery
- [ ] Injury and illness
- [ ] Medical treatment and rehabilitation
- [ ] Aging and physical development where canon permits
- [ ] Sensory perception
- [ ] Individual physical habits
- [ ] Icon-specific capabilities and limitations
- [ ] Icon maintenance and energy requirements derived from canon

<a id="area-9"></a>
### 9. Physical interactions

- [ ] Picking up and placing objects
- [ ] Pushing, pulling, and dragging
- [ ] Opening and closing
- [ ] Filling and emptying
- [ ] Pouring and transferring liquids
- [ ] Mixing ingredients
- [ ] Cutting and shaping
- [ ] Fastening and joining
- [ ] Heating and cooling
- [ ] Cleaning and drying
- [ ] Assembling and disassembling
- [ ] Operating tools and appliances
- [ ] Operating machinery
- [ ] Wearing and removing clothing
- [ ] Reading and writing
- [ ] Playing musical instruments
- [ ] Object affordances based on actual properties
- [ ] Interaction prerequisites
- [ ] Interaction duration
- [ ] Physical accessibility and reachability
- [ ] Multi-character cooperative tasks
- [ ] Interrupted and resumed interactions
- [ ] Failed interactions and recovery
- [ ] Accidental damage

## People and everyday life

<a id="area-10"></a>
### 10. Character cognition and decision-making

- [ ] Individual personalities
- [ ] Values and moral preferences
- [ ] Interests and aversions
- [ ] Short-term intentions
- [ ] Long-term ambitions
- [ ] Competing goals
- [ ] Utility-based decision-making
- [ ] Multi-stage activity planning
- [ ] Context-dependent priorities
- [ ] Individual risk tolerance
- [ ] Curiosity and exploration
- [ ] Boredom and novelty seeking
- [ ] Attention and distraction
- [ ] Habits and routines
- [ ] Procrastination
- [ ] Impulsive decisions
- [ ] Planning mistakes
- [ ] Incomplete knowledge
- [ ] Incorrect beliefs
- [ ] Subjective interpretations
- [ ] Adaptation to unexpected circumstances
- [ ] Task abandonment and reconsideration
- [ ] Asking other characters for assistance
- [ ] Delegation
- [ ] Individual decision-making styles

<a id="area-11"></a>
### 11. Memory and knowledge

- [ ] Episodic memories
- [ ] Semantic knowledge
- [ ] Procedural knowledge
- [ ] Spatial memory
- [ ] Personal histories
- [ ] Memories associated with objects
- [ ] Memories associated with locations
- [ ] Memories associated with other characters
- [ ] Emotional significance
- [ ] Memory decay
- [ ] Imperfect recollection
- [ ] Contradictory accounts of events
- [ ] Learning through observation
- [ ] Learning through conversation
- [ ] Learning through experimentation
- [ ] Knowledge specialization
- [ ] Written records and external memory
- [ ] Information retrieval from books and documents
- [ ] Collective community knowledge
- [ ] Intergenerational knowledge transmission

<a id="area-12"></a>
### 12. Emotions and psychology

- [ ] Mood and emotional state
- [ ] Emotional responses to events
- [ ] Stress and relaxation
- [ ] Satisfaction and frustration
- [ ] Confidence and insecurity
- [ ] Loneliness and companionship
- [ ] Anticipation and excitement
- [ ] Pride in accomplishments
- [ ] Embarrassment
- [ ] Nostalgia
- [ ] Grief and loss
- [ ] Emotional regulation
- [ ] Individual coping mechanisms
- [ ] Attachment to places and possessions
- [ ] Emotional associations with memories
- [ ] Emotional influence on decisions
- [ ] Long-term personality development
- [ ] Meaningful individual differences without reducing personalities to stereotypes

<a id="area-13"></a>
### 13. Relationships and social behavior

- [ ] Acquaintanceships
- [ ] Friendships with varying degrees of closeness
- [ ] Romantic relationships
- [ ] Families and households
- [ ] Mentorships
- [ ] Rivalries
- [ ] Trust and distrust
- [ ] Respect and admiration
- [ ] Familiarity
- [ ] Reciprocity
- [ ] Social obligations
- [ ] Favors and informal debts
- [ ] Hospitality
- [ ] Gift giving
- [ ] Lending and borrowing
- [ ] Shared experiences
- [ ] Shared meals with household members and guests
- [ ] Shared hobbies
- [ ] Appropriate physical affection within individual boundaries
- [ ] Interpersonal disagreements
- [x] Apologies offered, not reconciliation (one half of a recorded disagreement can volunteer the island's own apologize intent to the other; nothing forgives by itself)
- [ ] Relationship deterioration
- [ ] Social circles
- [ ] Friend-of-friend introductions
- [ ] Group formation
- [ ] Social isolation
- [ ] Individual boundaries
- [ ] Reputation that differs between observers
- [ ] Relationship development through shared activities

<a id="area-14"></a>
### 14. Communication and information

- [ ] Contextual conversations
- [ ] Conversation topics derived from recent experiences
- [ ] Greetings and casual conversation
- [ ] Requests and offers
- [ ] Advice and instruction
- [ ] Negotiation
- [ ] Storytelling
- [ ] Humor
- [ ] Gossip
- [ ] Rumors
- [ ] Information distortion during transmission
- [ ] Secrets and selective disclosure
- [ ] Individual communication preferences
- [ ] Written correspondence (first version: one report carried by hand on a walk the island already walks - the keeper's own `work/seen` look at the station's lamp is written into the order's carried record at the station and told at the depot on the minute the keeper walks in, to the one resident standing there (`CarriedPart.report`, `state::Seen`, `supply.rs::told_at_depot`). Limits: no letter is a thing in the world, no garbling and no reply, one recipient per telling, and nothing the recipient learns feeds a plan)
- [ ] Telephones and messaging
- [ ] Radio communication
- [ ] Community announcements
- [ ] Local news
- [ ] Noticeboards
- [ ] Books, journals, and diaries
- [ ] Communication failures
- [ ] Optional generated dialogue grounded in actual simulation state

<a id="area-15"></a>
### 15. Domestic life

- [ ] Sleeping and waking routines
- [ ] Preparing tea and coffee
- [ ] Preparing breakfast, lunch, and dinner
- [ ] Cooking from actual ingredients
- [ ] Washing dishes
- [ ] Laundry
- [ ] Bathing and personal care
- [ ] Cleaning rooms
- [ ] Taking out rubbish
- [ ] Organizing belongings
- [ ] Shopping for household supplies
- [ ] Receiving deliveries
- [ ] Caring for pets
- [ ] Maintaining appliances
- [ ] Furniture rearrangement
- [ ] Home improvement projects
- [ ] Hosting visitors
- [ ] Household division of labor
- [ ] Differences in cleanliness and organization
- [ ] Domestic routines developing organically

<a id="area-16"></a>
### 16. Skills, hobbies, and personal projects

- [ ] Individual skill progression
- [ ] Practice and repetition
- [ ] Skill decay
- [ ] Transferable competencies
- [ ] Teaching and apprenticeships
- [ ] Cooking and baking
- [ ] Drawing and painting
- [ ] Photography
- [ ] Creative writing
- [ ] Reading
- [ ] Music
- [ ] Woodworking
- [ ] Metalworking
- [ ] Welding
- [ ] Electronics
- [ ] Programming
- [ ] Mechanical repair
- [ ] Gardening
- [ ] Fishing
- [ ] Hiking and outdoor recreation
- [ ] Cycling
- [ ] Exercise and sports
- [ ] Collecting
- [ ] Games and puzzles
- [ ] Sewing and textile work
- [ ] Model making
- [ ] Long-term personal projects and the stories they generate
- [ ] Unfinished projects
- [ ] Project material acquisition
- [ ] Experimentation and failed prototypes
- [ ] Individual craftsmanship styles
- [ ] Hobbies evolving into occupations
- [ ] Clubs forming around shared interests

## Production and public services

<a id="area-17"></a>
### 17. Crafting and manufacturing

- [ ] Raw materials and intermediate products
- [ ] Multi-stage production recipes
- [ ] Alternative production methods
- [ ] Material substitution
- [ ] Tool requirements
- [ ] Workspace requirements
- [ ] Skill requirements
- [ ] Energy requirements
- [ ] Production duration
- [ ] Partial completion
- [ ] Product quality variation
- [ ] Manufacturing tolerances where relevant
- [ ] Defective products
- [ ] Scrap and byproducts
- [ ] Batch production
- [ ] Custom orders
- [ ] Production planning
- [ ] Equipment setup
- [ ] Tool wear
- [ ] Machinery maintenance
- [ ] Repair and refurbishment
- [ ] Salvage and disassembly
- [ ] Recycling
- [ ] Reuse and repurposing
- [ ] Local manufacturing capabilities evolving over time

<a id="area-18"></a>
### 18. Food systems

- [ ] Fishing and seafood harvesting
- [ ] Greenhouse agriculture
- [ ] Outdoor gardening
- [ ] Seasonal food availability
- [ ] Imported food
- [ ] Ingredient properties
- [ ] Recipes and cooking techniques
- [ ] Food preparation tools
- [ ] Food temperature
- [ ] Spoilage
- [ ] Refrigeration and freezing
- [ ] Drying, smoking, and preservation
- [ ] Food storage
- [ ] Nutritional composition
- [ ] Individual taste preferences
- [ ] Dietary restrictions
- [ ] Portion sizes
- [ ] Leftovers
- [ ] Food waste
- [ ] Recipe experimentation
- [ ] Regional cuisine and culinary traditions
- [ ] Restaurants and cafes
- [ ] Community meals
- [ ] Food shortages and substitution

<a id="area-19"></a>
### 19. Economy and commerce

- [ ] Personal finances
- [ ] Household finances and budgeting
- [ ] Business finances
- [ ] Wages and salaries
- [ ] Employment contracts
- [ ] Pricing
- [ ] Supply and demand
- [ ] Shops and service businesses
- [ ] Informal exchange
- [ ] Bartering
- [ ] Gifts and charitable assistance
- [ ] Loans and debts
- [ ] Savings
- [ ] Purchasing decisions
- [ ] Business operating costs
- [ ] Maintenance expenditures
- [ ] Resource scarcity
- [ ] Import and export markets
- [ ] External economic dependencies
- [ ] Cooperative ownership
- [ ] Publicly owned services
- [ ] Entrepreneurship
- [ ] Business formation and closure
- [ ] Economic specialization
- [ ] Economic inequality where appropriate to canon
- [ ] Community responses to economic disruptions

<a id="area-20"></a>
### 20. Occupations and workplaces

- [ ] Individual employment
- [ ] Work schedules
- [ ] Workplace attendance
- [ ] Physical work tasks
- [ ] Task assignment
- [ ] Occupational specialization
- [ ] Workplace hierarchies
- [ ] Management and delegation
- [ ] Training and professional development
- [ ] Professional relationships at work
- [ ] Work breaks
- [ ] Workplace interruptions
- [ ] Equipment inspections
- [ ] Preventative maintenance
- [ ] Administrative duties
- [ ] Recordkeeping
- [ ] Workplace safety
- [ ] Absences and replacement workers
- [ ] Job satisfaction
- [ ] Career changes
- [ ] Retirement where applicable
- [ ] Businesses adapting to labor shortages

<a id="area-21"></a>
### 21. Transportation and logistics

- [ ] Pedestrian movement
- [ ] Terrain-aware pathfinding
- [ ] Bicycles
- [ ] Motorcycles
- [ ] Cars and utility vehicles
- [ ] Trucks and cargo transport
- [ ] Boats and fishing vessels (first version: outposts.rs sea rooms over South Shoals and Ribbon Beds, reached by a timed water leg from the harbor; fishing crews and evening sailors go out in calm seas. Limits: no individual vessels, owners, wear, crews, skill gates or preview boats; two grounds only; see FEATURES.md)
- [ ] Ferries
- [ ] Aircraft and external air connections
- [ ] Public transportation where appropriate
- [ ] Vehicle ownership
- [ ] Vehicle capacities
- [ ] Cargo loading and unloading
- [ ] Fuel and energy consumption
- [ ] Vehicle maintenance
- [ ] Parking and storage
- [ ] Transportation schedules
- [ ] Route planning
- [ ] Weather-related cancellations
- [ ] Road and path obstructions
- [ ] Delivery scheduling
- [ ] Warehousing
- [ ] Last-mile delivery
- [ ] Supply chain disruptions
- [ ] Emergency transportation
- [ ] Inter-island transportation
- [ ] Vehicle histories and customization
- [ ] Route choices that respond to load, grade, surface condition and known closures
- [ ] Street encounters between travelers with overlapping journeys

<a id="area-22"></a>
### 22. Utilities and infrastructure

- [ ] Electrical generation
- [ ] Electrical distribution networks
- [ ] Transformers and substations
- [ ] Energy storage
- [ ] Electrical demand variation
- [ ] Equipment capacity limits
- [ ] Electrical faults and outages
- [ ] Backup power
- [ ] Water sources
- [ ] Water treatment
- [ ] Water distribution
- [ ] Water storage
- [ ] Wastewater collection and treatment
- [ ] Stormwater drainage
- [ ] Heating infrastructure
- [ ] Fuel storage and distribution
- [ ] Telecommunications networks
- [ ] Radio infrastructure
- [ ] Internet connectivity
- [ ] Network and equipment failures
- [ ] Waste collection
- [ ] Recycling facilities
- [ ] Road maintenance with assigned crews, repair materials and deferred work
- [ ] Snow removal
- [ ] Harbor maintenance
- [ ] Infrastructure inspections
- [ ] Preventative maintenance schedules
- [ ] Spare parts dependencies (first version: the island's one part is kept as a spare at two working places - the cape station's authored store shelf and the repair shop's own tool cabinet, which the shop opens with - and a place that works its spare out is written into the depot's order book by the midnight count and served by one of its own people on the same walked plan (`supply_runs`, `supply_at`, `duty_need`, `Duty.needs`). Limits: one part, one depot, one delivery per order and one shop; a shop is served by the depot of its own town; nothing is asked of anywhere the ferry goes out to; no part is mended, so a worked-out spare leaves the island's serviceable stock for good)
- [ ] Cascading infrastructure failures
- [ ] Infrastructure expansion driven by demand

<a id="area-23"></a>
### 23. Healthcare and emergency services

- [ ] Clinics and medical facilities
- [ ] Medical personnel
- [ ] Medical supply inventories
- [ ] Illness and injury assessment
- [ ] Treatment and recovery
- [ ] Preventative healthcare
- [ ] Home care
- [ ] Emergency medical response
- [ ] Search and rescue
- [ ] Maritime rescue
- [ ] Fire detection and response
- [ ] Emergency shelters
- [ ] Disaster preparedness
- [ ] Emergency supply reserves
- [ ] Evacuation planning
- [ ] Community assistance during emergencies
- [ ] Specialized icon maintenance facilities

## Institutions and history

<a id="area-24"></a>
### 24. Governance and institutions

- [ ] Local government consistent with Terminal Tango canon
- [ ] Community meetings
- [ ] Public decision-making
- [ ] Administrative offices
- [ ] Public budgets
- [ ] Land-use planning
- [ ] Construction permits
- [ ] Environmental regulations
- [ ] Visitor permits
- [ ] Cordon administration
- [ ] Controlled tourism and visitor management
- [ ] Public infrastructure planning
- [ ] Community dispute resolution
- [ ] Informal governance
- [ ] Cooperative organizations
- [ ] Cultural preservation initiatives
- [ ] Civilian and icon institutional relationships
- [ ] Political disagreements
- [ ] Policy implementation and consequences
- [ ] Institutional memory
- [ ] Administrative inefficiencies
- [ ] Changing public attitudes

<a id="area-25"></a>
### 25. Culture and community

- [ ] Local identity
- [ ] Regional customs
- [ ] Community traditions emerging from repeated behavior
- [ ] Holidays and celebrations
- [ ] Seasonal festivals
- [ ] Shared cultural spaces
- [ ] Local music and art
- [ ] Community storytelling
- [ ] Historical preservation
- [ ] Museums and archives
- [ ] Cultural education
- [ ] Informal etiquette
- [ ] Community norms
- [ ] Local expressions and vocabulary
- [ ] Attitudes toward outsiders
- [ ] Cultural exchange
- [ ] Tourism-related tensions
- [ ] Cultural preservation versus economic development
- [ ] Traditions changing or disappearing
- [ ] Cultural differences between islands

<a id="area-26"></a>
### 26. Terminal Tango-specific systems

- [ ] Canon-compliant biological inhabitants
- [ ] Canon-compliant icons
- [ ] Individual icon histories
- [ ] Icon-specific occupations and responsibilities
- [ ] Mechanical and electronic maintenance
- [ ] Long-lived perspectives on historical events
- [ ] Differences in biological and icon perception
- [ ] Icon relationships with inhabitants
- [ ] Island guardianship
- [ ] Cultural stewardship
- [ ] Evolution of the cordon
- [ ] External cooperative political systems
- [ ] Sponsored visitors
- [ ] Remote cultural exchange
- [ ] Archipelago-wide relationships
- [ ] External geopolitical developments
- [ ] Explicit separation of established canon and generated history
- [ ] Canon consistency checks and validation tools
- [ ] Importable character profiles from the worldbuilding bible

<a id="area-27"></a>
### 27. History and persistent world development

- [ ] Persistent world chronology
- [ ] Character biographies
- [ ] Significant item histories
- [ ] Historical settlement maps
- [ ] Business histories
- [ ] Institutional histories
- [ ] Relationship histories
- [ ] Historical weather records
- [ ] Population changes
- [ ] Births and deaths where applicable
- [ ] Immigration and emigration
- [ ] Household formation
- [ ] Historical economic changes
- [ ] Technological adoption
- [ ] Infrastructure development
- [ ] Community responses to historical events
- [ ] Historical photographs or generated visual records
- [ ] Diaries and personal archives
- [ ] Preservation of important historical objects
- [ ] Automatically generated village chronicles (first version: counts-only chronicle, see daily summaries; no narrative text)

<a id="area-28"></a>
### 28. Emergent storytelling

- [ ] Detection of meaningful event sequences
- [ ] Causal relationships between events
- [ ] Ongoing character storylines
- [ ] Unresolved personal goals
- [ ] Unexpected friendships
- [ ] Mundane domestic stories
- [ ] Pleasant and affectionate moments
- [ ] Humorous misunderstandings
- [ ] Occupational successes and failures
- [ ] Community achievements
- [ ] Material shortages and adaptations
- [ ] Infrastructure-related disruptions
- [ ] Multi-character conflicts and resolutions
- [ ] Stories told from individual perspectives
- [ ] Retrospective event summaries
- [ ] Optional narrative generation grounded in recorded events
- [ ] Interesting developments without artificial drama injection

## Observing and participating

<a id="area-29"></a>
### 29. Visualization and rendering

- [ ] Detailed 2.5D island viewer
- [ ] Future 3D rendering of authoritative simulation state
- [ ] Terrain elevation shading
- [ ] Water rendering
- [ ] Animated waves (first version: surf strips, ambient.rs; stills only, motion unjudged)
- [ ] Vegetation rendering
- [ ] Building exteriors
- [ ] Building interiors
- [ ] Furniture and placed objects (first version: home table/stools/stove/shelf and workroom benches in scene.rs (local decor, not canon))
- [ ] Individual character appearance
- [ ] Character clothing and equipment
- [ ] Movement animations (first version: limb/arm swing, idle glance, breathing; --sequence frames)
- [ ] Physical interaction animations
- [ ] Posture changes (first version: seated at table/stool, workers at benches, shore line-up; activity.rs)
- [ ] Carried objects (first version: tool roll, meal pail, rain cape from Agent.inventory by category, activity.rs; verified on Eva Holt seed 42 minute 5100)
- [ ] Vehicles and boats
- [ ] Weather effects (first version: rain/snow streaks and wet/snow ground from kernel weather, ambient.rs; checked with --force-rain/--force-snow and seed 42 minute 1320; contrast: dry day shows none)
- [ ] Fog and atmospheric visibility
- [ ] Day-night lighting (first version: sun elevation lighting in scene.rs)
- [ ] Interior lighting (first version: lights.rs: window glow and light pools when dark and room occupied; seed 42 22:00; contrast: empty rooms stay dark)
- [ ] Seasonal visual changes (first version: grass, pines and shrubs re-tinted by the kernel's climate curve, ambient.rs `tint`; seed 42 `--minute 262900 --capture-town 440 370 700` midsummer lush green vs `--minute 394000` autumn ochre with orange shrubs vs default midwinter muted; limits: colour only, no leaf fall or snow cap, same curve as kernel temperature not a separate vegetation model)
- [ ] Construction and deterioration
- [ ] Smooth camera movement
- [ ] Character-following camera (first version: Follow checkbox plus the Follow view inset)
- [ ] Seamless zoom between island and room scales ((first version: terrain.rs draws one ground from sim_core's `Ground`, flat under rooms and streets and blended to relief, with no settlement plates; one sea slab, zoom to 45 km, top-bar 'Island' flies out with landmark/settlement labels; seed 42 `--capture-town 10000 -1500 34000` whole island vs `--capture-town 600 400 1800` Kettle Reach plate on the regional ground; village-to-island seam pass: regional ground beside a plate is repainted to the plate's exact seasonal grass and wet/snow sheet, vegetation across the island follows the season, regional road ribbons shrink from 90 m to about 6 m as you zoom in and stop at each plate edge; compare `--capture-town 300 500 1200` and `3000` at `--minute 5100` and `248000`; limits: the plate still has a flat top, rock rim and its own shoreline against the relief's 70 m-cell coast, so a faint edge and a stepped sandy beach remain; limits: the detailed plates are compressed local inventions, so Lantern Bay's plate sits on a bay the relief shows as water at its south; ground colours are height bands, no vegetation at regional scale)
- [ ] Building cutaway views
- [ ] Multiple simultaneous observation views (first version: top-bar "Follow view" toggle opens a picture-in-picture over-the-shoulder camera on the selected resident, `crates/sim_preview/src/pip.rs`; checked seed 42 minute 5100 `--capture-resident 0 --pip`, Eva Holt seated at her home table; contrast: toggle off = single view. Limits: one fixed inset, no per-view tilt/zoom, not yet exercised with live clicking.)
- [ ] Visual indication of actual ongoing activities (first version: stations, tools, smoke, dishes from kernel stock)

<a id="area-30"></a>
### 30. Observer interface

- [ ] Selectable characters (first version: click or dropdown, bookmarks (not persisted))
- [ ] Character profiles
- [ ] Current activity inspection
- [ ] Activity progress
- [ ] Current intentions
- [ ] Decision explanations
- [ ] Character needs and physical condition
- [ ] Inventory inspection
- [ ] Item inspection
- [ ] Object histories
- [ ] Building inspection
- [ ] Household inspection
- [ ] Relationship graphs and social network visualization
- [ ] Individual timelines
- [ ] Village news feed (first version: observer.rs News window with census; seed 42 minute 5400)
- [ ] Searchable event history (first version: `sim_cli --search TEXT --limit N` over system, kind, detail and actor; seed 42 `--days 2 --search closed` found 504 matches and lists the last N; contrast: unmatched text finds 0; limits: substring only, one run's events)
- [ ] Causal event exploration (first version: `sim_cli --trace ID` walks recorded parent ids and lists direct effects; seed 42 `--days 2 --trace 9000` runs Wake to Eat via four travel legs; limits: follows the first retained parent only)
- [ ] Interesting-event notifications (first version: weighted notable-event feed in News window)
- [ ] Automatic camera selection for interesting activities (first version: Auto camera in News window, 14 s cadence, scored from recent events)
- [ ] Observer bookmarks for favorite characters and locations
- [ ] Resource flow visualization
- [ ] Economic overlays
- [ ] Infrastructure overlays
- [ ] Ecological overlays
- [ ] Weather overlays
- [ ] Historical map comparison
- [ ] Daily and weekly village summaries (first version: `sim_cli --chronicle`, `crates/sim_cli/src/chronicle.rs`; seed 42 `--days 8 --chronicle` prints day 0-6 and one week from recorded events; contrast `--days 2` has no week line; limits: weather sampled per 12-hour chunk, no village-level prose, event-ring bounded)
- [ ] Street history showing footfall, closures, surface changes and repairs

<a id="area-31"></a>
### 31. Audio and ambience

- [ ] Wind and weather ambience
- [ ] Ocean and coastal sounds
- [ ] Wildlife sounds
- [ ] Interior room ambience
- [ ] Footsteps appropriate to surfaces
- [ ] Doors and physical object interactions
- [ ] Machinery and appliance sounds
- [ ] Vehicle and boat sounds
- [ ] Spatial audio
- [ ] Sound attenuation through walls
- [ ] Distant conversations
- [ ] Optional character voices
- [ ] Music originating from actual simulated sources
- [ ] Character perception of simulated sounds

<a id="area-32"></a>
### 32. Optional player interaction

- [ ] Pure observer mode as the default
- [ ] Possibility of embodying a character
- [ ] Direct character movement
- [ ] Physical object interaction
- [ ] Conversations with inhabitants
- [ ] Participating in ordinary activities
- [ ] Purchasing and owning objects
- [ ] Renting or owning property
- [ ] Employment and hobbies
- [ ] Building and decorating
- [ ] Traveling between islands
- [ ] Player actions subject to the same simulation rules as NPCs
- [ ] No special player-centric narrative assumptions
- [ ] Ability to return to observation without disrupting the world

## Experiments and development

<a id="area-33"></a>
### 33. Simulation experimentation

- [ ] Deterministic seeded generation
- [ ] Configurable initial conditions
- [ ] Configurable population
- [ ] Configurable resource availability
- [ ] Configurable simulation fidelity
- [ ] Pause and resume
- [ ] Single-step execution
- [ ] Variable time acceleration
- [ ] Headless simulation
- [ ] Save states
- [ ] Replay
- [ ] Branching timelines
- [ ] Controlled interventions
- [ ] Scenario editor
- [ ] Parallel experimental worlds
- [ ] Multi-seed outcome comparison
- [ ] Long-duration unattended runs
- [ ] Statistical analysis
- [ ] Behavioral diversity measurements
- [ ] Economic stability measurements
- [ ] Ecological stability measurements
- [ ] Detection of repetitive behavior
- [ ] Detection of deadlocks and stranded characters
- [ ] Detection of impossible resource states
- [ ] Detection of emergent systemic problems

<a id="area-34"></a>
### 34. Simulation architecture and performance

- [ ] Authoritative simulation state independent of rendering
- [ ] Stable spatial interfaces
- [ ] Deterministic random number streams
- [ ] Event-driven updates
- [ ] Variable subsystem update frequencies
- [ ] Spatial indexing
- [ ] Efficient pathfinding
- [ ] Pathfinding caches
- [ ] Parallelizable simulation workloads
- [ ] Safe concurrency
- [ ] Lazy evaluation
- [ ] Simulation level of detail
- [ ] Efficient off-screen simulation
- [ ] Background settlement simulation
- [ ] Memory profiling
- [ ] CPU profiling
- [ ] Performance regression testing
- [ ] Configurable computational budgets
- [ ] Optional local inference integration
- [ ] Inference caching and batching
- [ ] Graceful degradation when inference is unavailable
- [ ] Save format versioning
- [ ] State migration
- [ ] Crash recovery
- [ ] Long-running stability testing
- [ ] Scaling from 15 inhabitants to thousands without requiring a fundamental redesign

<a id="area-35"></a>
### 35. Content creation and extensibility

- [ ] Data-driven recipes
- [ ] Data-driven activities
- [ ] Data-driven occupations
- [ ] Data-driven buildings
- [ ] Data-driven furniture
- [ ] Data-driven species
- [ ] Data-driven vehicles
- [ ] Data-driven cultural practices
- [ ] Character definition editor
- [ ] World editor
- [ ] Building editor
- [ ] Item catalog browser
- [ ] Recipe dependency visualization
- [ ] Mod support
- [ ] Content validation
- [ ] Dependency validation
- [ ] Importing appropriately licensed external datasets
- [ ] Procedural content generation
- [ ] Research citations associated with content definitions

<a id="area-36"></a>
### 36. Autonomous development infrastructure

- [ ] Shared feature backlog
- [ ] Explicit subsystem ownership
- [ ] Agent task claiming
- [ ] Dependency tracking
- [ ] Shared interface documentation
- [ ] Independent agent worktrees
- [ ] Integration testing
- [ ] Automated simulation smoke tests
- [ ] Automated viewer screenshots
- [ ] Automated behavioral regression tests
- [ ] Automated long-duration simulation tests
- [ ] Research ledger
- [ ] Licensing and attribution ledger
- [ ] Persistent agent progress records
- [ ] Context exhaustion recovery
- [ ] Automated identification of simulation shortcomings
- [ ] Periodic architecture consolidation
- [ ] Dead code detection
- [ ] Duplicate implementation detection
- [ ] Token-efficient repository documentation
- [ ] Feature completion based on demonstrated runtime behavior

## Research reference library

Start with these sources and extend the [research ledger](RESEARCH.md) with useful findings, decisions, links and licensing constraints. A reference is a starting point. Verify claims and permissions before using material.

| Subject | Starting references |
| --- | --- |
| Procedural geography | Red Blob Games |
| Real-world geography | USGS, OpenStreetMap |
| Weather and oceanography | NOAA |
| Regional ecology | Alaska Department of Fish and Game |
| Items, materials, crafting | Cataclysm: DDA source code |
| Physical logistics | OpenTTD source code |
| Social simulation | CoMSES |
| Computational sociology | JASSS |
| Agent-based modeling | NetLogo |
| Object affordances | The Sims |
| Persistent histories | Dwarf Fortress |
| Autonomous activities | RimWorld |
| Autonomous ecosystems | Rain World |
| Physical infrastructure | Workers & Resources: Soviet Republic |
| Procedural culture | Caves of Qud |
| Character memory | Generative Agents research paper |

## Standing instructions for the backlog

- This wishlist is intentionally non-exhaustive. Agents are encouraged to discover, research, propose, and implement additional features.
- Features must not be considered complete merely because supporting types, interfaces, configuration fields, or tests exist. Completion requires functioning runtime behavior with observable consequences.
- Prefer vertical slices that connect multiple subsystems over isolated implementations.
- When selecting work, prioritize the most conspicuous deficiencies observed during actual simulation runs.
- Do not introduce artificial randomness solely to make the world appear interesting. Interesting behavior should emerge from interacting systems, individual differences, environmental conditions, and historical circumstances.
- Research real-world mechanisms and established implementations before inventing unnecessarily simplified substitutes.
- Maintain compatibility with Terminal Tango canon and distinguish generated developments from established lore.
- Complexity is encouraged. Disconnected complexity is not.

For each completion, record a normal run and a contrasting case, the seed and time, how to inspect the consequence, replay results and remaining limits. Include quiet outcomes as well as failures.
