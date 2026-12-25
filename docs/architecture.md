# How the code is organised

```
crates/core   the engine: no window, no network, no files
crates/app    the window (egui), files, export jobs and updates
locales       all interface text, one row per key
site          the website; the guide is built from the app's own lessons
packaging     scripts that build and check the downloads
```

## One drawing, many outputs

`core::scene` turns a board into a flat list of simple shapes (`Prim`: polygons, lines, text, pictures). The window, PNG, GIF, MP4 and PDF all paint that same list, so an export looks like the screen. 3D is projected to the same list on the processor; there are no shaders or model files.

| Module | Job |
|---|---|
| `sports` | Pitch lines, goals, balls and formations |
| `model` | Projects, boards, frames, objects; reading and writing files |
| `anim` | Where everything is at a moment in time |
| `view`, `scene`, `figure` | Cameras, the shape list, the 3D players |
| `text` | Font shaping and right-to-left text |
| `raster`, `video`, `pdf`, `print` | The outputs and the printed page layouts |
| `release` | Which update may be installed |

## Decisions worth knowing

- **Undo** keeps snapshots of the project. Projects are small, and this cannot miss a change.
- **Arabic input** uses its own text layout in `app::ui`, because egui does not reorder right-to-left text.
- **Updates** are accepted only from this repository's releases, over HTTPS, with a matching SHA-256 sum. The old program is kept until the new one is in place.
- **Clean room**: features were planned from public descriptions of tactics software. No code, artwork or text was taken from another product.

## Checks

```
cargo test --workspace
cargo clippy --workspace --all-targets
cargo run -p tactical-board-core --example gallery -- gallery
```

The interface tests drive the real window code with simulated clicks and typing. The gallery draws every sport to PNG and PDF for checking by eye.

To take a picture of the window without touching it: `tactical-board --shot out.png lang=ar page=sessions`.
