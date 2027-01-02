# Changelog

## FX OANS 0.0.11 (2027-01-02)

- Fixes an error when the program closes while serving a map. Shutting down held an internal
  lock across stopping the map server and could let a timer or notice fire into the closing
  window — logged as "RefCell already borrowed" / "Parent of handler … unbound" — so the program
  did not close cleanly. It now removes its event handler first and releases the lock before
  stopping the server.

## FX OANS 0.0.10 (2027-01-02)

- A350 and A380: the airport map now appears in PLAN mode and takes the place of the aircraft's
  own OANS there — the one that asks for a Navigraph subscription. Earlier versions tied the map
  to ND range "ZOOM" detents that this aircraft's ND does not have, so the map never appeared and
  the aircraft's "ARPT NAV NOT AVAIL (NAVIGRAPH)" page showed instead. Select PLAN on the ND; the
  range knob sets the zoom.

## FX OANS 0.0.9 (2027-01-01)

- A350 and A380: the airport map now covers the aircraft's own ND completely, so the aircraft's
  own OANS — which asks for a Navigraph subscription the FX OANS map does not need — no longer
  shows through. Groundspeed, TAS and wind are drawn on the map instead of left to the ND beneath.
- The self-update no longer briefly relaunches the program to close it: the installer signals the
  running copy to quit directly, so it never locks the file it is about to replace.

## FX OANS 0.0.8 (2027-01-01)

- The self-update installs reliably. FX OANS now steps aside the moment the new setup starts, so
  the running file is no longer locked; before this an update could roll back with a "file in use"
  error and leave the old version in place.

## FX OANS 0.0.7 (2027-01-01)

- Fenix A320: the airport map follows the range knob only. It appears when you select a ZOOM
  position and hides when you turn the knob back to off, on the ground or in the air, like the
  real airport map and like the A350/A380. It is no longer forced on while on the ground.

## FX OANS 0.0.6 (2027-01-01)

- Fixes a crash (Windows exception 0xc0000409) that could close the program, for example after
  tabbing away from it: errors in the window and map-view callbacks are now caught and written to
  `bridge.log` instead of taking the whole program down.

## FX OANS 0.0.5 (2026-12-31)

- New program icon.
- Installs into `%LOCALAPPDATA%\Programs\FXOANS` (no administrator rights). Our own map code
  (the JavaScript in the program folder) is shipped obfuscated.
- iniBuilds A350 V1 for MSFS 2020 added. Untested against a real install: where its cockpit is
  laid out differently, nothing is changed.
- A350 and A380: a button hides our map so the aircraft's own OANS, and picking a BTV exit on it,
  is available again. Bind `L:FX_OANS_HIDE` (both NDs) or `L:FX_OANS_HIDE_CAPT` / `_FO` (one ND).
- Gate and stand numbers appear at more ranges, for example at Frankfurt.
- Fenix A320: the map is on automatically on the ground and can no longer be switched off; the
  range knob still sets the zoom, and it turns off for take-off.
- X-Plane 12 is no longer offered.

## FX OANS 0.0.4 (2026-12-31)

- FX OANS updates itself from GitHub, without asking, while no simulator is running. Aircraft that
  were switched off stay off. There is a switch under Settings.
- The flight planning page is gone, and with it the command line tools in the program folder.
- The program, its reports and the X-Plane menu entry carry the name FX OANS throughout.

## FX OANS 0.0.3 (2026-12-31)

- Aprons and stands are in the same grey as the taxiways, without patches and edges, for example
  at Frankfurt Terminal 3. Narrow gaps between aprons and piers are closed.
- Holding positions mapped both as a line and as a point are drawn once, for example at Los Angeles.

## FX OANS 0.0.2 (2026-12-31)

- The compass rose and range rings are gone; the range is written at the lower left.
- GS, TAS and wind are the aircraft's own again, through a corner the map leaves open.

## FX OANS 0.0.1 (2026-12-31)

First version. It was out for a few hours as 1.0.0 and 1.0.1; the
number now says how early it is.

- An airport map of its own for the iniBuilds A350 V2 and A380 and the Fenix A320. On the Fenix
  it replaces the FlyByWire OANS, and with it brake to vacate, the map data panel and flags.
- Taxiways, their names, stands, holding positions, aprons and terminals are taken from
  OpenStreetMap as it is today, over the airport built ahead of time. Until now Munich and
  Frankfurt showed names that are no longer in use, and Munich lacked N2 to N5.
- Blue and orange taxi lines in their colours.
- Fenix A320: the ARPT button shows the map while taxiing, at 0.5 NM.
- A new window, dark, in English and German, with a log the displays report to.
- Finds Steam and Xbox app simulators, and aircraft in `Community2024`.
- The setup closes a running FX OANS by itself.
- Approach charts and the tablet charts are gone.
