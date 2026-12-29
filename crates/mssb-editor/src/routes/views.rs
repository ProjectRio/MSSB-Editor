//! What the pages of animations, pose tracks, camera moves and code show.

use mssb_core::{camera, codeindex};
use serde_json::json;

use super::{entry, open};
use crate::ctx::Ctx;
use crate::http::{ApiError, ApiResult, Params, Req, Resp};

/// Who can show an animation or a pose track.
pub fn get_play(ctx: &Ctx, _req: &Req, p: &Params) -> ApiResult {
    let r = ctx.read();
    let st = open(ctx, &r)?;
    let e = entry(st, p.str("id"))?;
    let play = if e.kind == "anim" {
        st.play_bank(e)?
    } else {
        st.play_tracks(e)?
    };
    match play {
        Some(p) => Resp::json(&p),
        None => Err(ApiError::not_found("this file has no animations")),
    }
}

/// The camera's moves, and the scenes that use each.
pub fn get_camera(ctx: &Ctx, _req: &Req, p: &Params) -> ApiResult {
    let r = ctx.read();
    let st = open(ctx, &r)?;
    let e = entry(st, p.str("id"))?;
    let moves = camera::read(&st.data(e)?)
        .map_err(|_| ApiError::not_found("this file has no camera moves"))?;
    let ix = codeindex::load(&st.dolphin_id())?;
    Resp::json(&json!({ "commit": ix.commit, "moves": moves, "scenes": ix.scenes }))
}

/// The functions in a code module, by source file.
pub fn get_code(ctx: &Ctx, _req: &Req, p: &Params) -> ApiResult {
    let r = ctx.read();
    let st = open(ctx, &r)?;
    let e = entry(st, p.str("id"))?;
    let path = st.paths.get(&e.id).map_or("", String::as_str);
    let module = mssb_core::store::about::code_module(path)
        .ok_or_else(|| ApiError::not_found("this file is no code module"))?;
    let ix = codeindex::load(&st.dolphin_id())?;
    let files = ix.modules.get(module);
    Resp::json(&json!({
        "commit": ix.commit,
        "files": files.map_or(&[][..], Vec::as_slice),
    }))
}
