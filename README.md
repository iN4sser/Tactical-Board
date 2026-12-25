# Tactical Board

A free tactics board for coaches. Place your players, animate the move, watch it in 3D and send it as a video. Runs on Windows, macOS and Linux.

**[Website](https://in4sser.github.io/tactical-board/) · [Try it in your browser](https://in4sser.github.io/tactical-board/demo/) · [Download](https://github.com/iN4sser/tactical-board/releases/latest) · [Guide](https://in4sser.github.io/tactical-board/learn/)**

![An animated attack shown in 3D](site/pictures/en-4.webp)

## What it does

- **16 sports**: football, futsal, handball, basketball, volleyball, beach volleyball, rugby, field hockey, ice hockey, floorball, American football, lacrosse, Gaelic football, tennis, padel and badminton. You can also set up a pitch of any size.
- **Animation**: move players frame by frame, bend their runs, pass the ball and add captions.
- **3D**: any board becomes a 3D scene, with ready-made cameras and a view through a player's eyes.
- **Analysis**: draw on match photos, connect a defensive line, add spotlights and trails, and colour the space each player controls.
- **Teams and sessions**: squads, kits, photos, training plans and match sheets.
- **Export**: PNG, GIF, MP4 and PDF.
- **Seven languages**: English, العربية, Español, Português, Français, Deutsch and Italiano.
- **Private**: no account, ads or tracking. The only thing the app looks up online is whether GitHub has a newer version, and you can turn that off.

| | |
|---|---|
| ![Space control](site/pictures/en-8.webp) | ![Session planner](site/pictures/en-6.webp) |
| ![Drill with zones and arrows](site/pictures/en-2.webp) | ![The app in Arabic](site/pictures/ar-3.webp) |

## Install

Get the file for your system from the [latest release](https://github.com/iN4sser/tactical-board/releases/latest).

| System | File | First start |
|---|---|---|
| Windows 10 or 11, 64-bit | `tactical-board-windows-x64.zip` | Unzip and open `tactical-board.exe`. If a blue warning appears, choose **More info**, then **Run anyway**. |
| macOS 11 or later | `tactical-board-macos-universal.zip` | Unzip and move the app to Applications. After the first try, open **System Settings > Privacy & Security** and choose **Open Anyway**. |
| Linux, 64-bit | `tactical-board-linux-x64.tar.gz` | Unpack and run `tactical-board`. |

The macOS version has not been tried on a real Mac yet. Please [report](https://github.com/iN4sser/tactical-board/issues) any problem.

The warnings appear because the app is not signed with a paid certificate. `SHA256SUMS` in each release lets you check your download.

The app updates itself when a new release appears here. It needs to be in a folder you may write to; otherwise it shows you a download link.

## Documentation

- [Illustrated guide](https://in4sser.github.io/tactical-board/learn/): eight lessons, in all seven languages. The same lessons are inside the app, under **Learn**.
- [Reference](docs/reference.md): every tool, shortcuts, sharing, command line, file format and troubleshooting
- [How the code is organised](docs/architecture.md)
- [Making a release](docs/releasing.md)
- [Contributing](CONTRIBUTING.md), including how to fix or add a translation

## Build it yourself

Install [Rust](https://rustup.rs), then:

```
git clone https://github.com/iN4sser/tactical-board
cd tactical-board
cargo run --release
```

## Licence

[MIT](LICENSE). Fonts and libraries are listed in [THIRD-PARTY.md](THIRD-PARTY.md). Tactical Board is an independent project and is not connected with any other tactics software.
