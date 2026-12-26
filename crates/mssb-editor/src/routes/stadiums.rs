//! The seven stadiums: files, models and props (Python routes/stadiums.py), and what stands in
//! each.

use std::collections::BTreeSet;

use mssb_core::park_parts::{self, Drafts};
use mssb_core::stadiums;
use mssb_core::store::Store;
use mssb_core::values::Values;
use serde::Deserialize;

use super::edit::no_game;
use super::{digits_param, open};
use crate::ctx::Ctx;
use crate::http::{ApiError, ApiResult, Params, Req, Resp};
use crate::undo::{self, Part, What};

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

/// Runs a change of what stands in a park, which is one step for Undo.
fn change(
    ctx: &Ctx,
    st: &Store,
    sid: usize,
    kinds: &BTreeSet<String>,
    what: &str,
    f: impl FnOnce() -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    let mut parts = Vec::new();
    {
        let v = Values::open(&st.game, &st.layout)?;
        for key in park_parts::tables(&v, sid, kinds) {
            // in a decomp folder several of them are in one source file
            let part = v.source_of(&key)?.map_or(Part::Table(key), Part::File);
            if !parts.contains(&part) {
                parts.push(part);
            }
        }
    }
    let before = undo::look(st, parts);
    let result = f();
    // also after a failure: what was written until then can be taken back
    undo::done(ctx, st, What::new(what, stadiums::NAMES[sid]), before);
    result
}

#[derive(Deserialize)]
struct Save {
    stamp: String,
    #[serde(flatten)]
    drafts: Drafts,
}

pub fn post_parts(ctx: &Ctx, req: &Req, p: &Params) -> ApiResult {
    let sid = park(p)?;
    let body: Save = serde_json::from_slice(&req.body)
        .map_err(|e| ApiError::bad(format!("the changes could not be read: {e}")))?;
    // the write side: a change patches files other routes read
    let w = ctx.write();
    let st = w.as_ref().ok_or_else(|| no_game(ctx))?;
    let d = &body.drafts;
    let kinds = d.kinds.keys().chain(d.rules.keys()).cloned().collect();
    let what = match d.kinds.is_empty() {
        true => "Change how things behave in",
        false => "Change what stands in",
    };
    change(ctx, st, sid, &kinds, what, || {
        park_parts::save(&st.game, &st.layout, sid, &body.stamp, d)
    })?;
    show(st, sid)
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
