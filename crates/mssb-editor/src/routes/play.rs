//! Build and Play (Python routes/play.py).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use mssb_core::game::{current_game, Game, Layout};
use mssb_core::playtest::{
    build_project, edited_folder, emulator_state, needs_build, play, set_emulator,
    set_whole_emulator, LOG_LINES,
};
use mssb_core::{decomp, foldiso};
use serde_json::{json, Map, Value};

use crate::ctx::{Ctx, Job};
use crate::http::{ApiError, ApiResult, Params, Req, Resp};
use crate::routes::open;

/// One build or extraction at a time.
static BUILD: Mutex<Option<Arc<Job>>> = Mutex::new(None);

pub fn get_emulator(_ctx: &Ctx, _req: &Req, _p: &Params) -> ApiResult {
    Resp::json(&emulator_state())
}

/// The last ISO made of an extracted game, which Play can start.
static MADE: Mutex<Option<PathBuf>> = Mutex::new(None);

pub fn post_emulator(_ctx: &Ctx, req: &Req, _p: &Params) -> ApiResult {
    if let Some(on) = req.q("whole") {
        let st = set_whole_emulator(on == "1").map_err(|e| ApiError::bad(format!("{e:#}")))?;
        return Resp::json(&st);
    }
    let path = match req.q("path") {
        Some(p) if !p.is_empty() => p.to_string(),
        _ => req.body_text(),
    };
    let st = set_emulator(if path.is_empty() { None } else { Some(&path) })
        .map_err(|e| ApiError::bad(format!("{e:#}")))?;
    Resp::json(&st)
}

/// Plays the open game, or with `?made=1` the last ISO made of it.
pub fn post_play(ctx: &Ctx, req: &Req, _p: &Params) -> ApiResult {
    let mut game = current_game();
    let mut without_edits = false;
    if req.q("made") == Some("1") {
        let made = MADE.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let made = made.filter(|p| p.is_file());
        let made = made.ok_or_else(|| ApiError::bad("That ISO isn't there any more."))?;
        game = Game::detect(Some(&made), None);
    } else if game.layout == Layout::Iso && changed(ctx) {
        // the image is the original, and the edits are in the folder beside it
        match edited_folder(&game) {
            Some(folder) => game = folder,
            None => without_edits = true,
        }
    }
    let started = play(&game).map_err(|e| ApiError::bad(format!("{e:#}")))?;
    Resp::json(&json!({
        "pid": started.pid,
        "emulator": started.emulator.display().to_string(),
        "target": started.target.display().to_string(),
        "without_edits": without_edits,
    }))
}

fn changed(ctx: &Ctx) -> bool {
    let r = ctx.read();
    open(ctx, &r).is_ok_and(|st| st.changed().unwrap_or(false))
}

/// Whether Play has to build the open decomp folder first.
pub fn get_build_needed(_ctx: &Ctx, _req: &Req, _p: &Params) -> ApiResult {
    Resp::json(&json!({ "needed": needs_build(&current_game()) }))
}

pub fn post_build(ctx: &Ctx, _req: &Req, _p: &Params) -> ApiResult {
    let mut running = BUILD.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(j) = running.as_ref().filter(|j| j.running()) {
        if j.kind != "build" {
            return Err(ApiError::bad(
                "an ISO or an extraction is still being written",
            ));
        }
        return Resp::json(&json!({ "job": j.id }));
    }
    let game = current_game();
    if !game.project() {
        return Err(ApiError::bad("only a decomp folder can be built for now"));
    }
    let mut fields = Map::new();
    fields.insert("log".into(), json!([]));
    let job = ctx.jobs.start("build", fields, move |job| {
        let built = build_project(&game, |s| log_line(job, s))?;
        Ok(serde_json::to_value(built)?)
    });
    *running = Some(job.clone());
    Resp::json(&json!({ "job": job.id }))
}

/// Writes the open extracted game to an ISO, at the path in the body.
pub fn post_iso(ctx: &Ctx, req: &Req, _p: &Params) -> ApiResult {
    let mut running = BUILD.lock().unwrap_or_else(|e| e.into_inner());
    if running.as_ref().is_some_and(|j| j.running()) {
        return Err(ApiError::bad(
            "another ISO or an extraction is still being written",
        ));
    }
    let out = PathBuf::from(req.body_text().trim().trim_matches('"'));
    let ctx_ptr = crate::app_ctx();
    let job = ctx.jobs.start("iso", Map::new(), move |job| {
        // held to the end, so an edit waits and the ISO has no half of one
        let r = ctx_ptr.read();
        let st = r
            .as_ref()
            .ok_or_else(|| anyhow::Error::new(ctx_ptr.no_game()))?;
        let mut progress = |done: u64, total: u64| job.set_progress(done, total);
        let size = foldiso::write(&st.game, &out, &mut progress)?;
        *MADE.lock().unwrap_or_else(|e| e.into_inner()) = Some(out.clone());
        Ok(json!({ "iso": out.display().to_string(), "size": size }))
    });
    *running = Some(job.clone());
    Resp::json(&json!({ "job": job.id }))
}

/// Adds a line to a job's log and shows it as the job's note.
fn log_line(job: &Job, s: &str) {
    job.with_field("log", |v| {
        if let Value::Array(a) = v {
            a.push(json!(s));
            if a.len() > LOG_LINES {
                let drop = a.len() - LOG_LINES;
                a.drain(..drop);
            }
        }
    });
    if let Some((done, total)) = steps(s) {
        job.set_progress(done, total);
    }
    if !s.trim().is_empty() {
        job.set_note(s.trim());
    }
}

/// How far ninja is, from the `[3/120]` that its lines start with.
fn steps(line: &str) -> Option<(u64, u64)> {
    let (done, total) = line.strip_prefix('[')?.split_once(']')?.0.split_once('/')?;
    Some((done.trim().parse().ok()?, total.trim().parse().ok()?))
}

/// Extracts a disc image into the open decomp folder.
pub fn post_extract(ctx: &Ctx, req: &Req, _p: &Params) -> ApiResult {
    let mut running = BUILD.lock().unwrap_or_else(|e| e.into_inner());
    if running.as_ref().is_some_and(|j| j.running()) {
        return Err(ApiError::bad(
            "an ISO or an extraction is still being written",
        ));
    }
    let game = current_game();
    let root = match game.project_root() {
        Some(r) if game.takes_disc() => r.to_path_buf(),
        _ => return Err(ApiError::bad("open a copy of mssb-dtk first")),
    };
    let release = game.release;
    let disc = req.body_text().trim().trim_matches('"').to_string();
    if disc.is_empty() {
        return Err(ApiError::bad("choose your disc image"));
    }
    let ctx_ptr = crate::app_ctx();
    let mut fields = Map::new();
    fields.insert("log".into(), json!([]));
    let job = ctx.jobs.start("extract", fields, move |job| {
        decomp::extract(&root, release, Path::new(&disc), &mut |s| log_line(job, s))?;
        ctx_ptr.load_store();
        Ok(json!({}))
    });
    *running = Some(job.clone());
    Resp::json(&json!({ "job": job.id }))
}
