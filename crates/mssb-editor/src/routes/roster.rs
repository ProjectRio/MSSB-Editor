//! The 32 characters: models, variants, equipment, animations, sounds, files
//! (Python server/routes/roster.py).

use std::collections::BTreeMap;

use mssb_core::character_parts::{self, Drafts};
use mssb_core::clone::{slot_table, Cloner};
use mssb_core::config::extract_dir;
use mssb_core::edit::Editor;
use mssb_core::presets::{self, Change};
use mssb_core::roster::{self, NoCharacter};
use mssb_core::store::Store;
use mssb_core::together::Change as FileChange;
use serde::Deserialize;
use serde_json::json;

use super::edit::{can_edit, change_both, id_of, no_game, one_step, replace_all};
use super::sounds::{is_demo, name_effects};
use super::{arg, entry, open};
use crate::ctx::{Ctx, StoreWrite};
use crate::http::{ApiError, ApiResult, Params, Req, Resp};
use crate::undo::{self, What};

/// The body of a stat edit: a list of changes to the stat table.
#[derive(Deserialize)]
struct StatsBody {
    changes: Vec<Change>,
}

/// The `what` list when the request gives none.
const DEFAULT_WHAT: &str = "models,textures,sounds";

/// A character that doesn't exist is a 404.
fn key_error(e: anyhow::Error) -> ApiError {
    match e.downcast_ref::<NoCharacter>() {
        Some(n) => ApiError::not_found(n.to_string()),
        None => ApiError::from(e),
    }
}

/// Python `int(cid)` for a `\d+` path part. A number too big for `usize` is
/// still a KeyError in Python, so it gets the same 404 with the digits.
fn character_id(cid: &str) -> Result<usize, ApiError> {
    cid.parse::<usize>().map_err(|_| {
        let digits = cid.trim_start_matches('0');
        let digits = if digits.is_empty() { "0" } else { digits };
        ApiError::not_found(format!("no character {digits}"))
    })
}

pub fn get_roster(ctx: &Ctx, _req: &Req, _p: &Params) -> ApiResult {
    let r = ctx.read();
    let st = open(ctx, &r)?;
    Resp::json(&json!({ "characters": roster::summary(st)? }))
}

pub fn get_character(ctx: &Ctx, _req: &Req, p: &Params) -> ApiResult {
    let r = ctx.read();
    let st = open(ctx, &r)?;
    let cid = character_id(p.str("cid"))?;
    let mut d = json!(roster::detail(st, cid).map_err(key_error)?);
    if let Some(sfx) = d.pointer_mut("/sounds/sfx") {
        name_effects(sfx, is_demo(st));
    }
    Resp::json(&d)
}

/// Edits stat rows of the character stat table in an entry, then writes it back.
pub fn post_stats(ctx: &Ctx, req: &Req, p: &Params) -> ApiResult {
    let body: StatsBody = serde_json::from_slice(&req.body)
        .map_err(|e| ApiError::bad(format!("bad JSON body: {e}")))?;
    {
        let r = ctx.read();
        entry(open(ctx, &r)?, p.str("id"))?;
    }
    let mut w = ctx.write();
    let st = w.as_mut().ok_or_else(|| no_game(ctx))?;
    let id = id_of(st, p.str("id"))?;
    let current = st.data(st.get(&id.to_string())?)?;
    // a file that is not the stat table fails here, before anything is written
    let data = presets::apply(&current, &body.changes)?;
    replace_all(ctx, st, id, &data, "Change stats in")?;
    Resp::json(&json!({ "ok": true }))
}

#[derive(Deserialize)]
struct Save {
    stamp: String,
    #[serde(flatten)]
    drafts: Drafts,
}

fn show(st: &Store, cid: usize) -> ApiResult {
    let parts = character_parts::parts(st, cid).map_err(key_error)?;
    Resp::json(&serde_json::to_value(parts)?)
}

/// The character's numbers and texts.
pub fn get_parts(ctx: &Ctx, _req: &Req, p: &Params) -> ApiResult {
    let r = ctx.read();
    show(open(ctx, &r)?, character_id(p.str("cid"))?)
}

/// Saves edits of any of them, as one step for Undo.
pub fn post_parts(ctx: &Ctx, req: &Req, p: &Params) -> ApiResult {
    let body: Save = serde_json::from_slice(&req.body)
        .map_err(|e| ApiError::bad(format!("bad JSON body: {e}")))?;
    let cid = character_id(p.str("cid"))?;
    let mut w = ctx.write();
    let st = can_edit(ctx, &mut w)?;
    let (files, values) =
        character_parts::save(st, cid, &body.stamp, &body.drafts).map_err(key_error)?;
    let what = What::new("Change", roster::name(cid));
    one_step(ctx, &mut w, what.clone(), |w| {
        change_both(ctx, w, written(files), &values, what)
    })?;
    show(can_edit(ctx, &mut w)?, cid)
}

fn written(files: Vec<(u64, Vec<u8>)>) -> BTreeMap<u64, FileChange> {
    let write = |(id, data): (u64, Vec<u8>)| (id, FileChange::Write(data.into()));
    files.into_iter().map(write).collect()
}

/// Puts everything back that the disc has of this character, in every colour.
pub fn post_restore(ctx: &Ctx, _req: &Req, p: &Params) -> ApiResult {
    let cid = character_id(p.str("cid"))?;
    let mut w = ctx.write();
    let st = can_edit(ctx, &mut w)?;
    let slots: Vec<usize> = {
        let d = roster::detail(st, cid).map_err(key_error)?;
        d.character.slots.iter().map(|s| s.slot).collect()
    };
    let what = What::new("Restore", roster::name(cid));
    one_step(ctx, &mut w, what.clone(), |w| {
        restore_slots(ctx, w, &slots, &what)?;
        let st = w
            .as_ref()
            .ok_or_else(|| anyhow::Error::new(ctx.no_game()))?;
        let (files, values) = character_parts::original(st, cid)?;
        let mut files = written(files);
        let edited = st.edited_ids()?;
        for f in &roster::detail(st, cid)?.files {
            if edited.contains(&f.entry) {
                files.insert(f.entry, FileChange::Restore);
            }
        }
        change_both(ctx, w, files, &values, what.clone())
    })?;
    show(can_edit(ctx, &mut w)?, cid)
}

/// Makes the slots that are copies of another character their own again.
fn restore_slots(
    ctx: &Ctx,
    w: &mut StoreWrite<'_>,
    slots: &[usize],
    what: &What,
) -> anyhow::Result<()> {
    let st = w
        .as_ref()
        .ok_or_else(|| anyhow::Error::new(ctx.no_game()))?;
    // a decomp folder has no copies
    let Ok(ed) = Editor::new(&st.game) else {
        return Ok(());
    };
    let table = slot_table(Some(&ed));
    let is_copy = |n: &usize| table.get(*n).is_some_and(|r| r.clone_of.is_some());
    let mut left: Vec<usize> = slots.iter().copied().filter(is_copy).collect();
    // one that uses the files of another has to go before it
    while !left.is_empty() {
        let mut refused = None;
        let mut still = Vec::new();
        let count = left.len();
        for slot in left {
            let st = w
                .as_ref()
                .ok_or_else(|| anyhow::Error::new(ctx.no_game()))?;
            let before = undo::look(st, undo::slot_parts(st, slot));
            let stale = st.clone_ids();
            let done = Editor::new(&st.game)
                .and_then(|mut ed| Cloner::new(&mut ed).and_then(|mut c| c.restore(slot)));
            if let Err(e) = done {
                refused = Some(e);
                still.push(slot);
                continue;
            }
            ctx.load_into(w);
            if let Some(st) = w.as_ref() {
                stale.iter().for_each(|&id| st.forget(id));
                undo::done(ctx, st, what.clone(), before);
            }
        }
        if let (Some(e), true) = (refused, still.len() == count) {
            return Err(e);
        }
        left = still;
    }
    Ok(())
}

pub fn get_export(ctx: &Ctx, req: &Req, p: &Params) -> ApiResult {
    let r = ctx.read();
    let st = open(ctx, &r)?;
    let cid = character_id(p.str("cid"))?;
    let what: Vec<&str> = arg(req, "what")
        .unwrap_or(DEFAULT_WHAT)
        .split(',')
        .filter(|w| !w.is_empty())
        .collect();
    let dest = extract_dir().join("characters");
    let paths = roster::export(st, cid, &dest, &what).map_err(key_error)?;
    Resp::json(&json!({
        "written": paths.iter().map(|p| p.display().to_string()).collect::<Vec<_>>(),
        "dest": dest.display().to_string(),
    }))
}
