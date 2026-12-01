# SexLab Scene Builder

Desktop tool for authoring SexLab animation packs (`.slsb.json`) and exporting the SLSB, SLAL and
FNIS layouts used by [SexLab P+](https://github.com/SLP-Community/SexLabpp).

Requires Rust **1.95+**.

## Run the app

```bash
cargo run -p scene_builder_app
```

Logs are always written to `scene_builder.log` in the app's local data folder (`SexLabSceneBuilder`);
pass `--console` (or `-c`) on Windows to also see them in a console window.
See [`crates/scene_builder_app/README.md`](crates/scene_builder_app/README.md) for a tour of the UI.

## CLI

```bash
cargo run -p scene_builder_cli -- <command>
```

| Command | What it does |
|---------|--------------|
| `convert -i <pack.json> -o <dir>` | Convert a classic SLAL JSON pack to an SLSB project |
| `build -i <project.slsb.json> -o <dir>` | Compile a project (add `--slal` to also write SLAL registration; linear scenes only) |
| `export-slal -i <project.slsb.json> -o <dir>` | Export classic SLAL JSON (refuses branching scenes) |
| `generate-behaviors -i <meshes root>` | Generate `FNIS_*_Behavior.hkx` from `FNIS_*_List.txt` files under a folder |

## Crates

| Crate | Role |
|-------|------|
| `scene_builder_app` | Native egui + eframe desktop UI |
| `scene_builder_cli` | `convert` / `build` / `export-slal` / `generate-behaviors` |
| `scene_builder_core` | Shared package IR, import/export, behavior generation |

## Building release artifacts

Run the script on the platform you want to build for (Git Bash on Windows):

```bash
./build-release.sh            # or build-release.bat on Windows
```

It builds the app and CLI in release mode and packages them into `target/dist/`:

| Platform | Files |
|----------|-------|
| Linux | `scene_builder_app-linux-<arch>.AppImage`, `scene_builder_cli-linux-<arch>` |
| Windows | `scene_builder_app-windows-<arch>.exe`, `scene_builder_cli-windows-<arch>.exe` |

Options: `--skip-build` re-packages binaries you already built with `cargo build --release`;
`--target <triple>` cross-builds (this is what CI runs). The AppImage is created with
`appimagetool`, taken from your `PATH` or downloaded once into `target/appimage/`.

## Linux install

GUI builds need GTK 3 and X11/Wayland. Development packages (Debian/Ubuntu):

```bash
sudo apt-get install -y libgtk-3-dev libxcb-render0-dev libxcb-shape0-dev \
  libxcb-xfixes0-dev libxkbcommon-dev libglib2.0-dev pkg-config
```

Download `scene_builder_app-linux-x86_64.AppImage`, make it executable
(`chmod +x`, or "Allow executing as program" in the file properties) and run it.
The icon is built in; start it from a terminal to see log output.

## Documentation

- [Behavior generation interop spec](docs/behavior-gen-interop.md) — clean-room FNIS behavior format
- [Third-party notes](docs/third-party/serde-hkx.md) — serde-hkx license and provenance

## License

Apache-2.0 — see [LICENSE](LICENSE).
