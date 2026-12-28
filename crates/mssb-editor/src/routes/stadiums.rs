//! The seven stadiums: files, models and props (Python routes/stadiums.py), and what stands in
//! each.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Context;
use mssb_core::change::{replacing, restoring};
use mssb_core::fence;
use mssb_core::park_copy::{self, Edit};
use mssb_core::park_parts::{self, Drafts};
use mssb_core::stadiums;
use mssb_core::store::Store;
use mssb_core::together::Change;
use mssb_core::values::Values;
use serde::Deserialize;

use super::edit::{change_all, no_game};
use super::{digits_param, open};
use crate::ctx::Ctx;
use crate::http::{ApiError, ApiResult, Params, Req, Resp};
use crate::undo::{self, Part, Way, What};

pub fn get_stadiums(ctx: &Ctx, _req: &Req, _p: &Params) -> ApiResult {
    let r = ctx.read();
    let st = open(ctx, &r)?;
    Resp::json(&serde_json::json!({ "stadiums": stadiums::summary(&st.entries) }))
}

pub fn get_stadium(ctx: &Ctx, _req: &Req, p: &Params) -> ApiResult {
    let r = ctx.read();
    let st = open(ctx, &r)?;
    let d = stadiums::detail(st, park(p)?)?;
    Resp::json(&*d)
}

/// Its music, sounds and menu pictures.
pub fn get_extras(ctx: &Ctx, _req: &Req, p: &Params) -> ApiResult {
    let r = ctx.read();
    let e = stadiums::extras(open(ctx, &r)?, park(p)?)?;
    Resp::json(&serde_json::to_value(e)?)
}

fn park(p: &Params) -> Result<usize, ApiError> {
    let sid = digits_param(p, "sid")?;
    if sid >= stadiums::NAMES.len() {
        return Err(ApiError::not_found(format!("no stadium {sid}")));
    }
    Ok(sid)
}

fn show(st: &Store, sid: usize) -> ApiResult {
    let park = park_parts::park(&st.game, &st.layout, sid)?;
    Resp::json(&serde_json::to_value(park)?)
}

pub fn get_parts(ctx: &Ctx, _req: &Req, p: &Params) -> ApiResult {
    let r = ctx.read();
    show(open(ctx, &r)?, park(p)?)
}

/// What Undo has to keep of these tables.
fn parts_of(st: &Store, keys: impl IntoIterator<Item = String>) -> anyhow::Result<Vec<Part>> {
    let v = Values::open(&st.game, &st.layout)?;
    let mut parts = Vec::new();
    for key in keys {
        // in a decomp folder several of them are in one source file
        let part = v.source_of(&key)?.map_or(Part::Table(key), Part::File);
        if !parts.contains(&part) {
            parts.push(part);
        }
    }
    Ok(parts)
}

/// Runs a change of what stands in a park, which is one step for Undo.
fn change(
    ctx: &Ctx,
    st: &Store,
    sid: usize,
    kinds: &BTreeSet<String>,
    what: &str,
    f: impl FnOnce() -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    let keys = {
        let v = Values::open(&st.game, &st.layout)?;
        park_parts::tables(&v, sid, kinds)
    };
    let parts = parts_of(st, keys)?;
    let before = undo::look(st, parts);
    let result = f();
    // the fielders are the same ones in every park
    let fielders = |k: &String| k.starts_with("fielders");
    let what = match kinds.iter().all(fielders) {
        true if what.starts_with("Restore") => What::new("Restore", "the fielders of all stadiums"),
        true => What::new("Move", "the fielders of all stadiums"),
        false => What::new(what, stadiums::NAMES[sid]),
    };
    // also after a failure: what was written until then can be taken back
    undo::done(ctx, st, what, before);
    result
}

#[derive(Deserialize)]
struct Save {
    stamp: String,
    fence: Option<fence::Draft>,
    #[serde(flatten)]
    drafts: Drafts,
}

pub fn post_parts(ctx: &Ctx, req: &Req, p: &Params) -> ApiResult {
    let sid = park(p)?;
    let body: Save = serde_json::from_slice(&req.body)
        .map_err(|e| ApiError::bad(format!("the changes could not be read: {e}")))?;
    // the write side: a change patches files other routes read
    let mut w = ctx.write();
    let st = w.as_mut().ok_or_else(|| no_game(ctx))?;
    let d = &body.drafts;
    let parts = !(d.kinds.is_empty() && d.rules.is_empty());
    if let Some(f) = &body.fence {
        // all of it is one step for Undo
        undo::join(ctx, st, What::new("Change", stadiums::NAMES[sid]));
        let done = move_fence(ctx, st, sid, f, "Change the fence of");
        if done.is_err() || !parts {
            undo::end_join(ctx, st);
            done?;
            return show(st, sid);
        }
    }
    let kinds = d.kinds.keys().chain(d.rules.keys()).cloned().collect();
    let what = match d.kinds.is_empty() {
        true => "Change how things behave in",
        false => "Change what stands in",
    };
    let done = change(ctx, st, sid, &kinds, what, || {
        park_parts::save(&st.game, &st.layout, sid, &body.stamp, d)
    });
    if body.fence.is_some() {
        undo::end_join(ctx, st);
        done.context("The fence was saved, but not the other edits")?;
    } else {
        done?;
    }
    show(st, sid)
}

fn move_fence(
    ctx: &Ctx,
    st: &mut Store,
    sid: usize,
    d: &fence::Draft,
    what: &str,
) -> anyhow::Result<()> {
    let mut changes = BTreeMap::new();
    for (id, data) in fence::made(st, sid, d)? {
        changes.extend(match data {
            Some(data) => replacing(st, &[(id, data)])?,
            None => restoring(st, id)?,
        });
    }
    if !changes.is_empty() {
        change_all(ctx, st, changes, What::new(what, stadiums::NAMES[sid]))?;
    }
    Ok(())
}

pub fn get_fence(ctx: &Ctx, _req: &Req, p: &Params) -> ApiResult {
    let r = ctx.read();
    let f = fence::fence(open(ctx, &r)?, park(p)?)?;
    Resp::json(&serde_json::to_value(f)?)
}

/// What a player would notice about a fence that isn't saved yet.
pub fn post_check_fence(ctx: &Ctx, req: &Req, p: &Params) -> ApiResult {
    let sid = park(p)?;
    let d: fence::Draft = serde_json::from_slice(&req.body)
        .map_err(|e| ApiError::bad(format!("the fence could not be read: {e}")))?;
    let r = ctx.read();
    let all = fence::problems(open(ctx, &r)?, sid, &d)?;
    Resp::json(&serde_json::json!({ "problems": all }))
}

pub fn post_restore_fence(ctx: &Ctx, _req: &Req, p: &Params) -> ApiResult {
    let sid = park(p)?;
    let mut w = ctx.write();
    let st = w.as_mut().ok_or_else(|| no_game(ctx))?;
    let d = fence::original(st, sid)?;
    move_fence(ctx, st, sid, &d, "Restore the fence of")?;
    Resp::json(&serde_json::to_value(fence::fence(st, sid)?)?)
}

#[derive(Deserialize)]
struct Restore {
    kinds: BTreeSet<String>,
}

pub fn post_restore_parts(ctx: &Ctx, req: &Req, p: &Params) -> ApiResult {
    let sid = park(p)?;
    let body: Restore = serde_json::from_slice(&req.body)
        .map_err(|e| ApiError::bad(format!("the request could not be read: {e}")))?;
    let w = ctx.write();
    let st = w.as_ref().ok_or_else(|| no_game(ctx))?;
    change(ctx, st, sid, &body.kinds, "Restore what stands in", || {
        park_parts::restore(&st.game, &st.layout, sid, &body.kinds)
    })?;
    show(st, sid)
}

#[derive(Deserialize)]
struct Copy {
    from: usize,
}

/// Replaces the park with a copy of another, as one step for Undo.
pub fn post_copy(ctx: &Ctx, req: &Req, p: &Params) -> ApiResult {
    let sid = park(p)?;
    let from: Copy = serde_json::from_slice(&req.body)
        .map_err(|e| ApiError::bad(format!("the request could not be read: {e}")))?;
    let name = stadiums::NAMES.get(from.from).copied().unwrap_or_default();
    swap(ctx, sid, &format!("Copy {name} over"), |st| {
        let file = park_copy::file(st, sid, from.from)?;
        let values = park_copy::values(st, sid, from.from)?;
        Ok((replacing(st, &[file])?, values))
    })
}

/// Puts the park's own file for matches back, and the values that a copy changed.
pub fn post_restore_copy(ctx: &Ctx, _req: &Req, p: &Params) -> ApiResult {
    let sid = park(p)?;
    swap(ctx, sid, "Restore", |st| {
        let (id, _) = park_copy::match_file(st, sid)?;
        Ok((restoring(st, id)?, park_copy::original_values(st, sid)?))
    })
}

type Swapped = (BTreeMap<u64, Change>, Vec<Edit>);

fn swap(
    ctx: &Ctx,
    sid: usize,
    what: &str,
    to: impl FnOnce(&Store) -> anyhow::Result<Swapped>,
) -> ApiResult {
    let mut w = ctx.write();
    let st = w.as_mut().ok_or_else(|| no_game(ctx))?;
    if !st.game.project() && !st.game.writable() {
        return Err(ApiError::bad(
            "A disc image can only be looked at. Extract the game to change it.",
        ));
    }
    let (files, values) = to(st)?;
    let what = What::new(what, stadiums::NAMES[sid]);
    let parts = parts_of(st, values.iter().map(|(key, _)| key.clone()))?;
    // the file first: it is refused when the game has no room for it
    undo::join(ctx, st, what.clone());
    let mut done = change_all(ctx, st, files, what.clone()).map(|_| ());
    let filed = done.is_ok();
    if filed {
        let before = undo::look(st, parts);
        done = park_copy::write(st, &values);
        undo::done(ctx, st, what, before);
    }
    undo::end_join(ctx, st);
    if let Err(e) = done {
        if filed {
            // half a copy is of no use
            undo::go(ctx, &mut w, Way::Undo).context("The park could not be put back")?;
        }
        return Err(e.into());
    }
    Resp::json(&serde_json::json!({ "ok": true }))
}
