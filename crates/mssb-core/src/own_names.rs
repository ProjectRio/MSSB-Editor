//! What a decomp folder calls each table, and which of its files has it.
//!
//! Every copy of the decomp splits the same game, so a table's address is the same in all of
//! them, and its name can change from one to the next. `symbols.txt` gives the folder's own name
//! for an address, and `splits.txt` the file the address belongs to.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::index::REL_MODULES;
use crate::srcindex::{parse_hex, read_symbols, Symbol};

type Section = (String, String);

/// The names and files of one release's data, as a folder's `config/<ID>` has them.
#[derive(Default)]
pub struct OwnNames {
    names: HashMap<(Section, u64), Vec<String>>,
    /// How many places have each name.
    used: HashMap<String, usize>,
    /// Where each file's part of a section starts and ends.
    files: HashMap<Section, Vec<(u64, u64, String)>>,
}

/// What a folder calls a table.
#[derive(Debug, PartialEq)]
pub enum Name<'a> {
    Known(&'a str),
    /// The folder has the table's usual name at another address, or two names here.
    Unclear,
}

/// The files that say it, with the module each is for.
pub fn config_files(root: &Path, key: &str) -> Vec<(&'static str, PathBuf, PathBuf)> {
    let config = root.join("config").join(key);
    let rels = REL_MODULES.iter().map(|&(m, _)| (m, config.join(m)));
    std::iter::once(("dol", config.clone()))
        .chain(rels)
        .map(|(m, d)| (m, d.join("symbols.txt"), d.join("splits.txt")))
        .collect()
}

fn section(module: &str, section: &str) -> Section {
    (module.to_string(), section.to_string())
}

impl OwnNames {
    /// A file that isn't there says nothing.
    pub fn read(root: &Path, key: &str) -> OwnNames {
        let mut out = OwnNames::default();
        for (module, symbols, splits) in config_files(root, key) {
            let mut all = Vec::new();
            if read_symbols(&symbols, module, &mut all).is_ok() {
                for s in all {
                    *out.used.entry(s.name.clone()).or_default() += 1;
                    let at = (section(module, &s.section), s.addr);
                    out.names.entry(at).or_default().push(s.name);
                }
            }
            out.splits(module, &fs::read_to_string(splits).unwrap_or_default());
        }
        out
    }

    /// A file's name at the left margin, then a line for each section it has a part of.
    fn splits(&mut self, module: &str, text: &str) {
        let mut file = None;
        for line in text.lines() {
            if !line.starts_with(char::is_whitespace) {
                file = line.trim_end().strip_suffix(':').map(str::to_string);
                continue;
            }
            let mut words = line.split_whitespace();
            let name = words.next().unwrap_or("");
            let mut place = |key| {
                let v = words.next().and_then(|w| w.strip_prefix(key));
                v.and_then(parse_hex)
            };
            if let (Some(f), Some(a), Some(b)) = (&file, place("start:"), place("end:")) {
                let at = section(module, name);
                self.files.entry(at).or_default().push((a, b, f.clone()));
            }
        }
    }

    pub fn name<'a>(&'a self, sym: &'a Symbol) -> Name<'a> {
        let at = (section(&sym.module, &sym.section), sym.addr);
        match self.names.get(&at).map(Vec::as_slice) {
            Some(v) if v.contains(&sym.name) => Name::Known(&sym.name),
            Some([one]) => Name::Known(one),
            None if !self.used.contains_key(&sym.name) => Name::Known(&sym.name),
            _ => Name::Unclear,
        }
    }

    /// Whether two tables go by this name, each in a file of its own.
    pub fn is_shared(&self, name: &str) -> bool {
        self.used.get(name).is_some_and(|&n| n > 1)
    }

    /// The file the table belongs to, as `splits.txt` writes it: without `src/`.
    pub fn file(&self, sym: &Symbol) -> Option<&str> {
        let all = self.files.get(&section(&sym.module, &sym.section))?;
        let mut all = all.iter();
        all.find(|(a, b, _)| (*a..*b).contains(&sym.addr))
            .map(|(_, _, f)| f.as_str())
    }
}
