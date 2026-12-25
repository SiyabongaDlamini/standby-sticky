<div align="center">
  <img src="assets/icon.png" alt="StandBy Sticky Icon" width="112" height="112" />
  <h1>StandBy Sticky</h1>
  <p><strong>Tactile, always-on-top paper sticky notes for macOS — crafted in 100% pure Rust + native AppKit + SQLite WAL.</strong></p>
  <p>
    <a href="https://github.com/SiyabongaDlamini/standby-sticky/actions/workflows/ci.yml">
      <img src="https://github.com/SiyabongaDlamini/standby-sticky/actions/workflows/ci.yml/badge.svg" alt="macOS Build" />
    </a>
    <img src="https://img.shields.io/badge/Rust-100%25-000000?style=flat&logo=rust&logoColor=white" alt="100% Rust" />
    <img src="https://img.shields.io/badge/macOS-13%2B-000000?style=flat&logo=apple&logoColor=white" alt="macOS 13+" />
    <img src="https://img.shields.io/badge/Binary-~2.3%20MB-C69A34?style=flat" alt="2.3 MB Binary" />
    <img src="https://img.shields.io/badge/Storage-SQLite%20WAL-1C1C1E?style=flat" alt="SQLite WAL" />
    <a href="LICENSE">
      <img src="https://img.shields.io/badge/License-MIT-white?style=flat" alt="MIT License" />
    </a>
  </p>
</div>

<br />

<div align="center">
  <table>
    <tr>
      <td align="center" width="50%">
        <img src="assets/screenshots/note-gold-rest.png" alt="StandBy Sticky Gold At Rest" width="268" />
        <br />
        <sub><strong>Sticky Paper (At Rest)</strong> — Pure StandBy Gold (<code>#C69A34</code>) paper with adhesive band, ruled lines &amp; peeled corner</sub>
      </td>
      <td align="center" width="50%">
        <img src="assets/screenshots/note-gold-hover.png" alt="StandBy Sticky Hover Controls" width="268" />
        <br />
        <sub><strong>On Hover</strong> — Minimalist StandBy capsules, <code>A− / A+</code> text sizing, <code>Aa</code> handwriting &amp; <code>☑</code> checklist toggle</sub>
      </td>
    </tr>
  </table>
</div>

---

## Why StandBy Sticky?

Heavy note apps bury your reminders behind tabs and full-size windows. **StandBy Sticky** is a compact `268 × 268` square physical paper sticky note pinned right on your screen, built directly on Apple's native **AppKit**, **CoreGraphics**, **QuartzCore**, and embedded **SQLite** in **100% pure Rust** (`objc2`):

- **~2.3 MB native macOS binary** — zero Electron, zero WebView, zero JavaScript, near-zero idle CPU.
- **Lives in the Menu Bar, never the Dock** — runs as a native `LSUIElement` accessory (`NSApplicationActivationPolicy::Accessory`) pinned at `NSStatusWindowLevel` across all Spaces and full-screen apps.
- **Physical Paper Craft & Compact Square Form** — defaults to a crisp `268 × 268` square pad (`228 × 228` Compact, `324 × 324` Large, `260 × 44` Mini Pill) with a richer adhesive top strip, resting frosted tape tab, subtle paper grain, ruled lines scaled to your text size, and a clickable peeled bottom-right corner that flips through notes.
- **7 StandBy Paper Colors + Night Mode** — starts in exact **StandBy Gold (`#C69A34`)** and cycles smoothly through Gold, Warm Ivory, Tangerine, Sky Blue, Sage Mint, Soft Lilac, and Blush Rose, plus low-light crimson **Night Mode** (`☾`) and **Ghost Read-Through** (`◐` / `⌘⇧G`).
- **6 Native macOS Handwriting Styles + Adjustable Text Size** — choose from `Noteworthy`, `Bradley Hand`, `Marker Felt`, `Chalkboard SE`, `Snell Roundhand`, and `SF Pro Rounded`. Pasting (`⌘V`) strips messy rich formatting automatically so every pasted snippet renders cleanly in your handwriting, scalable from `10pt` to `26pt` (`A− / A+` or `⌘−` / `⌘+` / `⌘0`).
- **Smart Auto-Lists & Interactive Checkboxes** — type `1. ` or `- ` and press Enter for automatic `2. `, `3. `, `- ` continuation; type `[] ` or press `⌘L` / click `☑` to add checkboxes, and click any `☐` / `☑` right on the note to tick off items with strikethrough styling.
- **Crash-Safe Embedded SQLite WAL Storage** — `WAL` mode with `synchronous = FULL` at `~/Library/Application Support/StandBySticky/notes.db` keeps all notes, checklists, paper colors, handwriting preferences, text size, and window position safe across shutdowns and power loss.

---

## Feature Showcase

### 6 Handwriting Styles, Adjustable Text Size & 7 Paper Pads
Switch handwriting styles anytime (`Aa`, `F`, or Menu Bar → `Handwriting Style`) and scale font size smoothly (`A− / A+`, `⌘+ / ⌘−`) while ruled stationery lines stay aligned automatically.

<table>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/note-mint-bradley.png" alt="Sage Mint Paper with Bradley Hand" width="268" />
      <br />
      <sub><strong>Sage Mint + Bradley Hand (17pt)</strong> — Casual ballpoint handwriting with hover controls</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/note-sky-marker.png" alt="Sky Blue Paper with Marker Felt" width="268" />
      <br />
      <sub><strong>Sky Blue + Marker Felt (At Rest)</strong> — Distraction-free pinned paper with chrome hidden</sub>
    </td>
  </tr>
</table>

### Sticky Notes Stack, Night Mode & Ghost Read-Through
Browse all your color-coded sticky notes in **Stack**, switch to low-light crimson **Night Mode** (`☾`), or drop opacity into click-through **Ghost Mode** (`⌘⇧G`) so you can read documents right behind your note.

<table>
  <tr>
    <td align="center" width="33%">
      <img src="assets/screenshots/stack-view.png" alt="Sticky Notes Stack View" width="220" />
      <br />
      <sub><strong>Sticky Stack</strong> — Color-coded mini paper cards</sub>
    </td>
    <td align="center" width="33%">
      <img src="assets/screenshots/note-night.png" alt="StandBy Night Mode" width="220" />
      <br />
      <sub><strong>Night Mode</strong> — Low-light crimson StandBy paper</sub>
    </td>
    <td align="center" width="33%">
      <img src="assets/screenshots/note-ghost.png" alt="Ghost Click-Through Mode" width="220" />
      <br />
      <sub><strong>Ghost Mode</strong> — Click-through read-behind paper</sub>
    </td>
  </tr>
</table>

### Floating Mini Pill Mode
Collapse your sticky note into a `260 × 44` floating paper strip (`⌘⇧K` or click the pill icon) showing your color dot, first line in handwriting, quick new note (`+`), Ghost toggle, and expand (`⤢`).

<div align="center">
  <img src="assets/screenshots/mini-pill.png" alt="Floating Mini Pill Mode" width="260" />
  <br />
  <sub><strong>Mini Pill</strong> — Compact <code>260 × 44</code> floating sticky strip</sub>
</div>

---

## Quick Start

### Prerequisites
- macOS 13.0 or later (Apple Silicon or Intel)
- [Rust toolchain](https://rustup.rs/) (`rustc` / `cargo`)

### Run from Source
```bash
git clone https://github.com/SiyabongaDlamini/standby-sticky.git
cd standby-sticky
cargo run --release
```

### Build the macOS `.app` Bundle & `.dmg` Installer
```bash
chmod +x scripts/package-dmg.sh
./scripts/package-dmg.sh
```
This builds the release binary, generates `AppIcon.icns`, bundles `dist/StandBySticky.app`, and creates `dist/StandBySticky-0.1.0.dmg` ready to drag into `/Applications`.

---

## Controls & Shortcuts

| Action | Gesture / Shortcut |
| --- | --- |
| Move anywhere on screen | Click and drag the top adhesive strip or margins |
| Write, Copy & Paste (plain-text handwriting) | Click paper to type · `⌘C`, `⌘V`, `⌘X`, `⌘A`, `⌘Z` / `⌘⇧Z` |
| Auto-continue lists | Type `1. `, `1) `, `- `, or `[] ` and press `Enter` |
| Toggle checklist checkboxes | Click `☑` in bottom hover bar, press `⌘L`, or click any `☐`/`☑` directly |
| Adjust text size (`10pt–26pt`) | Click `A−` / `A+` in bottom hover bar, or press `⌘−` / `⌘+` / `⌘0` |
| Cycle handwriting style (6 native styles) | Click `Aa` in hover bar, press `F` (when not editing), or Menu Bar |
| Cycle paper color (starts at `#C69A34` Gold) | Click color dot `●` or press `C` |
| Flip next / previous sticky note | Left-click / right-click the peeled bottom-right corner, or `←` / `→` |
| Switch `Note` / `Stack` view | Click `Stack` in top-left capsule or horizontal scroll |
| New sticky note | Global `⌘⇧N`, click `+`, or press `N` |
| Toggle Mini Pill / Expanded Square | Global `⌘⇧K`, click pill icon, or press `P` |
| Toggle Click-Through Ghost Mode | Global `⌘⇧G`, right-click `◐`, or Menu Bar |
| Cycle paper opacity | Left-click `◐` or press `T` |
| Toggle Night Mode (crimson tint) | Click `☾` or press `M` |
| Resize square (`Compact` / `Standard` / `Large`) | Click `⤢` or press `1` / `2` / `3` (`0` for Mini Pill) |
| Toggle Apple sounds & haptics | Click speaker icon or press `S` |
| Hide to `Sticky` Menu Bar item | Click `×`, press `H`, or press `Esc` twice |

All notes, checklists, paper colors, handwriting preferences, text sizes, and window coordinates persist locally in `~/Library/Application Support/StandBySticky/notes.db`.

---

## Project Architecture

```text
standby-sticky/
├── src/
│   ├── main.rs        # Entry point and CLI helpers (--render-previews, --render-icon)
│   ├── window.rs      # Always-on-top NSPanel, embedded NSTextView, Menu Bar & global hotkeys
│   ├── render.rs      # Paper surface, adhesive strip, ruled lines, peel curl, Stack & Mini Pill
│   ├── lists.rs       # Smart auto-lists (1. -> 2., - -> -) & clickable checkbox toggling
│   ├── state.rs       # App state, 7 paper colors, 6 handwriting styles, text size & hit-testing
│   ├── db.rs          # Embedded SQLite (WAL + FULL sync) local notes & settings persistence
│   ├── theme.rs       # StandBy Gold (#C69A34) paper palettes, Night Mode & native macOS fonts
│   └── icons.rs       # Pure CoreGraphics vector icons & sticky-note peel silhouette paths
├── scripts/
│   └── package-dmg.sh # Reproducible .app and .dmg packaging script
├── assets/
│   ├── Info.plist     # macOS LSUIElement accessory bundle metadata
│   ├── icon.png       # 1024x1024 rendered StandBy Sticky icon
│   └── screenshots/   # 2x Retina feature showcase
├── .github/workflows/
│   └── ci.yml         # macOS Rust CI build & test
├── .gitattributes     # Clean 100% Rust Linguist classification
├── CONTRIBUTING.md
└── LICENSE            # MIT
```

---

## Keywords

`macos` `rust` `appkit` `objc2` `sticky-notes` `floating-window` `always-on-top` `menu-bar-app` `sqlite` `wal` `handwriting` `checklist` `standby` `productivity` `native-macos` `lsuielement`

---

## Contributing & License

Forks, issues, and pull requests are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md) to get started.

Released under the [MIT License](LICENSE).
