# USF Workbench Design

> This is an earlier proposal. Its package names and adapter layout have been superseded by [the current architecture checkpoint](USF-Pseudo-Architecture.md) and [Workbench Direction](USF-Workbench-Direction.md). Keep it as design history; use those documents for current behavior.

## Scope

This document describes the runtime POC workbench (`usf-poc-workbench`), including its internal UI shell. The compile-time Node authoring tool is a separate executable, `usf-definition-workbench`; it does not share runtime navigation, state, or editor pages.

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

Use eframe/egui as the native workbench host and retain the current headless Bevy App as the simulation backend. The POC runtime adapter owns the `Universe` and advances it through the public host-update API. Keep the UI shell in its internal module in `usf-poc-workbench`; do not add UI dependencies or Bevy reflection to the USF core. Node registration and Rust composition belong to `usf-definition-workbench`, before runtime.

Start with a typed adapter for the existing gravity experiment. Do not add a universal runtime reflection registry, a Kernel abstraction, a global coordinate ontology, or placeholder runtime objects for Phenomena and Semantic State. Generalize the inspection seam only after a second real model needs it.

## Current boundaries

The current universe exposes a recorded seed, configured scale range through its definition, `update()`, and typed field lookup. The recorded seed does not currently generate or change the demo's initial state. The private ECS world has no field catalogue or reflection metadata. The current gravity rule is an update closure and is not yet a first-class Kernel. Point-mass positions are coordinates in the gravity example; they do not establish a general location contract for all USF state. The collection-based gravity solver is O(N²), and this POC does not yet impose a general resource cap.
