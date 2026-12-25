# STRATE

STRATE is a Rust engine project for generating and transforming 3D worlds. The first demo explores a vertical district using Bevy for rendering and interaction. The core has no dependency on the demo, its setting, or Bevy.

## Explore the Docks

Open [the 3D model](docs/demo/district.html) in a browser from a local checkout. The guided tour runs without a server. The Rust prototype is still at the design stage.

1. Select **Foundry** and compare the four stages from the same angle. Find the original street under the shared wing.
2. Select **Player**, choose **Both Crossings**, and press **Tour**. Follow the alley through the street and into the gallery.
3. Return to **District** and turn on **Route** to see where paths cross at different heights.

## Design and verification

- [ADR-0001 — STRATE architecture](docs/adr/ADR-0001-STRATE.md) defines [eleven architecture principles](docs/adr/ADR-0001-STRATE.md#architecture-principles), the initial package boundaries, and how to measure performance.
- [V4 prototype plan — Docks of the Absent](docs/demo/plan-v4.md) covers routes, camera behavior, building transformations, and acceptance tests.
- [Architecture skill](.claude/skills/strate-architecture/SKILL.md) covers design and review. Invoke `/strate-architecture` in Claude Code.
- [Coding skill](.claude/skills/strate-coding/SKILL.md) applies those principles to Rust and Bevy changes. Invoke `/strate-coding` for implementation, debugging, and tests.

## Contributing

Use English for repository content, including code, comments, documentation, interface text, commit messages, and pull requests.

[Apache License 2.0](LICENSE)
