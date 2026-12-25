# Reference

New to the app? Start with the [illustrated guide](https://in4sser.github.io/tactical-board/learn/).

## Projects and boards

A **project** is one `.tboard` file. It holds boards, two teams and training sessions. A **still board** shows one situation. An **animated board** has frames, and the app moves everything from one frame to the next.

The app keeps a recovery copy about every 30 seconds while you have unsaved changes. If it closes unexpectedly, it opens that copy the next time.

## Tools

| Key | Tool | How to use it |
|---|---|---|
| V | Select | Click or drag a box. Hold Shift to add to the selection. |
| P, O | Home player, away player | Click to place. Drag while placing to turn the player. |
| B | Ball | Drop it on a player and that player carries it. |
| I | Equipment | Choose an item, then click the pitch. |
| L, C | Straight arrow, curved arrow | Drag. The line can be solid, dashed, dotted, wavy or double. |
| F | Pen | Draw freely; the line is smoothed. |
| R, E, G | Rectangle, ellipse, free zone | Hold Shift for squares and circles. For a free zone, click each corner and press Enter. |
| K | Connect players | Click players one after another, then press Enter. The line follows them. |
| T | Text | Click, then type on the right. |

## Other shortcuts

On a Mac, use Cmd instead of Ctrl.

| Key | Action |
|---|---|
| Space | Play or pause |
| Page Up, Page Down | Previous or next frame |
| 3 | 2D or 3D |
| F5, Esc | Start or leave presentation |
| Ctrl Z, Ctrl Y | Undo, redo |
| Ctrl D | Duplicate |
| Ctrl A | Select all |
| Arrow keys | Move the selection |
| Delete | Delete |
| Ctrl N, Ctrl O, Ctrl S, Ctrl Shift S | New, open, save, save as |
| Ctrl E | Export |

## 3D

Drag empty ground to turn the view, drag with the right button to slide it, and scroll to zoom. **Camera** has ready-made views. With one player selected you can look through that player's eyes. Player actions, such as a header or a dive, are set for each frame.

## Touch screens

Tap to select or place, and drag with one finger to move or draw. Use two fingers to zoom and slide the board. In 3D, one finger on empty ground turns the view. Steps that use Shift or a right click need a keyboard or mouse.

## Export

| Format | Good for |
|---|---|
| PNG | One picture of a board or frame |
| MP4 | Video of an animated board: wide, square or upright |
| GIF | Short loops for chats. Files grow quickly, so keep the size small. |
| PDF | Boards, a training session, a match sheet or a squad list |

3D exports use the camera you have set on the board. The browser demo cannot make MP4 files.

## Sharing with your staff

There is no online account. In **Library**, add a folder that Google Drive, OneDrive, Dropbox or a network drive keeps in sync. Everyone who adds the same folder sees the same projects.

Two people should not edit the same project at once: whoever saves last wins.

## Updates and privacy

At start, the app asks GitHub for the number of the latest release. If there is a newer one it downloads it, checks its SHA-256 sum and replaces itself; the new version runs after a restart. You can turn this off in **Settings**. Nothing else is sent anywhere.

## Command line

```
tactical-board project.tboard
tactical-board --version
tactical-board --export move.mp4 project.tboard 2
tactical-board --export move.mp4 project.tboard 2 3d plain
```

The format follows the file ending: `.png`, `.gif`, `.mp4` or `.pdf`. The number chooses the board, starting at 1. `3d` uses the tactical camera and `plain` leaves the captions out. A PDF contains all boards.

## File format

A `.tboard` file is JSON text. Positions are in metres from the centre of the pitch, x to the right and y towards the bottom of the board. Angles are in radians. The `format` field is the version of the format: newer apps open older files, and an older app refuses a newer file instead of damaging it.

## Troubleshooting

**The window stays empty or does not open.** The app needs OpenGL 2.1 or later. Update the graphics driver. This can also happen over remote desktop.

**Updates do not install.** Move the app to a folder you may write to, such as your own Documents or Applications folder.

**Linux shows no file dialogs.** Install `xdg-desktop-portal` and the portal for your desktop.

**Something else.** [Open an issue](https://github.com/iN4sser/tactical-board/issues) with your system, the version from **About**, and what you did.
