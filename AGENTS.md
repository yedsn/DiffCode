# Repository Guidelines

## Project Structure

- The native macOS app is a Swift package. `Sources/Dif/Core` contains Git and diff logic, `Sources/Dif/App` holds application state and actions, and `Sources/Dif/UI` contains SwiftUI views. `Sources/Editions` provides the direct-download and Mac App Store entry points.
- The Rust workspace in `windows/` builds the Windows and Linux clients. Its crates separate shared logic (`core`), shared UI (`ui`), and platform integration (`app`). Check the target platform before editing desktop features.
- XCTest suites live in `Tests/DifTests`. Shared fixtures live under `Tests/`. Theme assets are in `themes/`, documentation in `docs/`, and packaging scripts in `Scripts/` and `release/`.

## Build, Run, and Check

- On macOS 14 or later, run `swift run Dif` from the root to launch a debug build. `Scripts/build-app.sh` packages `dist/DiffCode.app`. Add `--install` to replace `/Applications/DiffCode.app` and link the `dif` command. Relaunch DiffCode to load the installed build.
- From `windows/`, use `cargo build --release -p diffcode --locked` to build the Rust client. On Linux, install the GTK 3 development dependencies listed in [windows/PORTING.md](windows/PORTING.md).

## Coding Style

Use four spaces and follow nearby formatting. Use `UpperCamelCase` for types, `lowerCamelCase` for Swift methods and properties, and `snake_case` for Rust functions and modules. Keep builds warning-free. Linux CI runs `cargo clippy --workspace --all-targets --locked -- -D warnings` from `windows/`. Localize interface text in English and Simplified Chinese with Swift `L` or Rust `l` and `lf!`. Keep refresh and diff operations read-only.

## Testing

Run `swift test` for macOS and `cargo test --workspace --locked` from `windows/` for Rust. Add a behavior test for each fix or feature. Use descriptive XCTest names such as `testACollapsedProjectHidesWhatIsInside` and Rust `#[test]` functions named for the behavior. Exercise Git operations with disposable repositories.

## Commits and Pull Requests

Use short, change-specific subjects. History includes plain descriptions and `feat:` prefixes. Open an issue before work larger than a small fix. Keep each PR focused, link related issues, describe the user-visible change, and include screenshots for UI changes. Report before-and-after memory measurements when adding views, caches, or background tasks. Complete the PR checklist and accept the contributor agreement in [CONTRIBUTING.md](CONTRIBUTING.md).
