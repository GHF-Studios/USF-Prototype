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
authority. The POC still needs explicit accuracy criteria and an external or
independently generated reference before any setting can be called accurate.
The diagnostic was temporary and is not part of the repository's test suite.

A shorter diagnostic disabled Barnes–Hut aggregation by setting its opening
angle to zero, leaving exact sphere-source evaluation in the same POC gravity
path. Over 36.5 simulated days, the `dt = 0.01` and `dt = 0.005` runs still
disagreed most strongly for Saturn/Mimas: pairwise relative separation differed
by `25.79%` (`3.15518e-4 AU`), and the maximum pairwise relative-velocity
disagreement was `76.22%`. This confirms that the timestep alone has a
material effect on close-moon trajectories over this shorter span; it does not
quantify one-year exact-source error or the separate error introduced by
Barnes–Hut aggregation. A matching `dt = 0.01` run with the default opening
angle (`0.5`) produced a bit-identical final state to the zero-angle run over
this same 36.5-day span. Thus the default tree introduced no observed endpoint
difference in this short comparison, while timestep refinement did. This does
not establish that the tree never aggregates or that its one-year error is
zero; a longer matching-step comparison remains useful.
