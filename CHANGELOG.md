# Changelog

## 0.11.1

- Menus: one taller than the window scrolls, a submenu without room beside its menu takes its place with a row to go back,
  and the arrow keys skip separators and unavailable entries in submenus too (fili-ui kit v0.46.0).

## 0.11.0

- Themes may bring ornaments ([decor] of the theme file, see the noel theme): snow, a frame and figures around the window, in the sidebar, on dialogs and buttons. A window that is already open takes them, and gives them back, when the theme changes. Nothing changes under a theme without them (fili-ui kit v0.43.1).
- Menus open at the pointer when the theme insets the content of the window.
- Its views can be opened by Disposition (`views` in the ctl catalog).

## 0.10.0

- Network folders: Baladeur connects the NAS share of the library itself (at launch, before playing, before a scan) instead of waiting for Casier to mount it. It uses `gio mount` and the password kept in the keyring (the same entry as Casier's), asks for it in a dialog when there is none, shows "Connecting to…" in the footer and a failure with Retry. Network folders are remembered by their `smb://` address, not by the gvfs folder that only exists while they are mounted.

## 0.9.3

- Fixed: media keys, `playerctl` and the bar module found no player when Baladeur had lost its MPRIS bus name (another instance took it and left); the name is now claimed again every few seconds.

## 0.9.2

- Fixed: the line under the name ran out of the About card; it now wraps.
- fili-ui kit 0.35.1.

## 0.9.1

- When the sound server restarted while nothing played, a dead output kept a whole core busy; it is now harmless and reopens at the next playback.

## 0.9.0

- Opens audio files: `fili-music FILE…` (and the desktop file, so Casier and the browser) puts them in place of the queue and plays the first one; a second launch hands them to the open window (`ctl action open PATHS_JSON`)
- A file the library already has keeps its track; the others are imported first

## 0.8.0

- Share…: send the selected tracks, or the current one, to an application (Facteur, Conversations), by Bluetooth or LocalSend.

## 0.7.0

- A Minimize button in the header (fili-ui 0.24.0): the window is put aside in the taskbar and comes back to its place (`fili-window`).

## v0.6.1 (2026-12-04)

- Theme: fili-ui 0.20.0 (the theme's colours by name, secondary and info roles).

## v0.6.0 (2026-12-03)

- The sidebar is the kit's and folds to a rail: button at the start of the header, Ctrl+B, and by itself below 900 px.
- The header, About card, progress and seek bars, filters and path fields are the kit's; filters have no frame.
- Fixed: the buttons of a playlist's header covered its track count; Escape in the search.
- The theme is read by the kit's shared reader: named themes now reach Baladeur.
- fili-ui kit v0.17.0.

## v0.5.0

- fili-ui kit v0.9.1 (night ink look): back / forward as the kit's two frameless arrows; the kit's search field; sidebar headings in tracked small capitals with the fold arrow on the right; selected rows and tracks on the neutral selection wash (the playing track keeps the accent); lighter dividers.

## v0.4.0 (2026-11-26)

- The Window button of the header is the kit's (`fili-ui` v0.7.1): a click maximizes the column (niri's Mod+F) or gives it back its
  width, and its picture shows which; resting the pointer on it for a second opens the window panel, a right click opens it at once.
- A clearer selection from the kit: the current tab, the selected sidebar row and selected text are a translucent wash of the accent
  instead of grey steps; the kit's dialogs have a × at the top right.

## v0.3.1 (2026-11-23)

- The interface controls come from the shared kit `fili-ui` (v0.3.0) instead of local copies: theme, focus ring, kinetic scroll, window glyph, buttons, menu, window panel, debug panel, Lia button, dialogs (new playlist, rename, import, export, welcome) and the filter field.
- The list and queue filters are the kit's text field (boxed, with a clear button); the new-playlist prompt no longer pre-selects the existing text.
- `scripts/check-i18n.py` (run by `make test`) checks the French catalog against the texts of the code and of the kit.

## v0.3.0 (2026-11-22)

- The assistant is now named Lia: the header button and the menu entry say "Ask Lia", and the hidden brief is `shell/lia/<app_id>.md` (the older `rob/` is still read).
- A catalog of the commands of the window (`shell/ctl/<app_id>.json`, `fili-api show`) that follows the shared format; the assistant is driven by `fili-ai` as one client of the Filigrane contracts.

## v0.2.0 (2026-11-19)

- Everything Baladeur brings to the desktop now lives in this repository and is installed with it (`make install`): the launcher (`data/fili-music.desktop`), the icon, and what the Filigrane shell reads, in `shell/`, instead of being kept in the distribution's repository: the `baladeur` module of the fili-bar (`shell/fili-bar/baladeur/`, with its French translations), the fallback menu of the bar (`shell/appmenu/fili-music.json`) and the brief of Rob for this application (`shell/rob/fili-music.md`). The package puts it in `/usr/share/filigrane/shell/`, `fili-bar link-system` (run at login) links it into the bar and the menus; a module, menu or brief of your own with the same name wins.
- `scripts/check-shell-menu.py` (run by the CI) checks that the bar menu agrees with the actions and shortcuts of the window.

## v0.1.1 (2026-11-19)

- Header: an Ask Rob button (left of the window button) shows Rob's small floating field for Baladeur (`fili-chat here`).
- Search view: no more binding loop on the height of its text.

## v0.1.0 (2026-11-18)

First version in its own repository (it lived in `apps/fili-music` of filigrane-os/filigrane until then).

- Library, queue, tag editor, MPRIS, volume dial, menu for the fili-bar driven by `fili-music ctl`.
- Lives on when its window is closed (queue loaded or music playing); Quit (Ctrl+Q) really exits. The `baladeur`
  module of the fili-bar (in filigrane-os/filigrane) shows "Artist - Title" and a panel with the player and the queue.
- The volume dial is a visualiser: the lit ticks vary in accent intensity with the sound.
- The album view adapts to a narrow window.
