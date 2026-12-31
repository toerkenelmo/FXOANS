# FX OANS

Airport moving map (OANS) for the navigation displays of Airbus aircraft in Microsoft Flight
Simulator, with its own map server. No Navigraph subscription needed.

*Deutsche Anleitung weiter unten.*

| A320 (NAV) | A380 (PLAN) |
|---|---|
| ![FX OANS in NAV at Frankfurt](docs/images/a320-nav-eddf.png) | ![FX OANS in PLAN at Munich](docs/images/a380-plan-eddm.png) |

*Rendered outside the simulator, with real airport data.*

## What it does

- Every taxiway named along its own line, as OpenStreetMap has it today
- **Blue and orange taxi lines** in their colours, where OpenStreetMap has them (Munich, Frankfurt, ...)
- Shows where you are: `TWY W1 BLUE`, `RWY 08L/26R`
- Runways, holding positions, stands and terminals; ranges 5, 2, 1, 0.5 and 0.2 NM in ARC, NAV and PLAN
- Finds the simulators of Steam and of the Xbox app by itself

## Aircraft

| Aircraft | Map | Shown when |
|---|---|---|
| iniBuilds A350 V2 | FX OANS | ND range on ZOOM |
| iniBuilds A350 V1 (MSFS 2020) | FX OANS | ND range on ZOOM |
| iniBuilds A380 | FX OANS | ND range on ZOOM |
| Fenix A320 | FX OANS | ND range turned past 10 NM, or ARPT while taxiing |
| Headwind A330 | FlyByWire's OANS | ND range turned past 10 NM |
| Synaptic A220 | own moving map | on the ground |
| FlyByWire A380X | the aircraft's own, served by FX OANS | needs administrator rights |

To pick a **BTV** exit (A350/A380), hand the ND back to the aircraft's own OANS: bind a button to the
local variable `L:FX_OANS_HIDE` (both NDs) or `L:FX_OANS_HIDE_CAPT` / `L:FX_OANS_HIDE_FO` (one ND) with
MobiFlight, FSUIPC or a WINWING panel. While it is set, our map hides and the original map, with its BTV
selection, is shown; clear it to bring our map back.

**State:** the Fenix A320 map is confirmed in the simulator. The A350 V2 and A380 maps are tested on
copies of the aircraft's files and in a browser, not yet in the simulator, and on the A350 the place of
the map on the display is estimated. The A350 V1 (MSFS 2020) support is built but completely untested.

## Install

1. Close Microsoft Flight Simulator and run `FX-OANS-Setup-<version>.exe`.
2. Switch your aircraft on under **Aircraft**.
3. Keep FX OANS running while you fly.

It installs into `%LOCALAPPDATA%\Programs\FXOANS` and needs no administrator rights. The setup is not
signed, so Windows may warn about it. An update of an aircraft takes the map out; FX OANS puts it back
the next time it starts. If you upgrade from an older build that installed under a different folder
(for example `AMDB Bridge`), uninstall that first so the new one lands in the FXOANS folder.

## Updates

FX OANS updates itself. While it runs and no simulator does, it asks GitHub for a newer release of this
repository every six hours, checks the setup against the SHA-256 GitHub gives for it, installs it without
a window and opens again. Aircraft you switched off stay off. **Settings** has a switch for it.

## Installation (Deutsch)

1. Microsoft Flight Simulator schließen und `FX-OANS-Setup-<Version>.exe` starten.
2. Unter **Flugzeuge** die eigenen Flugzeuge einschalten.
3. FX OANS beim Fliegen laufen lassen.

Im A350 und A380 erscheint die Karte mit dem ND-Bereich auf **ZOOM**, im Fenix A320 beim Drehen
über 10 NM hinaus oder am Boden mit **ARPT**. Das Setup ist nicht signiert, Windows kann deshalb warnen.

Neue Versionen installiert FX OANS von selbst, sobald kein Simulator läuft. Abschalten lässt sich das
unter **Einstellungen**.

## Build

Needs Rust (MSVC toolchain) and [Inno Setup 6](https://jrsoftware.org/isinfo.php).

```powershell
powershell -ExecutionPolicy Bypass -File build.ps1
```

| Folder | |
|---|---|
| `src/bin/fx-oans` | the program and its window |
| `src/bridge` | the map server and what is added to the aircraft |
| `packages/msfs-a350-oans` | the map for the A350 and A380 |
| `packages/msfs-a320-oans` | the same map for the Fenix A320 |
| `installer` | the setup |

## Credits and licences

FX OANS is a project of its own, under the [MIT licence](LICENSE). It contains code by Vihaan2012-cmyk and
loads airports built by [Free Airport Mapping DB](https://github.com/Vihaan2012-cmyk/Free-Airport-Mapping-DB);
it is not affiliated with that project.

- `packages/msfs-a330-oans`, `packages/msfs-amdb-oans-toolbar` and `tools/fenix-oans` contain FlyByWire
  Simulations' A380X OANS, under the GPL 3.0 (licence in each folder).
- Display font: B612, The B612 Project Authors, SIL Open Font License 1.1.
- Map data: © OpenStreetMap contributors (ODbL); X-Plane Scenery Gateway (GPL 2.0); OurAirports and FAA (public domain).

Not made or supported by iniBuilds, Fenix, FlyByWire, Headwind, Synaptic, Airbus or Navigraph.
**Not for real-world navigation.**
