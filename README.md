# Baladeur (fili-music)

<p align="center"><img src="docs/screenshot.png" alt="Baladeur: the tracks of the library and the queue" width="820"></p>

The music player of Filigrane: a Qt Quick window on [tornade-core](https://github.com/tornade-player/tornade-core) (MIT), a
port of the TornadeUI-macOS interface. The core runs inside the app (a cxx-qt plugin): no daemon.

## Features

- **Library**: tracks, albums, artists, genres, playlists, search and filters; scanner with progress; fetch artwork; back and
  forward.
- **Playlists**: new, import, export, save the queue as a playlist.
- **Queue**: drag to reorder, drag albums and tracks onto it, play the whole library shuffled or in order, add random tracks,
  keep the queue going, clear.
- **Player**: play, pause, previous, next, seek and 10 s steps, shuffle, repeat, volume dial that doubles as a visualiser (the
  lit ticks follow the sound).
- **Tag editor** for a track, an album or several tracks (MusicBrainz lookup, artwork, written to the files).
- **Opens audio files** (`fili-music FILE…`, from Casier or the browser): they replace the queue and play; unknown ones are
  imported first; a second launch hands them to the open window.
- **Share** the selected or current tracks (Facteur, Conversations, Bluetooth, LocalSend).
- **In the background**: lives on when its window is closed while a queue is loaded; the `baladeur` module of the fili-bar
  shows "Artist - Title" with a panel holding the player and the queue. Quit (Ctrl+Q) really exits.
- **MPRIS** (`org.mpris.MediaPlayer2.fili_music`): media keys, `playerctl`.
- Album view that adapts to a narrow window; sidebar folding to a rail (Ctrl+B).

Library database: `~/.config/tornade/library.db` (shared with other Tornade frontends).

## On the Filigrane desktop

- The whole menu of the window, shortcuts included, in the global menu of the fili-bar.
- **`ctl`**: `fili-music ctl …` drives the open window with named commands, listed in `shell/ctl/` (`fili-api show fili-music`) and
  checked against the code by the CI. Scripts and the assistant call a command by its name instead of reading screenshots or
  simulating keystrokes: faster, more reliable, and far fewer tokens.
- **Lia** (optional): the button of the header, "Ask Lia…" in the menu or Mod+Ctrl+Y opens a session scoped to this
  application, which already knows its commands.
- Named themes, light, dark and accent followed live; header and status bar can be hidden; window buttons, window actions
  panel and Minimize.
- Debug panel (Ctrl+Shift+L) and log; a real bug becomes an incident (nothing is reported without your agreement).
- About card, French translation, optional settings in `~/.config/filigrane/fili-music.toml`.

## Build

```
QMAKE=/usr/lib/qt6/bin/qmake6 cargo build --release
```

Lives in filigrane-os/fili-music; the Filigrane distribution pins a tag (`apps/fili-music/upstream`). Its bar menu, `baladeur`
bar module, command catalog and brief of Lia live here (`shell/`) and are installed by `make install`.
`tornade-core` comes from the `expose-ffi-rust-api` branch (its FFI entry points made `pub`); move the dependency to `main`
once merged.

## Weight

Measured on the release binary, isolated session, 17 tracks, window open.

| Version | Binary | RAM (resident) | CPU idle | CPU playing |
|---------|--------|----------------|----------|-------------|
| 0.10.0 | 15 MB | 361 MB (window open for 1.5 h, not playing) | 0.5 % | not measured |
| 0.4.0 | | 116 MB | 1.4 % (just opened) | not measured |
| 0.1.0 (unreleased) | 12 MB | 162 MB (118 MB shared Qt libraries) | 0 % | 3.2 % of one core |
| 0.1.0 (tag `baladeur-v0.1.0`) | 12 MB | 135 MB (48 MB shared) playing, 255 MB right after a pause, resident in the bar with the window closed | 0.0-0.5 % | 1.7 % of one core (visualiser included: levels polled every 60 ms) |

## Not done yet

Rating editor (the core has no FFI call to set a rating), ambient album colours, similar artists, file import by drop,
preferences, M3U import.
