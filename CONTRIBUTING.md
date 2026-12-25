# Contributing to StandBy Sticky

Thank you for your interest in contributing to **StandBy Sticky**!

## Development Setup

1. Ensure you are running macOS 13.0+ with the Rust toolchain installed (`rustup`).
2. Run unit tests:
   ```bash
   cargo test
   ```
3. Run the app locally:
   ```bash
   cargo run --release
   ```
4. Re-render 2x Retina screenshots and app icon after visual changes:
   ```bash
   ./target/release/standby-sticky --render-previews assets/screenshots
   ./target/release/standby-sticky --render-icon assets/icon.png
   ```

## Guidelines

- Keep the binary 100% pure Rust + native Apple AppKit / CoreGraphics / SQLite with zero WebViews or Electron dependencies.
- Keep idle CPU near zero (only repaint when hover animations, input, or flashes change).
- Add unit tests for list formatting, state transitions, and SQLite persistence changes.
