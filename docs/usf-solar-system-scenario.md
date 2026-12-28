# POC Solar System scenario data

The POC's `SolarSystem` scenario is a named, typed Rust composition in
`crates/usf-poc/usf-content/scenarios/SolarSystem.scenario.rs`. It starts 36
named spherical-mass Phenomena: the Sun and eight planets; Earth's Moon; the
four Galilean moons; seven major Saturnian moons; five major Uranian moons;
Triton; Pluto and Charon; Ceres, Pallas, Vesta, and Hygiea; and Eris, Haumea,
and Makemake.

## State-vector query

Each stored position and velocity comes from a JPL Horizons Vector Table
request with these settings:

| Setting | Value |
| --- | --- |
| Epoch | 2027-01-01 00:00:00 TDB, JDTDB 2461406.5 |
| Center | Solar System barycenter (`500@0`) |
| Frame | ICRF, J2000 ecliptic plane |
| Correction | Geometric; no light-time or stellar-aberration corrections |
| Output | Cartesian position and velocity, AU and AU/day |
| Horizons API response version | 1.2 |

The target-specific ephemeris sources reported by Horizons are:

| Bodies | Reported source |
| --- | --- |
| Sun, Mercury, Venus, Earth, Moon | DE441 |
| Mars | MAR099 |
| Jupiter and Io, Europa, Ganymede, Callisto | JUP365 merged satellite solution |
| Saturn and Mimas, Enceladus, Tethys, Dione, Rhea, Titan, Iapetus | SAT441L |
| Uranus and Ariel, Umbriel, Titania, Oberon, Miranda | URA184 merged satellite solution |
| Neptune and Triton | NEP098 merged satellite solution |
| Pluto and Charon | PLU060 merged satellite solution |
| Ceres, Pallas, Vesta, Hygiea, Eris, Haumea, Makemake | Horizons small-body solutions JPL#48, #74, #36, #129, #103, #132, and #130 respectively |

This is one coordinate/time convention and one simultaneous epoch. The
body-specific ephemerides are not one globally fitted solution. Their source
labels are retained here so the imported values are auditable; the committed
Rust data itself is the reproducible startup snapshot and does not query the
network at runtime.

Reference: [JPL Horizons API documentation](https://ssd-api.jpl.nasa.gov/doc/horizons.html).

## Physical values and units

The scenario expresses length in AU, time in days, and mass as a ratio to the
solar mass. Its gravity constant is
`0.00029591220828411956 AU³ / (solar-mass · day²)`, the JPL solar GM converted
to AU³/day². Every sphere's radius is converted from kilometres to AU. Its
stored average density is derived from the source GM ratio and volume so the
POC's existing radius-and-density Mass procedure yields the corresponding
mass.

- Planet and dwarf-planet mean radii and masses come from [JPL Planetary
  Physical Parameters](https://ssd.jpl.nasa.gov/planets/phys_par.html).
- Satellite GMs and mean radii, plus planet-only GM values where moons are
  modeled separately, come from [JPL Planetary Satellite Physical
  Parameters](https://ssd.jpl.nasa.gov/sats/phys_par/). Planet-only values
  avoid adding a planet-moon system GM and then adding the selected moons a
  second time. Unmodeled small moons are omitted rather than spatially
  collapsed into their parent planet.
- Ceres, Pallas, Vesta, and Hygiea GM and radius values come from their JPL
  Horizons object summaries.
- Eris, Haumea, and Makemake masses are converted from the cited JPL mass-table
  values using the listed Newtonian gravitational constant; their radii use
  the JPL mean-radius table values.
- The Sun's 695,700 km radius is the nominal value in IAU 2015 Resolution B3.

References: [JPL Astrodynamic Parameters](https://ssd.jpl.nasa.gov/astro_par.html),
[IAU 2015 nominal solar/planetary quantities](https://www.iau.org/common/Uploaded%20files/IAUGA2015-Resolution-B3-recommended-nominal-conversion.pdf).

## Simulation interpretation

This scenario uses one POC Scale domain with AU coordinates and `f64` values.
It initializes all entries as explicitly named cross-layer creations, so the
same authored identity is classified into spherical-mass Semantic State and
materialized as a PointMass Phenomenon. The Mass Field's analytical spherical
procedures and the Gravity Kernel's spatially accelerated N-body path remain
the source for the live simulation; the imported rows are starting state, not
a hidden orbit propagator.

The scenario sets `dt = 0.01` day, the converted solar gravity constant, and a
`1e-9` AU softening length. The global POC orbit classifier remains
two-body-specific, so this many-body state is correctly represented as a
gravitationally influenced trajectory collection rather than snapped into
independent fitted orbits. This is a first dynamics and numeric-range stress
scenario. It does not claim high-precision long-term ephemeris reproduction,
full satellite completeness, relativistic/oblateness effects, or multiscale
USF semantics.

## Runtime budget is a separate acceptance gate

The intended single-scale POC gravity path has a hard runtime target: the
complete per-tick gravity and Field interaction work should remain comfortably
below 1 ms for the current 36-body scenario, including the accepted transition
work that belongs to that path. The first headless Release measurement timed
the public POC `step()` path: 20,000 measured transitions after 100 warm-up
transitions, grouped into 200 batches of 100. On an Intel Core i3-9100F at
3.60 GHz with Rust `1.103.0-nightly`, the mean was `153.9 µs/tick`; the median
batch mean was `153.0 µs`, the 95th-percentile batch mean `161.5 µs`, and the
slowest batch mean `168.4 µs`. This includes the POC schedule, gravity/Field
preparation and accepted publication, plus bounded trajectory-history
recording. It excludes workbench observation and rendering. The highest batch
mean was about 5.9x under 1 ms on this host. These are batch averages, not
per-tick tail latency or a cross-machine guarantee. Repeat on intended target
hardware and profile major phases before claiming a general budget is met.

After the small-source exact/pairwise gravity optimization, the same Release
protocol measured `47.6 µs/tick` mean, `47.3 µs` median batch mean, `50.5 µs`
p95 batch mean, and `53.0 µs` slowest batch mean. This is about 3.2x below the
first local mean and about 21x below 1 ms on the same host. It is still a local
batch average, not a cross-machine guarantee.

## Paused Workbench observation cost

A temporary headless diagnostic separately measured `RuntimeAccess::observe`
and the 125-address Mass/Gravity sampling batches. It does not include egui
layout, shape tessellation, or GPU presentation, so these numbers explain
simulation-side UI input cost, not complete application FPS.

| Workload | Release before batch API | Current Release | Default Debug | Debug with optimized `usf-poc` |
|---|---:|---:|---:|---:|
| Initial Solar System observation, no recorded history | 1.15 ms | 1.10 ms | 31.42 ms | 1.21 ms |
| Observation after 520 steps, full history | 2.41 ms | 2.46 ms | 35.77 ms | 2.65 ms |
| 125 gravity samples | 0.134 ms | 0.055 ms | 5.63 ms | 0.069 ms |
| 125 mass samples | 0.093 ms | 0.010 ms | 4.79 ms | 0.023 ms |

The initial observation includes 64 forecast transitions. A temporary diagnostic
with forecast steps set to zero reduced the earlier Release observation to 0.10
ms; the 64-step behavior was restored immediately. The forecast remains the
dominant observation cost. Current changes retain all 64 steps, avoid staging
duplicate coordinator and Semantic State copies in private forecasts, skip
classification work when the source set cannot form an isolated pair, and use
an allocation-light same-identity transition path. The runtime contract now
supports batch sampling; the POC resolves the ECS Field once for all requested
addresses, which reduced the measured Release cost for 125 samples by about
2.4x for gravity and 9x for mass. Development builds compile `usf-poc` at
optimization level 3: on this host the 36-body initial observation fell from
31.42 ms to 1.21 ms while retaining the same forecast. This profile leaves
debugging enabled but increases compile work for that crate. None of these
numbers includes egui layout, shape tessellation, or GPU presentation, so they
do not establish complete application FPS or the final 1.0 microsecond-level
target.

Do not trade away the target merely to obtain finer numerical agreement;
evaluate integrator, spatial acceleration, and scenario-domain choices against
both runtime and trajectory criteria.

The 36,500–292,000-transition runs below are offline diagnostic probes used to
compare numerical behavior across simulated time. They are not a proposed
runtime workload, an expected wait for users, or evidence that a simulation
tick is expensive. The first per-tick batch baseline is recorded above; the
target remains to be confirmed on intended hardware and workload conditions.

## First-year diagnostic

A temporary headless probe advanced the actual POC state for 36,500 fixed
steps (365 simulated days). All observed position and velocity components
remained finite; one authored body could then be removed, and reset restored
all 36. Relative total-energy change was `4.055221e-10`, computed from the
snapshot masses/positions/velocities using the same softened Newtonian pair
potential. Relative angular-momentum change was `1.895581e-15`. These figures
are observations of this one run and current Barnes–Hut/velocity-Verlet setup,
not an error tolerance, formal acceptance threshold, or comparison against a
reference ephemeris. The probe was temporary and is not part of the repository's
test suite.

## Fixed-step refinement probe

A second temporary headless probe ran the same 365-day scenario at four fixed
step sizes through the actual POC transition. The final accepted state was
compared against the initial state for softened Newtonian energy and angular
momentum, then adjacent step sizes were compared by all pairwise relative
separations and relative velocities. This is numerical evidence about the
current model, not an external ephemeris comparison.

| `dt` (day) | Transitions | Relative energy change | Relative angular-momentum change |
| ---: | ---: | ---: | ---: |
| 0.01 | 36,500 | `4.055233e-10` | `1.893966e-15` |
| 0.005 | 73,000 | `9.514811e-11` | `6.907405e-15` |
| 0.0025 | 146,000 | `2.255863e-11` | `1.682287e-14` |
| 0.00125 | 292,000 | `5.622284e-12` | `1.760274e-14` |

Conservation alone gives a falsely reassuring picture of close-moon resolution.
The worst pairwise relative-separation disagreement between adjacent
refinements was Saturn/Mimas in each comparison: `191.5%` for 0.01 versus 0.005
day, `62.0%` for 0.005 versus 0.0025 day, and `15.85%` for 0.0025 versus 0.00125
day. The maximum relative-velocity disagreements were about `235.5%`, `61.8%`,
and `16.2%`, respectively. Refinement is reducing the error, but even the two
finest runs do not establish close-moon trajectory accuracy.

This shows that the current default simulation settings are not demonstrated
to resolve the full scenario's close-moon dynamics. The probe changed `dt`
while keeping the Barnes–Hut opening angle fixed, so it does not isolate time
integration error from spatial-approximation error; that separation is the
next numerical investigation. It does not select a replacement policy: a
smaller global step raises the cost for every body, while adaptive/subcycled
evolution would need to preserve the same accepted cross-layer state and Field
authority. The POC still needs explicit accuracy criteria and broader external
reference coverage before any setting can be called accurate; the one-pair
endpoint check below is only a first anchor. The diagnostic was temporary and
is not part of the repository's test suite.

## First external endpoint check: Saturn and Mimas

To anchor the refinement evidence, the 365-day endpoint was compared with a
second JPL Horizons Vector Table query at JDTDB `2461771.5` (2028-01-01 00:00
TDB), using the same Solar System barycenter, geometric correction, ICRF/J2000
ecliptic frame, and AU/AU-day units as the initial state. Horizons reports
DE441 for Saturn's planetary state and SAT441L for Mimas. The reported
barycentric state vectors are:

| Body | Position (AU) | Velocity (AU/day) |
| --- | --- | --- |
| Saturn | `(8.305433011265993, 4.163883746133680, -0.4031031921551462)` | `(-0.002804321192575009, 0.004975707338306327, 0.00002508593534304375)` |
| Mimas | `(8.306655670699822, 4.163717118956048, -0.4031418875969235)` | `(-0.002114025426897745, 0.01217191051566092, -0.004065876735377246)` |

The POC endpoint error is the Euclidean norm of its vector difference from
Horizons. To remove most common barycentric error and focus on the moon's
phase around Saturn, the Mimas result compares the Saturn-relative state
(`Mimas - Saturn`) from each source:

| POC fixed step | Saturn position error | Mimas-Saturn relative position error | Mimas-Saturn relative velocity error |
| ---: | ---: | ---: | ---: |
| 0.01 day | `2.729315e-8 AU` | `2.483002e-3 AU` | `1.651449e-2 AU/day` |
| 0.005 day | `2.670190e-8 AU` | `7.909954e-4 AU` | `5.343654e-3 AU/day` |

Halving the step reduced the Saturn-relative Mimas position and velocity
residuals by about 3.1x. The very small Saturn error and larger Mimas phase
error are consistent with the earlier close-moon convergence signal. This is
not a pure integration-error measurement: the POC model is softened Newtonian
spherical bodies, while the JPL satellite solution includes effects absent
from this POC (including Saturn's non-spherical gravity). No acceptance
tolerance has been selected, and only this endpoint/pair has been checked.
The comparison therefore demonstrates a useful reference workflow, not
Solar-System-wide accuracy.

A shorter diagnostic disabled Barnes–Hut aggregation by setting its opening
angle to zero, leaving exact sphere-source evaluation in the same POC gravity
path. Over 36.5 simulated days, the `dt = 0.01` and `dt = 0.005` runs still
disagreed most strongly for Saturn/Mimas: pairwise relative separation differed
by `25.79%` (`3.15518e-4 AU`), and the maximum pairwise relative-velocity
disagreement was `76.22%`. This confirms that the timestep alone has a
material effect on close-moon trajectories over this shorter span. Matching
`dt = 0.01` runs with the default opening
angle (`0.5`) and zero-angle exact-source evaluation produced bit-identical
final states both over 36.5 days and over the full 365-day scenario. In this
scenario and with this opening angle, the tree therefore introduced no observed
trajectory difference; exact evaluation is not the bottleneck. This does not
establish that a tree can never aggregate in a different spatial distribution
or under a different opening angle.
