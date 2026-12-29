# The interface

This page describes each page of the editor and what it offers. The rules they follow are in
[How the pages are designed](design.md). You browse by what a
thing is, and never need to know which file it is in:

- **Characters**, **Stadiums**, **Objects** (balls, items and other models),
  **Pictures** (every texture, filtered by owner, with multi-select download),
  **Music**, **Sounds**, **Text** (searchable), **Movies** and **Game values**:
  a gallery or list of each kind. A character's page has its model,
  animations, colours, sizes, voices, stats, name and files together. A stadium's has the
  park, its props and how the ball bounces there.
- **Add…** on Characters, Stadiums, Objects, Pictures, Music and Sounds: puts something
  beside the game's own, as a copy of one of the game's files or from a file of yours. It
  needs a [code mod](added-assets.md), and starts one if the open game isn't. The new
  thing's page says whether the game uses it yet, and what to change so that it does. On
  Characters and Stadiums it also puts a copy in another one's place, without code
  (characters only outside a code mod).
- **All files**, where the editor opens: every indexed file, as a folder tree under the decomp's names,
  or as a list. The technical view adds ids, offsets, sizes and sorting. The
  archive map is described below. Add a file... (where the game takes added
  files) puts a file of your own in the game, for your C code to load.
- **A file's page**: what the file holds (model, pictures, sound, text or
  numbers), Download raw file, Replace, Duplicate, Restore, and
  *In the decomp*: the name C code has for the file, its places in the game's
  tables and the functions that load it, linked to mssb-dtk. Offsets, sections, the hex view and the Data view are
  under Raw data.
- **Search** (top bar, or Ctrl+K): finds things by name, and files by path,
  id (`#91`), offset (`0x9504800`) or symbol.
- **Changes** (top bar, once something is changed): everything that differs
  from the original game, each with Restore, and Restore everything.
- **Undo and Redo** (top bar, Ctrl+Z and Ctrl+Y): take back saved edits one at a
  time, also Restore everything and changes to added files. They last until the
  editor is closed or another game is opened. A file that another program changed
  after the edit is left as it is.
- **Game and settings**: three parts. **Game** shows what is open and its next
  step, and opens a disc image, an extracted folder or a copy of mssb-dtk.
  **Emulator** sets what Play starts (Dolphin or Rio), and whether all of it shows or
  only the game's window. **Updates** checks for a new version. A game that can only be
  looked at has a link to this page above its name in the side column.

The archive map in **All files** is a strip of ZZZZ.dat with every file drawn
to scale and coloured by kind, gaps dark. Hovering names a block, clicking
opens it, and archive order lists the files as they sit in the archive with
the unindexed gaps as rows, which is how a leftover such as the Utada song
shows up next to the files it was packed with.

What is still to do is kept in [TODO.md](../TODO.md).

## A file's page

The first line says what the file is, whose it is and whether the game uses it
(`crates/mssb-core/src/store/about.rs`). Below it is a view of what the file holds, with tabs
when there is more than one thing:

- **3D model**: a textured 3D view. Drag to turn it. Scroll to move towards what is under the
  pointer, also through a wall and into the stands, and back out. Hold the wheel or the right
  button and drag to shift the view, and hold Shift and scroll to zoom. The keys work too: W, A,
  S and D fly, Q and E go down and up, and the arrow keys turn on the spot. It can also draw the
  wireframe.
- **Textures**: every decoded picture. Click one for its full size.
- **Audio**: a player for each sound.
- Others, such as **Text**, **Songs**, **Stats** and **Movie**, when the file has them.
- **Animations** play on the character they belong to. Animations that belong to nobody, such as
  those from a prototype of the game, play on a stand-in: a model that has all the bones they
  move, at rest about where the animations put them. The page says that it is one, and you can
  choose another. Models whose skeleton doesn't fit aren't offered
  (`crates/mssb-core/src/store/play.rs`). Where the clips' names say whom they were made for,
  such as `Kuppa_B_swing` for Bowser, that character comes first.
- **Pose tracks** play on the hands, the glove or the face that they change, during any of the
  character's animations. A table lists the tracks and the shapes that they show.
- **Camera moves** are drawn in a park, with the path of the camera and of the point it looks at.
  You can also look through the camera. The page names the scenes that use each move.
- **Code** lists the module's source files and functions, with links to mssb-dtk.
- A file that nobody understands yet has a page that says so, with what is known about it. The
  game's own discs have none: a test goes over every file (`crates/mssb-core/tests/views.rs`).

Raw data, closed at the bottom of every file's page, has the descriptor, the code that refers to the file, the container's sections and
a paged hex view. Buttons download the file, or extract it with its pictures, sounds and
models into the [exports folder](development.md#folders-and-settings).

## The Characters page

This page lists the game's 32 characters (`crates/mssb-core/src/roster.rs`, `/api/roster`).
The game has 54 slots, and the page puts them under the 32 character ids the game itself
uses, so the five Toads are one entry with five colours.

A character's page has the model in the middle, its parts in a list on the left, and the
settings of the selected part on the right:

- **Looks**: the body (also the low-detail copy and the ARAM body), hands and gloves, the bat,
  the textures, and the sizes
- **Animations**: the 17 banks, sorted by what they are for. Click an animation to play it on
  the model
- **Stats**: the character's row of the stat table, the numbers for fielding and running, and
  chemistry with the others
- **Sounds**: the voice clips, each with a play button and a WAV download
- **In the menus**: the name and the profile in the Records book, and the pictures
- **Files**: every file the tables tie to the character

The colour is chosen above the model. A line at the top of the settings says whether edits go
to that colour or to all of them, and a checkbox changes it. A value that more characters or
colours share says so.

Edits to numbers and texts wait until **Save**, and one save is one step for Undo, also when it
changes several parts. A new model, texture, animation or voice clip is written at once, as a
step of its own. **Restore** puts back everything that the disc has of the character, in every
colour. **Replace…** offers a copy of another character, see
[Cloning a character](editing.md#cloning-a-character), or your own model.

The name on this page is the one on the stars screens of Challenge mode, which show the first
colour's name for every colour. The name where players are chosen is a picture, and
sentences such as the story's have the names written in them (**Text**).

The groups in the list of parts start closed, here and on a stadium's page. What someone selects
opens its group, also from the 3D view. What the page selects by itself doesn't (`PartList.svelte`).

*Download everything* writes the model as glTF and COLLADA with all animations, as OBJ, the
textures per colour and the voice clips under `extracted/characters/<name>/`.

### A character's pictures in the menus

They are in files that all characters share. The game sets an element of the file's layout to
the frame with the character's number, so the layout says whose picture is whose
(`crates/mssb-core/src/menu_layout.rs`, `character_pictures.rs`):

- **Pictures**: for each colour the name, a face from the front, one from the side, and the
  whole body
- **Captain pictures**: what the twelve captains have besides, such as the star pitch
- **Teams**: the logo, the emblem and the name of each captain's four teams

The game has the side faces and the team pictures in two or three files. A new one goes in all
of them, as one step for Undo. A new picture is made to fit the size of the old one.

The names stay white, because the game colours them. They all share a palette, in a file that
the game keeps in memory below its code. With palettes of their own the file would grow and
move the code, and Project Rio's codes only work where it was.

### Where the bat is

There is no bat file. Every hand container carries, after its GeoPalette, a section with
version word 0x40001 holding complete vertex sets for the hand
(`crates/mssb-core/src/handpose.rs`):

- The batting hands (`L/R_hand07`, 556 triangles) model the bat as triangles collapsed onto
  the palm. Two of their twelve poses pull it out into a 1.8-unit bat gripped in the fist.
- The simpler `L/R_hand00` hands have three poses: open, holding the bat, and hidden.
- Goomba, Paragoomba and Petey have no hands. They have the bat itself in their hand slots.

The animation event tracks (sub-items 4..6 of each slot, codes 0x64xx) choose the pose per
frame. The viewer's bat choice applies the bat pose (`pose=` on the `.glb`, `.dae` and `.obj`
routes).

## The Stadiums page

This page (`crates/mssb-core/src/stadiums.rs`, `/api/stadiums`) lists the seven parks of the
DOL's `StadiumFiles` table. The table has 21 descriptors, three per stadium, in this order:
Mario Stadium, Bowser Castle, Wario Palace, Yoshi Park, Peach's Garden, DK Jungle, Toy Field.
A stadium with fewer files repeats one file across its slots.

The three places of a park are for a match, a minigame and practice, and its files are named
after them. A file that the game loads for more than one says so. Day or night comes from the
sky's texture. Bowser Castle's practice field is in daylight.

### What the 3D view draws

The view draws every model section of a file together (`/api/entry/<id>/model/all.glb`, or
`all.dae`):

- the park
- its sky dome, drawn inside-out so the camera can look through it
- the sun's glare, a mesh named 加算光 ("additive light"), blended additively

The night look is part of the geometry. Every stadium mesh carries per-vertex colours (GX
RGB565, RGB8 or RGBA4 arrays, exported as glTF `COLOR_0`), and the night file's average about
half the day file's. The shadows and lighting are in them. The skeleton sections only differ
in object positions.

A park with several skeletons pairs its actors with its GeoPalettes in order: the park's,
then the sky's. Two field packs (Wario Palace, Toy Field) are GeoPalettes with a version word
of 0.

### What stands in the park

The list on the left has what the game places in the park: Thwomps, trees, blocks, barrel
cannons, Toy Field's panels. Click one there or in the park to select it. Then drag its
arrows to move it, press *Turn* to turn it, or type the numbers on the right. The buttons
above the park add, duplicate and delete. *Replace model* opens the file with the model.

Nothing is written until *Save*, and *Undo* takes a save back in one step. *Restore* puts
back the original game's.

| Park | Things | How many |
|---|---|---|
| Mario Stadium | palm trees | 0 to 10 |
| Bowser Castle | Thwomps, fireballs, star panels | 0 to 10 of each |
| Wario Palace | sandstorms | 0 to 5 |
| Wario Palace | sand stars | 0 to 3 |
| Wario Palace | trees | 0 to 10 |
| Wario Palace | Chain Chomps | 2, one on each side |
| Yoshi Park | Piranha Plants | 0 to 10 |
| Peach's Garden | blocks | 0 to 20 |
| DK Jungle | Klaptraps, with the area each walks in | 0 to 3 |
| DK Jungle | barrel cannons | 2 |
| Toy Field | ground panels, a set for each number of players | 7 to 14 |
| Toy Field | wall panels, letters | 7 |

The limits come from the game's code. Going past one takes a code mod, and the page says so.

The game keeps these in tables of game.rel, with a row that ends each list. The page writes
those tables (`crates/mssb-core/src/park_parts.rs`, `/api/stadiums/<n>/parts`), in an
extracted disc or in a decomp folder's source. Moving a Klaptrap moves its area too, and
moving a Chain Chomp moves the end of its chain. The wooden post is part of the park's model.

### How the park behaves

With nothing selected, or with *How the ball plays* in the list, the settings are the park's
own: how much speed the ball keeps when it bounces, rolls or hits a wall. With a thing
selected they are its place, and below that how it behaves:

| Thing | Of each one | Of all of them |
|---|---|---|
| Thwomps | | three fall speeds; the game picks one for each pitch |
| Fireballs | the directions it flies in | three speeds, picked for each fireball |
| Sandstorms | how fast it spins, and where it throws the ball for each way of turning | |
| Piranha Plants | the directions it spits in | how long it takes to come out, how fast it snaps |
| Klaptraps | the four corners of its area | how much speed a fielder keeps |
| Ground panels | | how the ball bounces on one, with the park's own settings |

The game picks a direction between two. The page draws them as a part of a circle on the
ground, and has the first as degrees from straight out, with the clock seen from above. The
drawn length says nothing about how far the ball goes. A Klaptrap's corners can be dragged
after pressing *Area*. The game can't use an area that bends inwards. In the original game
that is so for DK Jungle's third Klaptrap, which keeps to a part of its area.

These are tables too (`RULES` in `crates/mssb-core/src/park_parts/kinds.rs`), saved and
undone together with the things. What the code decides, such as how close a ball has to come
to a Thwomp, takes a code mod, and the page names it.

*Scenery* shows the props that the park's prop pack places itself: waves, boats, signs.
Mario Stadium's boat and palms have a day and a night make, which follow the shown file's
sky. Picking the pack shows every prop on its own, with only its animations on offer. The
props' banks use animType 0x2B (scale + rotation + translation, see
`crates/mssb-core/src/anim.rs`).

A game whose tables the editor doesn't know, such as the demos, has the plain 3D view. It
finds what stands in the park by its bytes (`crates/mssb-core/src/placement.rs`).

### The fielders

*Fielders* in the list has the nine of them, drawn in the park as green figures. Drag one, or
type its place. *Fielders* above the park picks when they stand there:

- **Normal**
- **Runner on base**, before the pitch and during it, for the four infielders
- **Bunt**, for the first and third basemen

The game has one set of places for all stadiums, so a change here is a change everywhere. The
pitcher can't be moved, because the mound is a number in the code. The game keeps a usual place
in two tables, and a save writes both (`crates/mssb-core/src/park_parts/fielders.rs`). Places
of their own for one stadium would take a code mod.

### The fence

*The fence* in the list has the wall around the field, as points and the stretches between
them. Select a point and drag its arrows, or type how far from home and how high it is. The
stretches beside it bend along, so no gap opens. A stretch moves both of its points, and *The
whole fence* moves all of them. What stands behind the fence moves with it: seats, signs, the
poles. A foul pole stays on its foul line.

- *Picture and wall* is *Together* unless you change it. With *Wall only*, the ball hits a
  wall that isn't where players see one.
- A stretch can be a wall, a wall that no one climbs, or a structure.
- A point can be 1 to 40 m high, and up to 150 m from home. The nearest and farthest places
  depend on the point, and the page keeps to them.
- The page checks the fence while you edit. It marks gaps, folds, walls that fielders walk
  through (nearer than 70 m to home) and things that end up on the other side of the fence.
  Those can be moved along with it.
- The match, minigame and practice versions change together when they have the same fence.
  The page says when one has another layout and stays as it is.
- A home run counts the same over a moved fence. The game counts it from where the ball lands.

Points are only where the picture and the wall both have a corner, so the parks have 7 to 19
of them. DK Jungle's are all in fair ground. Between two points the top is a straight line.

The fielders that the computer plays judge how near the wall is from fixed distances in the
game's code (`outfieldWallProximityZone`), wherever the fence is. Changing that takes a code
mod.

The code is `crates/mssb-core/src/fence.rs` and `bend.rs`, and `/api/stadiums/<n>/fence`. The
page bends the park while you drag with the same sum (`frontend/src/lib/fence.ts`).

### A copy of another park

**Replace with a copy of…** puts one of the other parks in this one's place. The copy is
independent: changing it leaves the park it came from as it is. It takes that park as it is
now, with the changes you made to it.

| Comes with the copy | Stays |
|---|---|
| the model, the sky and the textures | what stands in the park and how it behaves, also props such as Bowser Castle's lava |
| the walls and the ground | sounds and music |
| the light, the fog and the sun | the name and the menu picture |
| how the ball bounces, where the dugout is, footprints | |

- Only the file for matches is replaced. A minigame or practice version that has a file of its
  own stays. The ball's bounce, the dugout and the footprints have one setting for all of them,
  so those change there too.
- The page lists the things that stood in the field and are now behind the fence, or the other
  way round. **Move them to where they fit** puts them on the right side, as edits to save. It
  compares places with the fence only, so look at the park too: a thing can still stand in
  something that is part of the copy's model.
- The fence of a copy moves like the park's own. *Restore the fence* gives the fence of the
  park that was copied.
- One Undo takes the copy back. **Restore** with the park's name does the same later. It puts
  back the park's own file for matches and the original light, fog, sun, bounce, dugout and
  footprints.
- Toy Field can't be copied or replaced, because its panels belong to the game's code.

The game draws the crowd of Mario Stadium and Peach's Garden into the park's textures 2 to 5
and shows them through 8 to 10, and the lightning of Bowser Castle swaps texture 2 for 3. In
those three places a copy gets spare textures there, and its own move up. The code is
`crates/mssb-core/src/park_copy.rs`, and `/api/stadiums/<n>/copy`.

### The look of the park

*Fog, sky and sun*, *Light* and *Footprints* in the list are the park's numbers for these. The
page doesn't draw them: press Play to see them.

- **Fog** has a colour, and where it starts and is full, in metres from the camera.
- **The sun** is where the glare is. The light that players stand in, and the way their
  shadows fall, is the main light under *Light*.
- **Light** falls on players and on things in the park. The park has its own light in its
  model. A light has the direction it comes from, 0° for straight out and 90° for right, and
  its height above the horizon.
- The lights are for matches. Minigames have rows of their own in `inputParams`, under Game
  values. The other tables here (`stadiumDrawSettings`, `sunLayers`) have three rows for a
  park, and a save writes all three.

They are the `LOOK` rules in `crates/mssb-core/src/park_parts/kinds.rs`. *Dugouts* are the two
places where a team's players come from and run to (`dugoutCoordinates`).

### Music, sounds and menu pictures

These are in the list too. They aren't in the park's files, so each change is saved at once
and *Restore* is beside it, as on the Music and Sounds pages. The name and the description of
a park on the select screen are pictures. They share a file with those of the other parks
(`tex/sky_and_stadium_background_panoramas.dat`), and *Restore* puts back only the one.
Toy Field isn't on that screen, and has its pictures from the main menu.

### Walls and ground

*Walls and ground* above the park draws what a ball hits as see-through panels coloured by
surface, with a legend. *Foul ground* draws the part that the park marks as foul. *Bases and
fielders* shows the bases, the mound and where the fielders start. To replace the walls and
ground, see [Replacing walls and ground](models.md#replacing-walls-and-ground). How they are
stored is in [File formats](formats.md#collision).

The foul marks can be seen but not changed, because the game follows them only in part. In
the original parks they follow the foul lines.

| What happens | What decides fair or foul |
|---|---|
| A ball lands in the outfield, or in foul ground | the place |
| A ball lands in fair ground before the bases, then goes past the mound | the place or the mark: either one makes it foul |
| A ball in the air hits a wall | the mark |
| A ball in the air goes into the stands | the mark for a hit on them, then the place or the mark |
| A fielder touches or catches the ball | the place |
| What the runners, the fielders the computer plays and the announcer expect | the place, or the angle of the hit |

So a painted outfield would look foul and play fair. The place is compared with lines at 45°
from home, which are in the code (`foul_checkIfFoul`).

## The Data view

Raw data has a Data view of every file. It shows the bytes in rows
of a stride guessed from where they repeat (usually a table's record size,
`crates/mssb-core/src/structview.rs`). Each 4-byte column is read as floats when
nearly every row parses as one, else as shorts, else as bytes. The stride and
the reading can be changed by hand.

The view is for looking at files that nothing decodes yet, such as those of a mod.
