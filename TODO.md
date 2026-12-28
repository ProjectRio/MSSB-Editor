# What's left

What the editor already does is in the [README](README.md) and [docs/](docs/README.md).
Finished items are taken off this list.

## For v1.0

v1.0 is the next release. In it, the characters, stadiums, objects, pictures, music,
sounds, text and numbers of the game can all be changed. What it leaves out is under
[After v1.0](#after-v10).

- [ ] **The stadium editor.** Every asset page is to work like this: the thing in the
      middle, its parts on the left, the selected part's settings on the right, and the same
      buttons to add, duplicate, replace, delete and restore. Stadiums come first:
  - [ ] What stands in a park: move, turn, add, delete. Built, and waits for a person's test.
  - [ ] How it behaves: ball bounce, Thwomp and fireball speeds, where sandstorms and
        plants throw the ball, a Klaptrap's area. Built, and waits for a person's test.
  - [ ] The fence: move it, raise it, change its surface, with the problems shown in the park.
        Built, and waits for a person's test.
  - [ ] *Replace with a copy of…*: another park's model, sky, walls and light in this one's
        place. Built, and waits for a person's test.
  - [ ] Where the fielders stand. Built and checked in Dolphin, and waits for a person's test.
  - [ ] Everything else about a stadium on its page: music, sounds, menu pictures, fog, sun,
        lights, footprints and dugouts. Built, and waits for a person's test.
- [ ] **The character page**, laid out like the stadium's, with everything about a character:
  - [ ] Model, bat, textures, sizes, animations, stats, voice, name and profile. Built, and
        waits for a person's test. A changed size, stat, name and profile were checked in Dolphin.
  - [ ] Its menu pictures: the name, the portraits, the captain pictures and the team logos.
        Built, and waits for a person's test. Seen in Dolphin, but for the whole body and the
        square between scenes of Challenge mode.
  - [ ] The six captains' artwork of Challenge mode, such as the large picture on the map. It is
        in pieces, in `tex/captain_artwork_*.dat`, and can be changed on Pictures until then.
- [ ] **Changes from play testing.** Built, and wait for a person's test: moving in the 3D view
      with the mouse, Play that builds first and shows only the game's window, opening on All
      files, *Add…* on the list pages, and one list with all music.
- [ ] **Songs from a real music program.** The MIDI import works with test files. A song
      exported from Ableton Live still has to be tried in the game.
- [ ] **A person's test of the packaged app**, with what a script couldn't do: the file
      dialogs, a music program, the installer.

## After v1.0

- [ ] **New characters to pick**, the main feature of the next version. The first step is to
      find out what it takes: rows in many of the code's tables, a place on the select screen,
      and room in the save.
  - [ ] **Bringing a character in from another game**, from a glTF model and sound files of your
        own. The model has to fit the game's skeleton.
- [ ] **Extra stadiums**, from a copy, beside the game's seven.
- [ ] **Stadium changes that need code:** more of a thing than its table holds, things from
      another park, hiding a park's own props.
- [ ] **Moving the foul lines**, as a code mod. The marks in a park's file aren't enough, see
      [Walls and ground](docs/interface.md#walls-and-ground). The 45° lines are in
      `foul_checkIfFoul` and `foul_isBallWithin3mFair`, and written out again where a ball
      lands or rolls near home and where the game predicts a hit. The marks, the poles and
      the drawn lines have to move with them.
- [ ] **Fielder places of a stadium's own**, as a code mod. The game has one set for all.
- [ ] **The same kind of page for the rest:** objects, pictures, sounds, text. The rules are in
      [How the pages are designed](docs/design.md).
  - An ordinary edit should need no other program. Export and import are for new shapes, painting
    and writing music. What still needs one:

    | Kind | Ordinary edits that need another program now |
    |---|---|
    | Characters, objects, the park's model | move, turn, resize or recolour a part (Blender) |
    | Walls and ground, other than the fence | move a wall, change a surface (Blender) |
    | Animations | speed, length (Blender) |
    | Pictures | recolour, crop, turn (a paint program) |
    | Sounds | trim, volume, pitch, loop points (a sound editor) |
    | Songs | change notes (a music program) |
- [ ] **Movies:** replacing them.
- [ ] **The demos' text.** Both kiosk demos encode their strings as proportional-font
      cells (the US demo too, at cell ids from 0x154 up), and `Store::font` does not find
      their font pages, so they show as `<cell N>` with no "as drawn" view. Needs the
      cell -> glyph remap and the font pages located per build.
- [ ] **Hands that change grip in the 3D view.** The hands follow the arm, but their pose
      sets, chosen per frame by the 0x64xx event tracks, are never switched, so the bat
      never appears at contact.
- [ ] **Faces in the 3D view.** Which event channel picks an expression is not known
      (0x3c, 0x32, 0x28 or 0x1e).
- [ ] **Animations on the Objects page.** They play only on a file's own page. Show which
      bank belongs to which object.
- [ ] **Community names for the other versions.** `index/known_names.json` is a list of
      offsets in the American ZZZZ.dat. The same files could be matched by content.
- [ ] **Files no record points at** in a decomp folder whose disc image is a .ciso or .rvz.
- [ ] Titles and row names for more of the game value tables
      (`crates/mssb-core/src/game_values.json`).
- [ ] Decide what a decomp folder's `assets/` holds: the game's own formats, as now, or
      PNG, glTF and WAV that the build converts.
- [ ] Code signing and notarisation. It needs an Apple developer account and a Windows
      certificate.
- [ ] Bundle ffmpeg, so that *Export MP4* gives H.264 for everyone.
- [ ] **Shading that the console subtracts** is drawn solid in the 3D view, as dark pieces on
      Mario Stadium's fence beside the bunting. In the game it is hardly seen.

## Data not understood yet

- [ ] **Line-up records.** Which menu reads the 48 filled 18-byte records after the stat
      rows, and what the nine 0x0A bytes per record are.
- [ ] **Camera sets** (`cameraDataFileDescriptor`, 461 KB). The stride guess says 48-byte
      records; the layout is unread.
- [ ] The animation event channels other than 0x64 (0x3c, 0x32, 0x28, 0x1e).
- [ ] **Names still open.** 17 table symbols are placeholders in
      `index/symbol_names.json` ("pending"), such as the three 54-entry menus.rel
      character tables (`clone.rs` knows they are per-slot captain-select packs), the
      five unplaced `MenuCommonTexFiles` copies, and `lbl_1_data_FB98`, a data pool base.
- [ ] Bank 13's sixteen sequences have no names in the game data. Name them by hand from
      what they look like.
