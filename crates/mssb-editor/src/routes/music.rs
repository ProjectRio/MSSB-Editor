//! Custom music: track status, install (as a job), restore (Python routes/music.py).

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use mssb_core::formats::SfxInfo;
use mssb_core::music;
use mssb_core::soundnames;
use mssb_core::store::Store;
use serde_json::{json, Map, Value};

use super::arg;
use super::sounds::is_demo;
use crate::ctx::Ctx;
use crate::http::{ApiError, ApiResult, Field, Params, Req, Resp};
use crate::undo::{self, Part, What};

const READ_ONLY: &str = "the game is read-only; extract it to a folder first";

pub fn get_music(ctx: &Ctx, _req: &Req, _p: &Params) -> ApiResult {
    // refreshing the disc's music entries changes the store, so this takes the write side
    let mut w = ctx.write();
    let st = w
        .as_mut()
        .ok_or_else(|| ApiError::from(anyhow::Error::new(ctx.no_game())))?;
    st.refresh_disc_entries();
    let disc: Vec<(String, u64, u64)> = st
        .entries
        .iter()
        .filter(|e| e.archive == "disc")
        .map(|e| {
            let base = e.name.rsplit('/').next().unwrap_or("").to_string();
            (base, e.id, e.size)
        })
        .collect();
    // a dict comprehension in Python: the last file of a name wins
    let mut disc_ids: HashMap<String, u64> = HashMap::new();
    let mut listing: BTreeMap<String, u64> = BTreeMap::new();
    for (base, id, size) in &disc {
        disc_ids.insert(base.clone(), *id);
        listing.insert(base.clone(), *size);
    }
    let root = music::game_root();
    let statuses = match &root {
        Some(r) => music::status(r)?,
        None => music::status_from_listing(&listing),
    };
    let mut tracks = serde_json::to_value(&statuses)?;
    let project = st.game.project();
    if let Value::Array(rows) = &mut tracks {
        // in a decomp folder a custom slot that is not on the disc can't take a song yet
        rows.retain(|row| !(project && flag(row, "custom") && !flag(row, "exists")));
        for row in rows.iter_mut() {
            let entry = row
                .get("file")
                .and_then(Value::as_str)
                .and_then(|f| disc_ids.get(f).copied());
            if let Value::Object(m) = row {
                m.insert("entry".into(), json!(entry));
            }
        }
    }
    let mut out = Map::new();
    out.insert(
        "root".into(),
        json!(root.as_ref().map(|r| r.display().to_string())),
    );
    out.insert("tracks".into(), tracks);
    out.insert("backends".into(), json!(music::backends().backends));
    out.insert("loops".into(), json!(loops(st)?));
    out.insert("songs".into(), json!(songs(st)?));
    Resp::json(&Value::Object(out))
}

/// The music that the game plays as a sound effect. A demo numbers its effects differently.
fn loops(st: &Store) -> anyhow::Result<Vec<Value>> {
    let mut out = Vec::new();
    if is_demo(st) {
        return Ok(out);
    }
    for &(symbol, label, plays) in music::tracks::LOOPS {
        for e in st.zzzz_entries().into_iter().filter(|e| e.kind == "musyx") {
            let fi = st.info(e)?;
            let mine = |f: &&SfxInfo| soundnames::effect(f.id).is_some_and(|x| x.symbol == symbol);
            let Some(f) = fi.sfx.iter().find(mine) else {
                continue;
            };
            // left and right are two samples next to each other
            let Some(&n) = f.streams.iter().min() else {
                continue;
            };
            let Some(a) = fi.audio.get(n) else { continue };
            let channels = f.streams.len().min(2);
            let taken = a.samples.div_ceil(14) as u64 * 8 * channels as u64;
            out.push(json!({
                "id": f.id, "label": label, "plays": plays, "entry": e.id, "sample": n,
                "stereo": channels == 2, "seconds": a.seconds, "rate": a.rate,
                "modified": st.changed_samples(e)?.contains(&n),
                "room": taken + st.sound_room(e)?,
            }));
            break;
        }
    }
    Ok(out)
}

/// The songs that the game plays from notes, with the ones a mod adds.
fn songs(st: &Store) -> anyhow::Result<Vec<Value>> {
    let mut out = Vec::new();
    for e in st.entries.iter().filter(|e| e.kind == "songs") {
        let (fi, names) = (st.info(e)?, st.song_names(e));
        let added = st.added.get(&e.id).map(|a| a.name.clone());
        let practice = st.paths.get(&e.id).is_some_and(|p| p.contains("practice"));
        let changed = match added {
            Some(_) => Vec::new(),
            None => st.changed_songs(e)?,
        };
        for (n, s) in fi.songs.iter().enumerate() {
            let label = match (&added, names.get(n)) {
                (Some(name), _) => name.clone(),
                (None, Some(name)) if practice => format!("{name}, in practice"),
                (None, Some(name)) => name.to_string(),
                (None, None) => format!("Song {}", n + 1),
            };
            out.push(json!({
                "entry": e.id, "n": n, "label": label, "seconds": s.seconds,
                "added": added.is_some(), "modified": changed.contains(&n),
            }));
        }
    }
    Ok(out)
}

/// A true or false field of a track's row.
fn flag(row: &Value, key: &str) -> bool {
    row.get(key).and_then(Value::as_bool).unwrap_or(false)
}

pub fn get_music_job(ctx: &Ctx, _req: &Req, p: &Params) -> ApiResult {
    let job = ctx
        .jobs
        .get(p.str("job_id"))
        .ok_or_else(|| ApiError::not_found("no such job"))?;
    Resp::json(&job.to_json())
}

pub fn post_root(ctx: &Ctx, req: &Req, _p: &Params) -> ApiResult {
    let path = arg(req, "path")
        .map(str::to_string)
        .unwrap_or_else(|| req.body_text());
    let root = music::set_game_root(Path::new(&path))?;
    ctx.load_store();
    Resp::json(&json!({ "root": root.display().to_string() }))
}

pub fn post_restore(ctx: &Ctx, req: &Req, _p: &Params) -> ApiResult {
    let track = arg(req, "track").unwrap_or("");
    check_track(track)?;
    let mut w = ctx.write();
    let st = w
        .as_mut()
        .ok_or_else(|| ApiError::from(anyhow::Error::new(ctx.no_game())))?;
    restore_track(ctx, st, track)?;
    Resp::json(&json!({ "ok": true }))
}

/// Makes a track silent.
pub fn post_silence(ctx: &Ctx, req: &Req, _p: &Params) -> ApiResult {
    let track = arg(req, "track").unwrap_or("");
    check_track(track)?;
    let root = music::game_root().ok_or_else(|| ApiError::bad(READ_ONLY))?;
    let mut w = ctx.write();
    let st = w
        .as_mut()
        .ok_or_else(|| ApiError::from(anyhow::Error::new(ctx.no_game())))?;
    let before = undo::look(st, vec![Part::Track(track.to_string())]);
    music::silence(&root, track)?;
    st.refresh_disc_entries();
    undo::done(ctx, st, What::new("Silence", track), before);
    Resp::json(&json!({ "ok": true }))
}

/// Puts a track's original back.
pub(super) fn restore_track(ctx: &Ctx, st: &mut Store, track: &str) -> Result<(), ApiError> {
    let root = music::game_root().ok_or_else(|| ApiError::bad(READ_ONLY))?;
    let before = undo::look(st, vec![Part::Track(track.to_string())]);
    music::restore(&root, track)?;
    st.refresh_disc_entries();
    undo::done(ctx, st, What::new("Restore", track), before);
    Ok(())
}

/// A track is a file name in the music folder, never a path.
fn check_track(track: &str) -> Result<(), ApiError> {
    if mssb_core::fst::usable_name(track) {
        return Ok(());
    }
    Err(ApiError::bad("pick a track"))
}

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// A name for the uploaded file in the temp folder (Python: zzzzdat_<uuid>_<name>).
pub(super) fn temp_name(file: &str) -> PathBuf {
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let base = Path::new(file)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    std::env::temp_dir().join(format!(
        "zzzzdat_{:x}{:x}{:x}_{base}",
        std::process::id(),
        nanos,
        seq
    ))
}

pub fn post_install(ctx: &Ctx, req: &Req, _p: &Params) -> ApiResult {
    let root = music::game_root().ok_or_else(|| ApiError::bad(READ_ONLY))?;
    let form = req.form()?;
    let track: Option<String> = match form.get("track").and_then(Field::text) {
        Some(t) if !t.is_empty() => Some(t.to_string()),
        _ => arg(req, "track").map(str::to_string),
    };
    check_track(track.as_deref().unwrap_or(""))?;
    let track_name = track.clone().unwrap_or_default();
    if mssb_core::game::current_game().project()
        && music::status(&root)?
            .iter()
            .any(|t| t.file == track_name && t.custom && !t.exists)
    {
        return Err(ApiError::bad(
            "This slot is not on the disc. Pick another track, or add the song with Add a file on the All files page.",
        ));
    }
    let (src, temporary) = match form.get("file") {
        Some(Field::File { name, data }) => {
            let src = temp_name(name);
            std::fs::write(&src, data).map_err(anyhow::Error::from)?;
            (src, true)
        }
        _ => {
            let path = form
                .get("path")
                .and_then(Field::text)
                .ok_or_else(|| ApiError::not_found("'path'"))?;
            let src = PathBuf::from(path);
            if !src.is_file() {
                return Err(ApiError::bad(format!("{} not found", src.display())));
            }
            (src, false)
        }
    };
    let ctx_ptr = crate::app_ctx();
    let mut fields = Map::new();
    fields.insert("track".into(), json!(track));
    let job = ctx.jobs.start("music-install", fields, move |job| {
        let run = || -> anyhow::Result<Value> {
            let mut progress =
                |done: usize, total: usize| job.set_progress(done as u64, total as u64);
            let part = vec![Part::Track(track_name.clone())];
            let before = ctx_ptr.read().as_ref().map(|st| undo::look(st, part));
            let r = music::install(&src, &root, &track_name, Some(&mut progress))?;
            // only now: encoding takes a while, and the page keeps reading the game
            if let Some(st) = ctx_ptr.write().as_mut() {
                st.refresh_disc_entries();
                let what = What::new("Replace", &track_name);
                undo::done(ctx_ptr, st, what, before.unwrap_or_default());
            }
            Ok(serde_json::to_value(r)?)
        };
        let out = run();
        if temporary {
            let _ = std::fs::remove_file(&src);
        }
        out
    });
    Resp::json(&json!({ "job": job.id }))
}
