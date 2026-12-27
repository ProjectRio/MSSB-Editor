# How the pages are designed

Rules for the editor's pages, for anyone who adds or changes one. What each page has now is
in [The interface](interface.md).

1. **One page per thing, with everything about it.** All that can be changed about a
   character, a stadium or a song is on its own page. A value that is shared, such as where
   the fielders stand, is shown there too, and the page says what else it changes.
2. **The same layout.** The thing is in the middle, its parts are in a list on the left, and
   the selected part's settings are on the right. The buttons are above it.
3. **The same five actions, with the same names:** Add, Duplicate, Replace, Delete, Restore.
4. **Adding starts from a copy.** *Add* offers a copy of something in the game first, picked by
   its picture or its sound, and then a file.
5. **Plain names first.** A thing has the name a player would use. File names, table names and
   ids are under Details or in small print, and search finds them.
6. **A button that can't be used says why**, and what it would take. It isn't hidden.
7. **Nothing is written until Save** where several settings belong together, and a save is one
   step for Undo.

## What Delete means

The game's code loads its files by number, so an original file can't be taken off the disc
without breaking the game. Delete depends on what is selected:

| Kind | Delete |
| --- | --- |
| Anything added by you | It is removed. The page first says what still uses it. |
| A thing in a stadium | The stadium no longer has it, within the numbers the game takes. |
| A copy in another one's place | There is nothing to delete. *Restore* brings the original back. |
| An original character, stadium, object or picture | Not possible, because the game loads it. *Replace* is offered. |
| An original song or sound | Not possible. Replace it with a silent file. |

## Pages that don't follow these rules yet

- **Characters:** the page has the model, textures, animations, voice and stats one below
  another. The bat, sizes, menu pictures and names are elsewhere or can't be changed.
- **Stadiums:** music, sounds and the menu picture are on other pages.
- **Objects, Pictures, Sounds and Text:** they have lists, and a thing opens its file's page.
