# SexLab Scene Builder (desktop app)

Build and convert adult animation scene packs for Skyrim. A project can be imported from SLAL or
OStim, edited as a scene graph, and exported to SLR (SexLab P+), SLAL or OStim.

```bash
cargo run -p scene_builder_app
```

## Workflow

1. **Start**: create a project, open a `.slsb.json`, or use **Import > SLAL / OStim**.
2. **Edit**: arrange stages in the graph and double-click one to edit it.
3. **Export**: pick **SLR**, **SLAL**, **OStim** or **All** from the **Export** menu.

**Import > Enrich FNIS** reads FNIS lists into the
loaded project.

## Main window

| Area | Contents |
|------|----------|
| Left | Pack info and scene list |
| Center | Scene graph |
| Right | Scene tags and furniture |
| Bottom | Scene positions |

## Scene graph

| Action | Mouse |
|--------|-------|
| Pan | Drag empty space, or middle-drag |
| Zoom | Scroll |
| Move a stage | Drag its card |
| Link stages | Drag from a card's border to another card |
| Re-route a link | Drag its arrowhead |
| Insert a stage | `+` on a link |
| Edit a stage | Double-click |
| More actions | Right-click a stage or link |

## Stage editor

The editor opens in its own window. Press **Update** to apply your changes.

### Required Fields

| Field | Used by | Notes |
|-------|---------|-------|
| Stage ID | OStim, SLAL, FNIS | Unique across the project. OStim node id; SLAL / FNIS event ids add `_A1`, `_A2`... per position. Blank lets export assign one |
| Navigation Text | SLR, OStim | What the player reads when choosing a branch. Required on branch targets |
| Fixed Length | SLR, SLAL, OStim | Seconds; off means the stage loops |
| Stage Tags | SLR, SLAL, OStim | Tags for this stage |
| Positions | All | Behavior file (`.hkx`), sex and other per-actor data |

SLR identifies stages by an internal id and animations by their `.hkx` names, not by Stage ID.

SLAL and OStim import fill in Stage ID. A repeated id gets `_2`, `_3` and so on.

### Extra Fields

Optional settings, collapsed by default: SLAL sound, Add Cum, SOS angle and mouth / voice flags;
OStim speeds, fade, furniture scaling, expressions and other per-position keys. Hover a field to
see what it does.

The HKX preview needs an XPMSSE `skeleton.hkx` or `skeleton_female.hkx`.

## Shortcuts

| Action | Keys |
|--------|------|
| New | `Ctrl+N` |
| Open | `Ctrl+O` |
| Save | `Ctrl+S` |

## Settings and logs

Settings and `scene_builder.log` are kept in the `SexLabSceneBuilder` local data folder. On
Windows, `--console` (`-c`) also shows the log in a console.

## See also

- [Command-line tool](../scene_builder_cli/README.md)
- [OStim packs](../scene_builder_core/OSTIM.md)
