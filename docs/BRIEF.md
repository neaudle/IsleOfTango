# Project: Terminal Tango — Living World Simulation

## Objective

Build a persistent, computationally ambitious, autonomous social simulation
set in the world of Terminal Tango.

The primary objective is to simulate an internally consistent, living
community whose inhabitants independently develop relationships, form
opinions, pursue ambitions, experience difficulties, acquire knowledge,
and influence one another over extended periods of time.

There is no prescribed gameplay objective, protagonist, narrative arc,
victory condition, or intended sequence of events.

The simulation itself is the entertainment.

Prioritize emergent complexity, psychological plausibility, causal
consistency, extensibility, observability, and computational efficiency.

The project is intended to undergo extensive, iterative, AI-assisted
development over a long period. Establish an architecture capable of
supporting substantial future complexity without requiring frequent
foundational rewrites.

Begin by creating the repository structure, architectural documentation,
development roadmap, and a functioning minimal simulation.

Do not stop after producing documentation or scaffolding. Implement,
compile, run, test, and demonstrate the initial simulation.

---

# 1. WORLD REFERENCE

Create docs/WORLD.md containing the following setting information.

This project shares the world of Terminal Tango but is independent of
its narrative. Do not reproduce the original story, introduce its
protagonists, or predetermine historical outcomes occurring during
the simulation.

Distinguish established setting information from new simulation-specific
inventions. Preserve this distinction in future documentation.

## 1.1 General setting

The setting is Earth, in the late 24th century, approaching 2400.

Human civilization has undergone centuries of technological,
environmental, political, and biological transformation.

Climate change has substantially altered regional habitability,
agriculture, settlement patterns, and geopolitical power.

The Aleutian Islands have become considerably more temperate, although
the region remains characterized by difficult maritime conditions,
rapidly changing weather, strong winds, fog, and geographic isolation.

Technological sophistication coexists with recognizable everyday life.

People still cook, socialize, maintain equipment, complain about their
neighbors, establish households, develop hobbies, fall in love, harbor
grudges, seek recognition, and occasionally make extraordinarily
questionable decisions.

Avoid generic cyberpunk aesthetics, universal dystopia, and technological
utopianism.

## 1.2 Civilization and political history

The historical nation-state system has evolved considerably.

Large regional cooperatives have developed, including Western and
Eastern political groupings encompassing much of the former American,
European, Russian, Chinese, Japanese, and Korean spheres.

Other regions, including Africa and South America, have developed
significant independent political and economic influence.

Advanced machine intelligences participate directly in governance,
infrastructure management, strategic planning, and regional affairs.

Historical military conflicts, technological competition, migration,
and environmental changes have shaped the present political order.

Political differences remain despite considerable technological and
economic interdependence.

The simulation initially operates at the community level. Global
political conditions should primarily exist as background influences
and external events.

## 1.3 Biological inhabitants

Civilization includes humans and diverse populations of biologically
engineered sophonts.

Engineered populations originated through multiple independent civilian,
commercial, scientific, and military development efforts.

They include anthropomorphic and other nonhuman forms, with substantial
variation in physiology, morphology, sensory capabilities, physical
requirements, and cultural backgrounds.

These populations have existed long enough to develop their own
communities, traditions, identities, and intergenerational relationships.

Treat them as ordinary people.

Species may influence physiology, environmental comfort, mobility,
dietary requirements, sensory perception, and physical interactions.

Species must not determine personality, morality, intelligence,
occupation, or social behavior through simplistic stereotypes.

Individual variation should be substantial.

The architecture should eventually accommodate characters with:

- Different body sizes and proportions
- Different locomotion capabilities
- Different sensory ranges
- Different dietary requirements
- Different thermal preferences
- Different sleep requirements
- Different physical capabilities
- Different lifespans and developmental rates

Represent these through configurable physiological profiles.

## 1.4 Icons

Icons are highly advanced, autonomous, sentient machine entities.

Many originated as substantial military or strategic systems and have
survived through multiple political and technological eras.

They possess individual personalities, memories, preferences,
relationships, values, loyalties, and independent judgment.

Their physical embodiments may include vehicles, installations,
aircraft, vessels, or other machinery.

An Icon's identity is conceptually distinct from its current physical
embodiment, computational resources, and communication interfaces.

Some operate using extensive interconnected computational and storage
infrastructure while retaining individual autonomy.

Approximately 20–30 major Icons are associated with the islands, with
lesser machine intelligences considerably more common.

Icons participate in governance, infrastructure, defense, preservation,
and ordinary community life.

They are neither universally worshipped nor treated as celebrities.
Residents may have familiar, casual, professional, affectionate,
antagonistic, or indifferent relationships with them.

Icons possess considerable capabilities but have limitations,
responsibilities, incomplete information, competing priorities, and
personal biases.

They should not function as omniscient simulation administrators.

Initially implement the architectural capability to support machine
persons without attempting to simulate the complete population of Icons.

## 1.5 The Aleutian Islands

The Aleutian archipelago possesses a distinct regional identity shaped
by its geography, Indigenous history, military history, isolation,
migration, engineered populations, and longstanding machine inhabitants.

Respect the historical and continuing presence of Unangax̂ communities.
Do not invent supposedly authentic Indigenous customs or terminology.

The region was historically subject to a substantial military cordon.

Over time, restrictions evolved into a combination of environmental
protection, land-use regulation, residency controls, visitor permits,
and cultural preservation measures.

A significant motivation behind these restrictions is the preservation
of the distinctive communities that developed during isolation.

Local institutions and Icons recognize the potential consequences of
unrestricted tourism, speculative development, displacement,
gentrification, and cultural homogenization.

Residents are generally proud of their communities and enjoy a
reasonably comfortable material standard of living.

The islands are not universally hostile to outsiders. Visitors,
temporary residents, sponsored guests, researchers, and cultural
exchange participants exist.

Remote presence and virtual cultural exchange are common.

Travel between settlements generally follows the island chain.
Open-ocean travel away from the chain presents additional hazards.

Transportation, communication, and supply networks should eventually
connect multiple independently functioning settlements.

## 1.6 Local governance

Civilian and military institutions coexist.

Civilian institutions manage ordinary community affairs, infrastructure,
residency, economic activity, and local disputes.

Military and strategic installations retain separate responsibilities
and restricted areas.

Icons may participate in either sphere and may possess considerable
institutional influence.

Institutions should consist of people, rules, resources, permissions,
positions, and responsibilities.

Institutional influence should emerge through these mechanisms.

## 1.7 Economic and technological conditions

Advanced technology and substantial automation have reduced many
historical forms of material scarcity.

Scarcity still exists in forms such as:

- Time
- Skilled labor
- Attention
- Desirable housing
- Land
- Transportation capacity
- Specialized equipment
- Replacement parts
- Energy and infrastructure capacity
- Social access
- Institutional permissions
- Personal favors

Residents maintain occupations, responsibilities, personal possessions,
shared resources, and economic relationships.

Fishing, maritime operations, maintenance, logistics, hospitality,
technical services, research, administration, and local production are
plausible activities.

Technology should have operational constraints, maintenance requirements,
ownership, availability, and failure modes.

---

# 2. INITIAL SCENARIO

Create one fictional settlement on a fictional Aleutian island.

Use a provisional settlement name and clearly identify it as
simulation-specific content.

Start with exactly 15 independently simulated adult residents.

Create original characters unrelated to the established story cast.

The initial settlement represents a small community within a much
larger inhabited archipelago.

Include a plausible mixture of human and engineered inhabitants.

Provide each resident with:

- A unique persistent identifier
- Name and age
- Physiological profile
- Personality
- Personal values
- Occupation
- Skills
- Household
- Home
- Daily responsibilities
- Preferences and dislikes
- Short-term and long-term goals
- Existing social relationships
- Personal history
- Initial subjective knowledge
- A small number of meaningful memories

Use varied household structures.

Establish existing acquaintances, friendships, professional relationships,
family relationships, minor grievances, obligations, and incompatible
personal preferences.

Avoid starting everyone as strangers.

Avoid making every character a dramatic archetype.

Most residents should be reasonably ordinary people with understandable
motivations and occasional contradictions.

Do not script future arguments, friendships, romances, reconciliations,
or other narrative outcomes.

Generate initial conditions capable of producing interesting outcomes.

## Initial locations

Include at minimum:

- Several residences
- A harbor
- A fishing cooperative
- A general store
- A cafe or communal dining establishment
- A maintenance workshop
- A small clinic
- An administrative office
- A community gathering space
- A communications or infrastructure facility
- A restricted former military installation
- Outdoor paths and public areas

Include at least one multistory building to validate vertical navigation.

The initial settlement should be compact enough that residents
regularly encounter one another without artificial scheduling.

---

# 3. TECHNICAL ARCHITECTURE

## 3.1 Technology stack

Use:

- Rust, stable toolchain
- Cargo workspace
- Bevy ECS for entity and component management where appropriate
- Rayon or Bevy task pools for parallel workloads
- Serde for serialization
- RON or TOML for human-editable content definitions
- SQLite for persistent historical records and inspection queries
- A lightweight graphical inspector using egui or an equivalent
  appropriate Rust-native solution
- Bevy rendering for the eventual 3D client

Use compatible, maintained dependency versions.

The authoritative simulation must run headlessly without initializing
a graphical environment, GPU, audio device, or window.

No external AI inference service should be required to run the simulation.

Avoid introducing a database dependency into individual simulation
ticks. Keep active simulation state in memory.

## 3.2 Repository organization

Establish clear separation between simulation logic, content,
persistence, presentation, and development tools.

Suggested structure:

    Cargo.toml
    AGENTS.md
    README.md
    ROADMAP.md
    PROGRESS.md
    crates/
        sim_core/
        sim_world/
        sim_agents/
        sim_social/
        sim_runtime/
        sim_persistence/
        sim_cli/
        sim_inspector/
    content/
        settlements/
        characters/
        species/
        actions/
        objects/
        occupations/
        configuration/
    docs/
        WORLD.md
        ARCHITECTURE.md
        SIMULATION.md
        COGNITION.md
        SPATIAL_MODEL.md
        DETERMINISM.md
        PERFORMANCE.md
        CONTENT.md
        decisions/
    scenarios/
    tests/
    benchmarks/

Treat this as a suggested dependency structure.

Avoid unnecessary crates, abstractions, empty modules, circular
dependencies, and speculative frameworks.

Document significant architectural decisions and their rationale.

---

# 4. SIMULATION KERNEL

Implement a deterministic, discrete-time and discrete-event hybrid
simulation.

Maintain an authoritative simulation clock independent of rendering
and real-world time.

Support:

- Pause
- Resume
- Single stepping
- Variable simulation speed
- Unlimited headless execution
- Advancing to a specified simulation timestamp
- Seeded world initialization
- Snapshots
- Save and load
- Reproducible execution

Use integer simulation time.

Use scheduled events for activities that do not require continuous
updates.

Avoid iterating every entity every second without a demonstrated reason.

Different systems should operate at appropriate timescales.

Examples:

- Local movement while actively traveling
- Immediate reactions to significant events
- Periodic needs and emotional updates
- Scheduled work and household responsibilities
- Daily memory consolidation
- Long-term relationship and personality development

Where practical, calculate continuous changes analytically from elapsed
simulation time.

A sleeping character should not require thousands of unnecessary
individual updates.

## 4.1 Event architecture

Represent meaningful occurrences as structured events.

Each event should contain, where applicable:

- Unique event ID
- Simulation timestamp
- Event type
- Actor
- Participants
- Location
- Relevant objects
- Structured payload
- Causal parent event IDs
- Originating subsystem

Distinguish authoritative events from observations of those events.

A character must not automatically learn about an event simply because
it exists in the simulation event history.

Support multiple independent systems reacting to events.

Prevent unbounded event recursion, feedback loops, and uncontrolled
event amplification.

Define explicit ordering and execution phases.

---

# 5. CPU UTILIZATION AND PARALLELISM

Design for efficient execution on modern multicore CPUs.

The primary performance metric is simulated time per unit of real time
at a defined level of simulation fidelity.

Support parallel execution where it provides measurable benefits.

Use a phased execution model where appropriate:

1. Determine which entities require updates.
2. Prepare read-only access to relevant world state.
3. Evaluate independent systems and decisions concurrently.
4. Collect proposed actions and state changes.
5. Resolve conflicts in a deterministic order.
6. Commit authoritative changes.
7. Schedule subsequent work.
8. Publish observations, events, and inspection data.

Avoid cloning the entire world for every decision cycle.

Avoid unnecessary synchronization, shared mutable global state,
per-character threads, excessive heap allocation, and fine-grained
locking.

Use stable identifiers and deterministic ordering.

Randomness must remain reproducible regardless of worker scheduling.
Consider keyed random streams derived from the world seed, subsystem,
entity, and decision occurrence.

Resolve conflicting actions explicitly.

Examples:

- Two residents attempting to use one workstation
- Multiple people purchasing the last available item
- A conversation interrupted by an emergency
- Two employees attempting to reserve the same vehicle
- A character leaving before another character reaches them

Do not assume that multithreading improves small workloads.

Benchmark single-threaded and parallel execution.

Provide benchmark scenarios for approximately:

- 15 characters
- 100 characters
- 500 characters
- 1,000 characters

Larger benchmark populations may use generated settlements and
simplified content.

Measure:

- Simulated seconds per real second
- Decisions per second
- Events processed per second
- Per-system execution time
- Memory consumption where practical
- Event queue depth
- Parallel scaling
- Persistence overhead

Report measured results honestly. Do not invent performance targets
or benchmark results.

---

# 6. SPATIAL SIMULATION

The authoritative world is a 2.5D simulation supporting future
full 3D visualization.

Use continuous horizontal coordinates with discrete vertical levels
and explicit connections between navigable surfaces.

The world hierarchy should support:

    World
        Region
            Archipelago
                Island
                    Settlement
                        Building
                            Floor
                                Room
                                    Object

Support outdoor spaces independently of buildings.

Use stable spatial identifiers.

Represent physical measurements in documented real-world units.

A position should support:

- Horizontal coordinates
- Navigable surface or level
- Elevation
- Orientation
- Associated spatial region

Avoid assuming that all floors have identical elevations or that
different buildings share a universal floor numbering system.

Support explicit transitions between surfaces through:

- Stairs
- Ramps
- Elevators
- Ladders
- Doors
- Other traversal mechanisms

Allow overlapping horizontal coordinates at different elevations.

Separate navigation connectivity from visual geometry.

## 6.1 Rooms and spatial relationships

Rooms must be first-class simulation entities.

Support:

- Occupancy
- Capacity
- Ownership
- Access permissions
- Privacy
- Adjacency
- Visibility
- Acoustic connectivity
- Temperature
- Lighting
- Available activities

Model doors and other portals as explicit connections.

Different spatial graphs may exist for:

- Physical movement
- Visibility
- Sound propagation
- Communication
- Infrastructure

For example, two rooms may share an acoustic connection without
providing a traversable connection.

## 6.2 Objects and affordances

Objects expose available interactions through configurable definitions.

Examples:

- Chairs provide seating
- Beds provide rest
- Refrigerators store food
- Workstations support specific tasks
- Doors provide controlled passage
- Communication terminals provide remote interactions

Objects may have capacity, ownership, condition, accessibility,
required skills, reservations, and interaction durations.

Characters should discover and evaluate available actions based on
their perceived environment.

## 6.3 Spatial scaling

Eventually support multiple simulation resolutions:

- Detailed local movement
- Room-level activity
- Building-level activity
- Settlement-level travel
- Inter-island travel

Changing simulation resolution must preserve meaningful causal
outcomes.

Opening or closing the renderer must not change authoritative
simulation results.

Do not implement the complete archipelago during the initial milestone.
Implement the necessary spatial boundaries so expansion does not
require replacing the world model.

---

# 7. CHARACTER SIMULATION

Treat each character as an autonomous agent.

Separate the following conceptual layers.

## 7.1 Personality

Represent relatively stable individual tendencies.

Potential dimensions include:

- Sociability
- Assertiveness
- Agreeableness
- Conscientiousness
- Curiosity
- Emotional sensitivity
- Impulsiveness
- Risk tolerance
- Empathy
- Patience
- Honesty
- Adaptability

Avoid independent arbitrary sliders where a simpler underlying model
would produce more coherent behavior.

## 7.2 Values

Represent what the character considers important.

Examples:

- Independence
- Security
- Community
- Loyalty
- Competence
- Tradition
- Fairness
- Privacy
- Recognition
- Material comfort
- Exploration

Values should influence decisions and interpretations of events.

## 7.3 Physiology

Initially simulate:

- Hunger
- Fatigue
- Energy or exertion
- Physical comfort

Design for later expansion into health, injury, environmental exposure,
sensory differences, and species-specific requirements.

## 7.4 Emotions and mood

Distinguish immediate emotional responses from longer-term mood.

Emotions should arise from interpretations of events, relationships,
expectations, needs, and values.

Support accumulation, decay, and context-sensitive reactions.

Characters should respond differently to the same occurrence.

## 7.5 Relationships

Relationships are directional.

A's relationship with B is independent of B's relationship with A.

Potential dimensions include:

- Familiarity
- Affection
- Trust
- Respect
- Resentment
- Fear
- Attraction
- Dependence
- Perceived obligation

Store relationships sparsely and avoid allocating a complete
population-wide relationship matrix without justification.

Relationships should change through experienced interactions.

Preserve the causes of significant relationship changes.

## 7.6 Subjective knowledge

This is a foundational architectural requirement.

Maintain separate representations of:

1. Objective world state
2. An individual's observations
3. An individual's beliefs
4. An individual's memories
5. An individual's expectations about other people

A character may:

- Lack relevant information
- Hold an incorrect belief
- Remember an event inaccurately
- Receive conflicting reports
- Distrust a source
- Conceal information
- Deliberately misinform another person

Represent beliefs using structured information with source,
confidence, timestamp, and supporting evidence where appropriate.

Do not grant the decision-making system unrestricted access to
objective information unavailable to the character.

Support limited reasoning about other characters' beliefs without
unbounded recursive theory-of-mind calculations.

## 7.7 Memory

Support episodic memories of meaningful occurrences.

Memories may contain:

- Event reference
- Participants
- Subjective interpretation
- Emotional significance
- Confidence
- Importance
- Time of formation
- Time of last recall

Design for eventual forgetting, consolidation, distortion, and
selective recall.

Avoid scanning a character's complete lifetime history for every
decision.

Keep active cognitive memory separate from archival simulation history.

---

# 8. DECISION-MAKING

Use utility-based action selection combined with lightweight
hierarchical planning.

Characters should evaluate available actions according to:

- Current needs
- Personality
- Values
- Emotional state
- Relationships
- Available information
- Expected consequences
- Time requirements
- Physical accessibility
- Social obligations
- Existing commitments
- Perceived risks
- Available resources

Provide configurable action definitions where practical.

Actions should support:

- Preconditions
- Expected duration
- Required resources
- Reservations
- Utility evaluation
- Execution phases
- Completion conditions
- Failure conditions
- Interruption behavior
- Resulting events

Include inertia and commitment costs to prevent characters constantly
switching between similarly scored actions.

Support bounded rationality.

Characters should have limited attention, information, planning depth,
and available decision time.

Record the contributing factors behind selected and rejected actions.

Initial executable actions should include:

- Sleep
- Eat
- Travel
- Work
- Rest
- Initiate conversation
- Accept or decline conversation
- Share information
- Assist another character
- Perform a personal activity

Avoid hardcoding behavior around specific named residents.

---

# 9. SOCIAL INTERACTIONS

Social interaction is a primary focus of this project.

Represent conversations as structured activities with participants,
intentions, topics, context, and outcomes.

Initially support a small vocabulary of meaningful social actions:

- Greeting
- Casual conversation
- Asking a question
- Sharing information
- Requesting assistance
- Offering assistance
- Expressing appreciation
- Complaining
- Disagreeing
- Apologizing

The outcome should depend on both participants.

Account for the relationship, setting, emotional state, perceived
intent, personal values, and conversation topic.

Characters should be able to independently initiate, decline,
interrupt, or leave conversations.

Information should propagate through actual communication and
observation.

A successful initial demonstration would be:

A resident observes an event, forms a belief about it, communicates
that belief to another resident, and the recipient subsequently makes
a different decision because of that information.

This should occur through general simulation mechanisms.

Do not script the outcome into the village scenario.

---

# 10. PRESENTATION AND FUTURE 3D CLIENT

Initially implement a functional developer-facing 2D inspector.

The presentation layer consumes simulation snapshots or incremental
state updates.

It must not own authoritative simulation state.

Provide:

- A top-down settlement map
- Buildings, rooms, doors, and paths
- Character positions
- Floor selection
- Character selection
- Pause and speed controls
- Event history
- Character inspection
- Relationship inspection
- Basic performance metrics

Use simple geometry and labels.

Visual polish is unnecessary during foundational development.

## Future 3D requirements

Design the simulation-to-renderer interface to support:

- Fully 3D terrain and buildings
- Multiple floors
- Character models
- Skeletal animation
- Different body proportions
- Furniture interaction
- Smooth movement interpolation
- Looking and facing directions
- Sitting and sleeping
- Procedural gestures
- Interior visibility and cutaways
- Camera-independent simulation
- Multiple visual representations of one entity

Expose meaningful semantic activity states.

For example, the simulation may report that a resident is seated,
drinking, and conversing with another resident.

The renderer determines the appropriate animation, hand positioning,
inverse kinematics, facial expression, and visual interpolation.

Do not make skeletal animation, rendering frames, or GPU physics
authoritative sources of simulation outcomes.

Do not build the full 3D renderer during the initial milestone.

---

# 11. OMNISCIENT INSPECTOR

The ability to understand emergent behavior is a core product feature.

Allow inspection of:

- Identity and background
- Personality and values
- Physiological state
- Current emotions and mood
- Relationships
- Subjective beliefs
- Memories
- Current activity
- Planned activities
- Available actions
- Rejected actions
- Utility contributions
- Recent observations
- Relevant causal history

Allow inspection of significant events and their causal ancestors.

The eventual inspector should answer questions such as:

- Why did this character leave work?
- Why does this character distrust another resident?
- Who originally reported this information?
- Which residents know about a particular event?
- Why did this character choose to socialize instead of eating?
- Where did a particular object go?
- Which event caused two residents to become estranged?

Provide human-readable summaries derived from structured simulation
data.

Do not require an LLM to explain decisions.

---

# 12. PERSISTENCE

Support versioned world saves.

A saved simulation should preserve all authoritative state required
for deterministic continuation.

Include:

- Simulation clock
- Entity identifiers
- Scheduled events
- Active actions
- Reservations
- Character states
- Relationships
- Beliefs
- Memories
- Relevant random state
- World configuration
- Content version information

Maintain searchable historical records independently of active
simulation state.

Support configurable history retention and logging detail.

Avoid unbounded active-memory growth.

Use asynchronous or batched persistence where appropriate.

Handle persistence failures explicitly.

---

# 13. OPTIONAL FUTURE LLM INTEGRATION

The simulation must remain fully operational without an LLM.

A future integration may use a local OpenAI-compatible inference
server for:

- Natural-language dialogue realization
- Conversation summarization
- Character journals
- Narrative descriptions
- Interpretation of unusual situations
- Proposing higher-level intentions

LLM-generated proposals must pass through normal simulation validation.

External inference must never directly mutate authoritative state.

Keep inference asynchronous.

For reproducible simulation, record accepted external inputs so they
can be replayed.

Do not implement an elaborate inference framework during the initial
milestone.

---

# 14. TESTING AND VALIDATION

Establish automated tests from the beginning.

Include tests for:

- Deterministic seeded initialization
- Repeatable simulation results
- Consistent results across worker counts
- Save/load continuation
- Spatial navigation
- Vertical traversal
- Resource reservations
- Conflicting actions
- Relationship directionality
- Information propagation
- Knowledge isolation
- Action interruption
- Event ordering
- Memory bounds

Include simulation invariants such as:

- An entity cannot occupy incompatible locations simultaneously.
- A character cannot use an inaccessible object.
- Capacity constraints cannot be silently exceeded.
- Consumed resources must exist.
- Actions cannot complete before their prerequisites.
- Characters cannot spontaneously acquire private knowledge.
- Scheduled events cannot move simulation time backward.
- Invalid numerical state must be detected.

Create a reproducible unattended simulation test.

Initially run the settlement for at least 30 simulated days and report:

- Completed actions
- Social interactions
- Relationship changes
- Information transfers
- Unfulfilled needs
- Failed actions
- Invariant violations
- Runtime and throughput
- Memory behavior

Investigate pathological outcomes such as:

- Characters endlessly repeating one action
- Residents never leaving home
- Permanent starvation despite accessible food
- Everyone becoming universally friendly
- Everyone becoming universally hostile
- Deadlocked conversations
- Exponential event growth
- Runaway memory consumption

A simulation that compiles but produces lifeless or incoherent behavior
is incomplete.

---

# 15. DEVELOPMENT PROCESS

Create an AGENTS.md file documenting persistent development rules.

Maintain:

- ROADMAP.md for planned work
- PROGRESS.md for completed work and current limitations
- docs/ARCHITECTURE.md for architectural boundaries
- docs/WORLD.md for setting information
- docs/decisions/ for significant design decisions

At the beginning of subsequent development sessions, inspect these
documents and the existing implementation.

At the end of each meaningful milestone:

1. Compile the project.
2. Run automated tests.
3. Run relevant simulation scenarios.
4. Inspect behavioral results.
5. Address discovered regressions.
6. Update documentation and progress.
7. Record outstanding limitations.
8. Commit coherent working changes if Git is initialized and permitted.

Prefer working vertical slices over large collections of incomplete
subsystems.

Do not silently replace functioning systems with simplified mock
implementations.

Do not hide failing tests, fabricate benchmark results, or claim
unimplemented functionality exists.

Avoid adding dependencies without a concrete purpose.

Prefer simple, explicit, testable implementations.

When encountering an unspecified minor design decision, make a
reasonable assumption, document it, and continue.

---

# 16. INITIAL IMPLEMENTATION MILESTONES

Complete these milestones sequentially.

## Milestone 0 — Foundation

- Inspect existing repository contents.
- Establish the Cargo workspace.
- Create persistent project documentation.
- Establish dependency boundaries.
- Implement simulation time, stable IDs, seeded randomness,
  scheduling, and structured events.
- Implement a headless CLI.
- Establish automated testing.

## Milestone 1 — Physical village

- Load one settlement from content files.
- Create buildings, rooms, objects, and navigable connections.
- Implement two-dimensional movement and vertical transitions.
- Instantiate 15 original residents.
- Implement sleep, hunger, eating, travel, and work.
- Demonstrate a functioning daily cycle.

## Milestone 2 — Social village

- Implement directional relationships.
- Implement basic personality and values.
- Implement utility-based decisions.
- Implement conversations.
- Implement subjective observations, beliefs, and memories.
- Demonstrate information propagation.
- Demonstrate lasting relationship changes.

## Milestone 3 — Observability

- Implement the basic 2D inspector.
- Implement character selection and inspection.
- Implement event and decision history.
- Implement causal tracing.
- Implement pause, step, and speed controls.

## Milestone 4 — Reliability and performance

- Implement versioned saves and loading.
- Verify deterministic continuation.
- Run long-duration simulation tests.
- Implement performance benchmarks.
- Profile expensive systems.
- Introduce or improve parallelism where measurements justify it.

---

# 17. FIRST EXECUTION INSTRUCTIONS

Begin implementation immediately.

First produce a short implementation plan based on the actual
repository and available development environment.

Then execute the plan without waiting for additional approval on
routine implementation decisions.

Prioritize obtaining a working headless simulation quickly.

Continue through the milestones in order for as long as the available
execution environment permits.

If unable to complete all milestones within one session, leave the
repository in a compiling, tested, resumable state with explicit
instructions in PROGRESS.md identifying the next task.

Provide exact commands for:

- Building the project
- Running the village simulation
- Specifying a simulation seed
- Advancing a given number of simulated days
- Running the graphical inspector when implemented
- Running tests
- Running benchmarks

The first meaningful success condition is being able to run a command
similar to:

    cargo run --release -p sim_cli -- \
        --scenario village \
        --seed 42 \
        --days 30 \
        --report

and receive a coherent report describing what happened to 15
independently acting residents over the course of a month.

The long-term ambition is a deeply simulated, expandable living world
capable of generating unexpected but explainable social history across
an entire archipelago.
