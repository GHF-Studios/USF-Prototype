# USF Runtime Workbench Design

This document covers the runtime workbench only. POC definitions and simulation logic live in `usf-poc`; this app observes and edits instantiated state through its runtime adapter. There is no separate definition-authoring app.

This is an early, historical workbench direction, not a description of current behavior. Its original 0–35 scale navigator, permanent Mass A/B rule, and reset-preserves-edits semantics have been superseded. Use [the current architecture checkpoint](USF-Pseudo-Architecture.md), [the living research map](USF-Living-Research-Map.md), and [the current USF checklist](usf-todo.md) for current ownership and behavior.

## Scope

The runtime workbench is a place to inspect and manipulate a developing USF universe while watching its simulation. Its UI is downstream of the Core and selected POC content.

## Purpose

The workbench is a place to inspect and manipulate a developing USF universe while watching its simulation. Its navigation should make room for the whole intended subject—Universe, Definition and Kernels, Scales, Phenomena, Fields, and Semantic State—without presenting concepts as implemented before the model contains them.

## First usable slice

- A native desktop window has a persistent concept navigator, a central view, a right-side inspector, and simulation controls.
- The navigator includes Universe, Definition / Kernels, Scales, Fields, Phenomena, and Semantic State. The current build shows real data where available and marks concepts that have no runtime representation as not represented yet.
- Scales 0–35 can be selected. The gravity field is present only at Scale 0; higher scales show no value for that field, not a claim that the universe contains nothing there.
- A simple top-down radar view plots active point masses on the x/y plane and shows z as exact numeric state. The viewing context has a selected scale and an exact 3D viewpoint location. It is workbench UI state, not a new simulated object or a settled canonical-address API.
- The Phenomena page can add a point mass at the viewpoint and remove an added point mass. The original Mass A and Mass B remain permanent. Scene edits update the live field and reset inputs; creation and removal also keep the display hierarchy synchronized. Reset clears elapsed motion but preserves those scene edits. Stepping and running advance the existing Bevy-backed Universe.
- Simulation controls include Run/Pause, one Update, and Reset, with a visible update count. One running UI pulse advances one deterministic host Update.

## Technical direction

Use eframe/egui as the native workbench host and retain the headless Bevy App as the simulation backend. The runtime adapter owns the host `Universe` and advances it through the host API. Keep UI dependencies out of USF Core. Authored simulation definitions and POC-to-host installation are Rust modules in `usf-poc`.

Start with a typed adapter for the existing gravity experiment. Do not add a universal runtime reflection registry, a Kernel abstraction, a global coordinate ontology, or placeholder runtime objects for Phenomena and Semantic State. Generalize the inspection seam only after a second real model needs it.

## Current boundaries

The current universe exposes a recorded seed, configured scale range through its definition, `update()`, and typed field lookup. The recorded seed does not currently generate or change the demo's initial state. The private ECS world has no field catalogue or reflection metadata. The current gravity rule is an update closure and is not yet a first-class Kernel. Point-mass positions are coordinates in the gravity example; they do not establish a general location contract for all USF state. The collection-based gravity solver is O(N²), and this POC does not yet impose a general resource cap.
