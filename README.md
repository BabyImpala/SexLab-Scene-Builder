<div align="center">

<img src="crates/scene_builder_app/assets/icons/app-icon-128.png" alt="" width="96">

# SexLab Scene Builder

Create and convert adult animation packs for Skyrim:
[SexLab P+](https://github.com/SLP-Community/SexLabpp) (SLR) and legacy SexLab (SLAL).

[![CI](https://github.com/SLP-Community/SexLab-Scene-Builder/actions/workflows/ci.yml/badge.svg)](https://github.com/SLP-Community/SexLab-Scene-Builder/actions/workflows/ci.yml)

[**Download**](https://github.com/SLP-Community/SexLab-Scene-Builder/releases) ·
[Wiki](https://slp-community.github.io/SexLab-Wiki/slsb/creating-packs-using-slsb/) ·
[Discord](https://discord.gg/JPSHb4ebqj)

</div>

## What you can do

- **Make a pack from scratch:** build scenes as stage graphs with branching paths.
- **Import existing packs:** SLAL (with FNIS lists, SLATE logs and tag repair).
- **Export:** SLR and SLAL (linear scenes only), or both at once.
- **Define each actor:** race, sex, stripping, offsets and more.
- **Set up stages:** a unique Stage ID, navigation text, fixed length and tags.
- **Preview animations:** play a stage's `.hkx` files on a stick-figure skeleton.
- **Generate game files:** FNIS lists and Behavior `.hkx`, with optional animation bundling.
- **Script it:** import and export from the command line.

## Install

Get the latest build for Windows or Linux from
[Releases](https://github.com/SLP-Community/SexLab-Scene-Builder/releases).

On Linux, make the AppImage executable and run it:

```bash
chmod +x scene_builder_app-linux-x86_64.AppImage
./scene_builder_app-linux-x86_64.AppImage
```

## CLI

Convert packs, generate behavior files and convert `.hkx` from the terminal:

```bash
# SLAL folder -> ready-to-install SLR packs (one folder per pack)
scene_builder_cli convert ./packs -o ./out
```

All commands and options are documented in the [CLI README](crates/scene_builder_cli/README.md),
or run `scene_builder_cli --help`.

## Build from source

Needs Rust **1.95+**, plus:

- **Windows:** the Visual Studio Build Tools with "Desktop development with C++".
- **Linux:** the packages for your distro.

```bash
# Arch / CachyOS
sudo pacman -S --needed base-devel gtk3 libxcb libxkbcommon glib2

# Debian / Ubuntu
sudo apt-get install libgtk-3-dev libxcb-render0-dev libxcb-shape0-dev \
  libxcb-xfixes0-dev libxkbcommon-dev libglib2.0-dev pkg-config
```

### Run

```bash
cargo run -p scene_builder_app
```

### Package a release

Files end up in `target/dist/`.

```bash
# Linux: AppImage and CLI
./build-release.sh

# Windows: run this, or double-click it (needs Git for Windows)
build-release.bat
```

### Build Windows executable on Linux

Install the Rust target and MinGW-w64 once:

```bash
rustup target add x86_64-pc-windows-gnu

# Arch / CachyOS
sudo pacman -S mingw-w64-gcc

# Debian / Ubuntu
sudo apt-get install mingw-w64
```

Then build both Linux and Windows files:

```bash
./build-release.sh --windows
```

## Note: SLR export's hashes

SexLab P+ remembers each player's in-game edits to a pack (such as annotations and offsets) using the pack,
scene and stage hashes. Converting a pack again can change these hashes, so the hashes must be kept stable.

**For pack authors:** Import the pack once and save the SLSB project. Afterwards, open the saved `.slsb.json`,
make changes there and re-export. The existing hashes are kept, so no option is needed.

**Converting from SLAL:** Enable predictable hashes for every conversion: pass `--predictable-hashes` to the CLI,
or turn on "Predictable hashes" in the app's import preferences. The ids are then derived as follows: Pack hash
(from AnimDir name), Scene hash (from pack hash + scene name), and Stage hash (from Scene hash + stage ID).
Names and IDs are compared without case or surrounding whitespace. Changing the input produces a new id.

## Project layout

| Crate | Role |
|-------|------|
| [`scene_builder_app`](crates/scene_builder_app/README.md) | Desktop UI (egui) |
| [`scene_builder_cli`](crates/scene_builder_cli/README.md) | Command line |
| `scene_builder_core` | Package model, import/export, behavior generation |

[Behavior generation spec](docs/behavior-gen-interop.md) ·
[Third-party notes](docs/third-party/serde-hkx.md)

## License

[Apache-2.0](LICENSE)
