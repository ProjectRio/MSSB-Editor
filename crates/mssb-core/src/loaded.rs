//! What the decompilation calls a file, and where its code loads it: the file's macro, the rows
//! of the tables that hold its record, and the functions that read those tables.

use anyhow::Result;
use serde::Serialize;

use crate::added::{self, Added};
use crate::assetlist::{self, LIST_VERSION};
use crate::codeindex::{self, HEADER};
use crate::edit::Ref;
use crate::game::ARCHIVE_NAME;
use crate::index::Entry;
use crate::srcindex::{SourceIndex, Symbol, Use};
use crate::store::Store;

/// The bytes of a file's record.
const RECORD: u64 = 16;

/// The name C code has for a file.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Name {
    pub name: String,
    /// The header that defines it.
    pub header: String,
    /// Its line there. None for an added file, whose header is in the build.
    pub line: Option<u32>,
    /// What the game's developers called the file.
    pub original: Option<String>,
}

/// One row of a table.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Row {
    /// How C code writes it, such as `StadiumFiles[0]`.
    pub at: String,
    /// What its place in the table means, such as "character slot 11, file 2".
    pub means: Option<String>,
}

/// A table that holds a file's record, and the code that uses the table.
#[derive(Debug, Clone, Serialize)]
pub struct FileUse {
    pub table: String,
    pub module: String,
    pub rows: Vec<Row>,
    pub file: Option<String>,
    pub line: Option<u32>,
    pub debug: bool,
    pub by: Vec<Use>,
    pub by_total: usize,
}

/// What C code calls the entry. None for a file that the decompilation has no name for.
pub fn name(st: &Store, e: &Entry) -> Result<Option<Name>> {
    if let Some(a) = st.added.get(&e.id) {
        return Ok(Some(added_name(a)));
    }
    let Some(path) = st.paths.get(&e.id).filter(|_| e.archive == ARCHIVE_NAME) else {
        return Ok(None);
    };
    let ix = codeindex::load(&st.dolphin_id())?;
    let Some(asset) = ix.assets.iter().find(|a| a.path == *path) else {
        return Ok(None);
    };
    let list = assetlist::load(LIST_VERSION)?;
    let listed = list.into_iter().find(|f| f.path == *path);
    Ok(Some(Name {
        name: asset.name.clone(),
        header: HEADER.to_string(),
        line: Some(asset.line),
        original: listed.map(|f| f.original).filter(|o| !o.is_empty()),
    }))
}

fn added_name(a: &Added) -> Name {
    Name {
        name: a.macro_name(),
        header: added::HEADER.to_string(),
        ..Name::default()
    }
}

/// The tables that hold an entry's record, those of the debug menu last.
pub fn uses(ix: &SourceIndex, refs: &[String]) -> Vec<FileUse> {
    let mut found: Vec<(&Symbol, Vec<Row>)> = Vec::new();
    for r in refs.iter().filter_map(|r| Ref::parse(r).ok().flatten()) {
        let sym = ix.at(&r.module, &r.section, r.addr).or_else(|| {
            // the scan calls every data section of main.dol ".data"
            ix.symbols
                .iter()
                .filter(|s| r.module == "dol" && s.module == "dol")
                .find(|s| r.addr >= s.addr && r.addr < s.addr + s.size)
        });
        let Some(s) = sym else { continue };
        let row = row(ix, s, r.addr - s.addr);
        match found.iter_mut().find(|(f, _)| std::ptr::eq(*f, s)) {
            Some((_, rows)) if rows.contains(&row) => {}
            Some((_, rows)) => rows.push(row),
            None => found.push((s, vec![row])),
        }
    }
    let mut out: Vec<FileUse> = found
        .into_iter()
        .map(|(s, rows)| FileUse {
            table: s.name.clone(),
            module: s.module.clone(),
            rows,
            file: s.file.clone(),
            line: s.line,
            debug: s.module == "debug",
            by: s.uses.clone(),
            by_total: s.uses_total,
        })
        .collect();
    out.sort_by_key(|u| u.debug);
    out
}

/// The row at `off` bytes into a table.
fn row(ix: &SourceIndex, s: &Symbol, off: u64) -> Row {
    let at = place(ix, s, off).unwrap_or_else(|| format!("{} + {off:#X}", s.name));
    Row {
        at,
        means: means(&s.name, off / RECORD),
    }
}

/// The indexes and the field that lead to the record at `off`. None where the layout isn't known.
fn place(ix: &SourceIndex, s: &Symbol, off: u64) -> Option<String> {
    if off + RECORD > s.size {
        return None;
    }
    let count: u64 = s.dims.iter().map(|&d| d as u64).product();
    if count == 0 || !s.size.is_multiple_of(count) {
        return None;
    }
    let unit = s.size / count;
    let mut out = s.name.clone();
    let mut rest = index(&mut out, &s.dims, unit, off);
    let record = s.record.as_ref().and_then(|r| ix.structs.get(r));
    if let Some(def) = record.filter(|d| d.size == unit && unit > RECORD) {
        let field = def.fields.iter().rev().find(|f| f.at <= rest)?;
        let size = match ix.structs.get(&field.ty) {
            Some(s) => s.size,
            None => crate::values::size_of(&field.ty)? as u64,
        };
        out += &format!(".{}", field.name);
        rest = index(&mut out, &field.dims, size, rest - field.at);
    }
    (rest == 0).then_some(out)
}

/// Adds the indexes down to a record, and gives the bytes that are left over.
fn index(out: &mut String, dims: &[usize], unit: u64, mut off: u64) -> u64 {
    for k in 0..dims.len() {
        let stride = unit * dims[k + 1..].iter().map(|&d| d as u64).product::<u64>();
        *out += &format!("[{}]", off / stride);
        off %= stride;
        // the numbers of one record
        if stride <= RECORD {
            break;
        }
    }
    off
}

/// What the decompilation says about the order of a table's rows.
fn means(table: &str, row: u64) -> Option<String> {
    const CHARACTERS: u64 = 54;
    let of = |per: u64, a: &str, b: &str| Some(format!("{a} {}, {b} {}", row / per, row % per));
    match table {
        "CharacterFiles" if row < CHARACTERS * 19 => of(19, "character slot", "file"),
        "CharacterHandFiles" if row < CHARACTERS * 6 => of(6, "character slot", "hand file"),
        "AramCharacterFiles" => {
            // four groups in a row: see the comment above StadiumFiles in character_files.c
            let (hands, select, poses) = (CHARACTERS, CHARACTERS * 8, CHARACTERS * 9);
            Some(if row < hands {
                format!("character slot {row}, model")
            } else if row < select {
                let n = row - hands;
                format!("character slot {}, hand file {}", n / 7, n % 7)
            } else if row < poses {
                format!("character slot {}, select animations", row - select)
            } else {
                format!("hand pose set {}", row - poses)
            })
        }
        t if t.starts_with("StadiumFiles") => of(3, "stadium", "version"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::srcindex::Symbol;

    fn at(size: u64, dims: &[usize], off: u64) -> String {
        let s = Symbol {
            name: "T".to_string(),
            size,
            dims: dims.to_vec(),
            ..Symbol::default()
        };
        row(&SourceIndex::default(), &s, off).at
    }

    #[test]
    fn a_row_is_written_as_c_does() {
        assert_eq!(at(16, &[], 0), "T");
        assert_eq!(at(336, &[21], 32), "T[2]");
        // the same table as numbers, by record and flat, and as bytes
        assert_eq!(at(336, &[21, 4], 32), "T[2]");
        assert_eq!(at(336, &[84], 32), "T[8]");
        assert_eq!(at(336, &[336], 32), "T[32]");
        assert_eq!(at(672, &[2, 21], 352), "T[1][1]");
        // a layout that isn't known
        assert_eq!(at(1820, &[], 1572), "T + 0x624");
        assert_eq!(at(32, &[2], 24), "T + 0x18");
    }

    #[test]
    fn a_place_in_a_table_has_a_meaning() {
        let is = |t, n, want: &str| assert_eq!(means(t, n).as_deref(), Some(want));
        is("CharacterFiles", 211, "character slot 11, file 2");
        is("StadiumFiles_game", 4, "stadium 1, version 1");
        is("AramCharacterFiles", 53, "character slot 53, model");
        is("AramCharacterFiles", 61, "character slot 1, hand file 0");
        is(
            "AramCharacterFiles",
            0x1B0,
            "character slot 0, select animations",
        );
        is("AramCharacterFiles", 0x1E6, "hand pose set 0");
        assert_eq!(means("CommonUIFiles_main", 3), None);
    }
}
