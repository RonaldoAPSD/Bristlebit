# Agreed screens

Drawings of where the editor is going, in its current style: Cascadia Mono,
amber on dark slate, controls in brackets. Words and numbers in them are
examples.

**The rule for every UI step:** match the pictures as closely as the engine
allows, in layout, spacing, colours, wording and the look of each control. Before
a UI step is done, take a screenshot of the real screen, compare it with its
picture, list every difference and why, and show Pichu.

A tab, menu item or field for a feature that does not exist yet stays out until
the step that adds the feature.

They were drawn from the v0.5.11 editor. Every menu item, panel, Inspector field
and project setting in it has a place here. The Theme menu moved into Editor
settings, View > Scripter became the Script tab, Help is new, and a few shortcuts changed because one key did two jobs.

| # | Screen | Built in step |
| --- | --- | --- |
| 1 | [Map](01-map.png) | 1-11 the Inspector, 1-16 the rest |
| 2 | [Events](02-events.png) | 3-5 |
| 3 | [Node graph](03-node-graph.png) | 1-17 the look, 5-4 the rebuild |
| 4 | [UI kit](04-ui-kit.png) | 1-11 |
| 5 | [Start screen](05-start-screen.png) | 1-18; `look` in 2-1, "Events in 10 minutes" in 3-7, unsaved work and `made with` in 5-9, updates in 7-6 |
| 6 | [New project](06-new-project.png) | 1-18 the page, 2-1 adds the look choice, 5-3 the templates and `My templates` |
| 7 | [Script editor](07-script.png) | 1-17; Replace, All files, suggestions, F12, Fix and Insert in 5-12; the kinds of the inputs, Example and Also in 3-1; Watch in 5-10 |
| 8 | [Database](08-data.png) | 3-2; terrain costs in 4-2 |
| 9 | [Every menu, with new items in green](09-menus.png) | 1-16; each new item arrives with its own step |
| 10 | [ASCII map, every Inspector field](10-ascii-map.png) | 1-11 the Inspector, 1-16 the rest, 2-1 the look; areas in 3-5 |
| 11 | [Tilesets and autotiling](11-tilesets.png) | 1-17; "When placed" in 3-2; autotiles in 5-5 |
| 12 | [Animation clips](12-clips.png) | 1-17; ASCII clips, "On frame" and "Used by" in 5-11; "Back and forth" is an idea for later |
| 13 | [Tile and colour editor](13-tile-and-colours.png) | 1-17; terrain, layer and "Used" in 3-2 |
| 14 | [Project settings](14-project-settings.png) | 1-8 view size, 1-17 the page, 1-21 scaling, 2-1 look, 2-2 controls, 3-2 collision layers, 4-1 players and teams, 6-6 online, 7-2 made by, version, icon, saves and export |
| 15 | [Controls](15-controls.png) | 2-2 |
| 16 | [Export](16-export.png) | 7-2 |
| 17 | [Playing inside the editor](17-playing.png) | 5-10 |
| 18 | [Editor settings](18-editor-settings.png) | 1-16 theme and size, 5-9 autosave, 5-11 the page, 7-6 updates |
| 19 | [Search, dialogs and messages](19-dialogs.png) | 1-2 the questions, 1-17 their look, 5-6 search and messages, 5-9 recovery, 7-1 upgrade |
| 20 | [Files and sounds](20-files.png) | 5-11 |
| 21 | [Help](21-help.png) | 7-3 |
| 22 | [Cutscenes and routes](22-cutscenes.png) | 3-6 |
| 23 | [HUD, options, controls and saves in a game](23-in-game.png) | 2-2, 2-6, 2-7 |
| 24 | [Tactics battle and enemy decisions](24-tactics.png) | 4-1 to 4-4 |
| 25 | [Online play and its test tool](25-online.png) | 6-1 to 6-5 |
| 26 | [Level settings, backgrounds and effects](26-effects.png) | 2-8 |
| 27 | [Platformer in both looks](27-platformer.png) | 2-4, 2-5, 2-9 |
| 28 | [Online settings](28-online-settings.png) | 6-6 |
| 29 | [Panels: what goes where](29-panels.png) | 1-13 |
| 30 | [Moving panels](30-moving-panels.png) | 1-13; the layer list in 1-16 |
| 31 | ["Made with Bristlebit" screen](31-made-with.png) | 7-2 |

## Still to decide

- **Save Layout (09)** is left out, settled by Pichu in step 1-13: the layout saves itself.
- **The main screen (01, 09, 10, 18, 30)** still differs in the ways the log lists under 1-16. Pichu accepted them on 2026-12-24.
- **The menus (09):** `Tilesets...`, which is not in the picture, and `Animation Clips...` are in the Edit menu, settled by Pichu on 2026-12-24.
- **The pages of 1-17 (03, 07, 11, 12, 13, 14, 19)** differ from their pictures in the ways the log lists under 1-17, each with its reason.
- **Objects (01, 09, 10)**, since 1-19: the Inspector of an object starts with its `name`, and Look has `draw order`. The ground has only
  Look, Body and Tag, and a line that says how it becomes an object. The Level menu starts with `Add Object` and `Add Player` in place of
  `Set Player Start`, and right-click menus have both, and `Make Object`. Pichu asked for these in 1-19; the pictures are older.
- **The start screen and New Project (05, 06)** differ from their pictures in the ways the log lists under 1-18: what waits for a later step,
  `Remove from list` as a button, four samples and not three, copies of the demos in place of templates, and `View` in place of `Window`.
- **Shortcuts (18)** are in the editor since 1-16, chosen by Pichu. Changing them comes in 5-11.
