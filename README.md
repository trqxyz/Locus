<h1 align="center">
  <img width="72" height="72" src="assets/logo-source.png" alt=""><br>
  Locus
</h1>

<p align="center">
  <a href="https://github.com/trqxyz/Locus/actions/workflows/release.yml"><img alt="Build" src="https://github.com/trqxyz/Locus/actions/workflows/release.yml/badge.svg"></a>
  <a href="https://github.com/trqxyz/Locus/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/trqxyz/Locus?color=e4c17d"></a>
  <a href="LICENSE"><img alt="License" src="https://img.shields.io/github/license/trqxyz/Locus?color=e4c17d"></a>
</p>

<p align="center"><a href="README.ru.md">Русская версия</a></p>

Locus is a save editor for Hearts of Iron IV. It opens regular, Ironman and modded saves, shows them with the game's own flags, icons, map and technology tree, and writes your changes back without touching anything else in the file.

The interface is available in English, Russian and Ukrainian. Game names (spirits, technologies, countries) come from the game's own localisation.

## Downloads

### Windows

Get the latest version from the [Releases page](../../releases/latest):

- `Locus_x.y.z_x64-setup.exe`: installer with a Start menu shortcut and uninstaller
- `Locus_x.y.z_x64_en-US.msi`: the same as an MSI package
- `Locus_x.y.z_portable.exe`: a single file you can run from any folder

Locus needs Microsoft WebView2, which ships with Windows 10 and 11. It checks for new versions on start and offers to update in place.

## Features

- [Saves](#saves)
- [Country and politics](#country-and-politics)
- [National spirits](#national-spirits)
- [Divisions](#divisions)
- [Equipment](#equipment)
- [Research](#research)
- [Map and buildings](#map-and-buildings)
- [Ironman and mods](#ironman-and-mods)

### Saves

Every save from your documents folder, with the player's flag for the ideology and cosmetic tag the save uses. Binary, text, Ironman and modded saves all open. Saves can be copied with one click, and the first edit to a file keeps a `.hoi4.bak` next to it.

![Saves](docs/screenshots/saves.png)

### Country and politics

Political power, stability, war support, command power, research slots, army, navy and air experience, fuel, party popularity and the ruling party, for any country in the save.

![Country](docs/screenshots/country.png)

### National spirits

The current spirits of a country and a library of every spirit in the game and in the loaded mods, shown as their in-game pictures. Hover a spirit to see its effects. Filter by buffs, debuffs, the country it belongs to or category, and search by name or effect. Laws replace the active law of the same category.

![National spirits](docs/screenshots/ideas.png)

### Divisions

Divisions grouped by template, with plus and minus buttons. New divisions are copies of the strongest division of that template and appear in the capital, or on the country's own controlled territory when the capital is lost. References to removed divisions are cleaned up across the save.

![Divisions](docs/screenshots/divisions.png)

### Equipment

The stockpile by category, with each model's in-game picture and the country that designed it. Adding equipment uses the edited country's own model of that type, and creates one from the base model when it has none.

### Research

The technology tree laid out from the game's own interface files: folder backgrounds, year columns, item art and connections match the game. Click a technology to research it together with its missing prerequisites, or research a whole branch or everything up to a year.

![Research](docs/screenshots/tech.png)

### Map and buildings

The world map drawn from the game's province map and terrain, with political, control, core, industry and infrastructure modes. Select a state to change its buildings, cores and owner.

![Map](docs/screenshots/map.png)

### Ironman and mods

Turn Ironman on or off, take the checksum from a vanilla Ironman save of the same version, remove mods from the save's mod list and find national spirits that only exist in mods.

The game decides whether achievements are granted. Locus sets the save up the way an unmodded Ironman game looks, but it can't guarantee achievements.

## Building from source

You need [Rust](https://rustup.rs), [Node.js](https://nodejs.org) 22 and the Tauri prerequisites for Windows.

```
npm ci
npm run tauri dev      # run with hot reload
npm run intro          # same, but always starts with the language and folder screens
npm run tauri build    # target/release/Locus.exe and installers in target/release/bundle
```

Binary saves need a token table at `assets/hoi4.tokens`, which is not part of this repository. You can create it from a binary save and a text save of the same campaign (set `save_as_binary=no` in the game's `settings.txt` for the text one):

```
cargo run --release -p tools -- tokens <binary.hoi4> <text.hoi4> assets/hoi4.tokens
```

## Releases

Every push to `main` is built. A commit whose title is a version number (`1.0.1` or `v1.0.1`) becomes a release with that name, and the commit body becomes the release notes that the update dialog shows:

```
1.0.1

- Fixed missing equipment icons
- Faster map loading
```

## License

Locus is licensed under the [GNU General Public License v3.0](LICENSE).

Hearts of Iron IV is a trademark of Paradox Interactive. Locus is a fan project and is not affiliated with or endorsed by Paradox Interactive. Game art shown in the app is read from your own installation.
