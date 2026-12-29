//! A session of edits through the app's routes: change one of everything, look at each change,
//! undo them in another order, and compare every file of the game with how it was.
//!
//! Skips unless `MSSB_GAME` names a disc image of the American release. It extracts the disc into
//! a temporary folder (0.7 GB) and edits that copy. Run it in release:
//! `MSSB_GAME=... cargo test --release -p mssb-editor --test edit_and_undo`.

use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use mssb_core::game::{dump_iso, Game};
use mssb_editor::app_ctx;
use mssb_editor::http::{Req, Resp};
use mssb_editor::routes;
use serde_json::{json, Value};

fn send(method: &str, path: &str, ctype: &str, body: Vec<u8>) -> (u16, Vec<u8>) {
    let request = tauri::http::Request::builder()
        .method(method)
        .uri(path)
        .header("content-type", ctype)
        .body(body)
        .expect("a request");
    let r =
        routes::dispatch(app_ctx(), &Req::from_http(&request)).unwrap_or_else(|e| Resp::error(&e));
    (r.status, r.body)
}

fn get(path: &str) -> Vec<u8> {
    let (status, body) = send("GET", path, "", Vec::new());
    assert_eq!(status, 200, "{path}: {}", String::from_utf8_lossy(&body));
    body
}

fn get_json(path: &str) -> Value {
    serde_json::from_slice(&get(path)).unwrap()
}

fn post(path: &str, body: &Value) -> Value {
    let (status, out) = send("POST", path, "application/json", body.to_string().into());
    assert_eq!(status, 200, "{path}: {}", String::from_utf8_lossy(&out));
    serde_json::from_slice(&out).unwrap()
}

/// Sends a form with a file, as the page does.
fn upload(path: &str, fields: &[(&str, &str)], name: &str, file: &[u8]) -> (u16, Value) {
    let mut b = Vec::new();
    for (k, v) in fields {
        b.extend(
            format!("--XX\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n").bytes(),
        );
    }
    let head = format!(
        "--XX\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\n\r\n"
    );
    b.extend(head.bytes());
    b.extend(file);
    b.extend(b"\r\n--XX--\r\n");
    let (status, out) = send("POST", path, "multipart/form-data; boundary=XX", b);
    (status, serde_json::from_slice(&out).unwrap())
}

fn uploaded(path: &str, fields: &[(&str, &str)], name: &str, file: &[u8]) -> Value {
    let (status, out) = upload(path, fields, name, file);
    assert_eq!(status, 200, "{path}: {out}");
    out
}

/// One colour, so it survives the game's texture compression.
fn picture(w: u32, h: u32, colour: [u8; 4]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, w, h);
    enc.set_color(png::ColorType::Rgba);
    let mut wr = enc.write_header().unwrap();
    wr.write_image_data(&colour.repeat((w * h) as usize))
        .unwrap();
    wr.finish().unwrap();
    out
}

/// The size of a PNG and the colour in its middle.
fn middle(png_file: &[u8]) -> (u32, u32, [u8; 4]) {
    let mut d = png::Decoder::new(std::io::Cursor::new(png_file));
    d.set_transformations(
        png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
    );
    let mut r = d.read_info().unwrap();
    let mut px = vec![0; r.output_buffer_size().unwrap()];
    let i = r.next_frame(&mut px).unwrap();
    let n = i.color_type.samples();
    let at = ((i.height / 2 * i.width + i.width / 2) as usize) * n;
    let p = &px[at..at + n];
    let c = if n == 4 {
        [p[0], p[1], p[2], p[3]]
    } else {
        [p[0], p[0], p[0], p[1]]
    };
    (i.width, i.height, c)
}

fn near(a: [u8; 4], b: [u8; 4]) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 8)
}

/// A square wave.
fn sound(rate: u32, seconds: f64) -> Vec<u8> {
    let n = (f64::from(rate) * seconds) as u32;
    let mut w = b"RIFF".to_vec();
    w.extend((36 + n * 2).to_le_bytes());
    w.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    w.extend(rate.to_le_bytes());
    w.extend((rate * 2).to_le_bytes());
    w.extend(b"\x02\0\x10\0data");
    w.extend((n * 2).to_le_bytes());
    for i in 0..n {
        let v: i16 = if i / 40 % 2 == 0 { 9000 } else { -9000 };
        w.extend(v.to_le_bytes());
    }
    w
}

/// Every file of the game, except the originals the editor keeps.
fn files(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut todo = vec![root.to_path_buf()];
    while let Some(dir) = todo.pop() {
        for e in fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            if name.contains("backup") {
                continue;
            }
            if p.is_dir() {
                todo.push(p);
            } else {
                let mut b = Vec::new();
                fs::File::open(&p).unwrap().read_to_end(&mut b).unwrap();
                out.insert(p.strip_prefix(root).unwrap().to_path_buf(), b);
            }
        }
    }
    out
}

fn same_files(root: &Path, before: &BTreeMap<PathBuf, Vec<u8>>, when: &str) {
    let now = files(root);
    let names = |m: &BTreeMap<PathBuf, Vec<u8>>| m.keys().cloned().collect::<Vec<_>>();
    assert_eq!(names(before), names(&now), "{when}: the files");
    for (p, old) in before {
        let new = &now[p];
        assert!(
            new == old,
            "{when}: {} differs ({} bytes, was {})",
            p.display(),
            new.len(),
            old.len()
        );
    }
}

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn every_kind_of_edit_can_be_undone() {
    let Ok(iso) = std::env::var("MSSB_GAME") else {
        eprintln!("MSSB_GAME not set, skipping");
        return;
    };
    let tmp = Folder(std::env::temp_dir().join(format!("mssb_undo_{}", std::process::id())));
    let game = tmp.0.join("game");
    // the app reads these; this file has one test, so nothing else is running
    std::env::set_var("MSSB_EDITOR_HOME", tmp.0.join("home"));
    let image = Game::detect(Some(Path::new(&iso)), None);
    assert!(image.iso.is_some(), "MSSB_GAME has to be a disc image here");
    dump_iso(Some(&game), None, &mut |_| {}, None, Some(&image)).unwrap();
    std::env::set_var("MSSB_GAME", &game);

    let before = files(&game);
    let modified = || get_json("/api/modified");
    let nothing = |when: &str| {
        let m = modified();
        for k in ["ids", "edited", "tables", "clones"] {
            assert_eq!(m[k], json!([]), "{when}: {k}");
        }
    };
    nothing("at the start");
    let index = get_json("/api/index");
    let index = index["entries"].as_array().unwrap();
    let id_of = |path: &str| {
        let e = index.iter().find(|e| e["path"] == path);
        e.unwrap_or_else(|| panic!("no {path}"))["id"]
            .as_u64()
            .unwrap()
    };

    // a picture of the same size, then a bigger one, which moves the file
    let red = [200, 30, 40, 255];
    // the first file: tex/hand_and_glove_textures_vssituations.dat, a name that the European
    // version doesn't have
    let hands = 0;
    let tex = format!("/api/entry/{hands}/tex/0");
    uploaded(
        &format!("{tex}/replace"),
        &[],
        "a.png",
        &picture(64, 32, red),
    );
    let (w, h, c) = middle(&get(&format!("{tex}.png")));
    assert!((w, h) == (64, 32) && near(c, red), "{w}x{h} {c:?}");
    let green = [20, 180, 60, 255];
    let big = picture(256, 128, green);
    uploaded(&format!("{tex}/replace"), &[("resize", "1")], "a.png", &big);
    let (w, h, c) = middle(&get(&format!("{tex}.png")));
    assert!((w, h) == (256, 128) && near(c, green), "{w}x{h} {c:?}");

    // a character's model has a copy in audio memory, and both change
    let mario = id_of("char/mario/model.dat");
    let copy = id_of("aram/char/mario/model.dat");
    let size = middle(&get(&format!("/api/entry/{mario}/tex/2.png")));
    let shirt = picture(size.0, size.1, red);
    uploaded(
        &format!("/api/entry/{mario}/tex/2/replace"),
        &[],
        "b.png",
        &shirt,
    );
    let data = |id: u64| get(&format!("/api/entry/{id}/data"));
    assert_eq!(data(mario), data(copy));

    // a colour's textures are in its own model too, and the game uses the ones in audio memory
    let blue = id_of("char/toad_blue/model.dat");
    let skin = id_of("aram/char/toad_blue/textures.dat");
    let tex_of = |id: u64| format!("/api/entry/{id}/tex/0");
    let first = data(skin);
    let (w, h, _) = middle(&get(&format!("{}.png", tex_of(blue))));
    let replace = |id: u64, w: u32, h: u32, c: [u8; 4]| {
        let path = format!("{}/replace", tex_of(id));
        uploaded(&path, &[("resize", "1")], "c.png", &picture(w, h, c))
    };
    let textures = |id: u64, len: usize| data(id)[0x20..0x20 + len].to_vec();
    replace(blue, w, h, red);
    assert_ne!(data(skin), first);
    assert_eq!(data(skin), textures(blue, first.len()));
    replace(skin, w, h, green);
    assert_eq!(data(skin), textures(blue, first.len()));

    // larger ones need more room in every colour's model
    let red_toad = id_of("char/toad_red/model.dat");
    let shared = id_of("aram/char/toad_red/model.dat");
    let yellow = id_of("char/toad_yellow/model.dat");
    let sizes = || [red_toad, shared, yellow, blue].map(|id| data(id).len());
    let small = sizes();
    let old_pictures = get(&format!("{}.png", tex_of(red_toad)));
    replace(blue, w * 2, h * 2, green);
    let large = sizes();
    assert!(large.iter().zip(small).all(|(a, b)| *a > b), "{large:?}");
    assert_eq!(data(red_toad), data(shared));
    assert_eq!(get(&format!("{}.png", tex_of(red_toad))), old_pictures);
    assert!(large[2] >= large[1]);
    assert_eq!(data(skin), textures(blue, data(skin).len()));
    // one that is only larger can't go back alone
    let path = format!("/api/entry/{yellow}/restore");
    let (status, out) = send("POST", &path, "", Vec::new());
    let out = String::from_utf8_lossy(&out).into_owned();
    assert!(status == 400 && out.contains("toad_blue"), "{out}");
    assert_eq!(sizes(), large);
    // without the colour that needed it, the room goes
    post(&format!("/api/entry/{skin}/restore"), &json!({}));
    assert_eq!(data(skin), first);
    assert_eq!(sizes()[..3], small[..3]);
    // an edit of the first colour's own textures stays when a colour goes back
    replace(blue, w * 2, h * 2, green);
    replace(red_toad, w, h, red);
    assert_eq!(sizes(), large);
    let own = data(red_toad);
    post(&format!("/api/entry/{blue}/restore"), &json!({}));
    assert_eq!(data(skin), first);
    assert_eq!(data(red_toad), own);
    assert_eq!(data(shared), own);

    // practice has a fixed place for each low-detail model
    let far = id_of("char/shy_guy_red/model_lod.dat");
    let mut long = data(far);
    long.extend([0; 32]);
    let (status, out) = upload(&format!("/api/entry/{far}/replace"), &[], "l.dat", &long);
    assert!(
        status == 400 && out.to_string().contains("practice"),
        "{out}"
    );

    // text, longer than it was
    let menus = id_of("text/menus.dat");
    let longer = "A much longer name than before";
    post(
        &format!("/api/entry/{menus}/text"),
        &json!({"changes": {"8": longer}}),
    );
    assert!(get_json(&format!(
        "/api/text/search?q={}",
        longer.replace(' ', "%20")
    ))
    .to_string()
    .contains(longer));

    // it moves the game's code in memory, until the text is short enough again. Only codes for
    // the American version count on where that is
    let moved = get_json("/api/moved");
    let text = |n: usize| json!({"changes": {"8": longer[..longer.len() - n]}});
    let size = data(menus).len();
    let path = format!("/api/entry/{menus}/text");
    if get_json("/api/game")["version"] == "GYQE01" {
        assert_eq!(moved["files"][0]["id"], json!(menus));
        assert_eq!(moved["total"], json!(64), "{moved}");
        let letters = moved["letters"].as_u64().unwrap() as usize;
        post(&path, &text(letters - 1));
        assert_eq!(get_json("/api/moved")["letters"], json!(1));
        post(&path, &text(letters));
    }
    assert_eq!(get_json("/api/moved"), Value::Null);
    post(&path, &json!({"changes": {"8": ""}}));
    assert_eq!(get_json("/api/moved"), Value::Null);
    post(&path, &text(0));
    assert_eq!(data(menus).len(), size);

    // the stat table, as a file
    let stats = id_of("data/character_stats_and_lineups.dat");
    let mut table = data(stats);
    table[100] ^= 1;
    uploaded(&format!("/api/entry/{stats}/replace"), &[], "c.dat", &table);
    assert_eq!(data(stats), table);

    // a value in the code
    let tables = get_json("/api/tables");
    let tables = tables["tables"].as_array().unwrap();
    let (key, old) = tables
        .iter()
        .filter_map(|t| {
            let key = format!("/api/table?key={}", t["key"].as_str()?);
            let t = get_json(&key);
            let ok = t["editable"] == json!(true) && t["locked"] == json!([]);
            let v = t["values"][0]
                .as_f64()
                .filter(|v| (0.0..100.0).contains(v))?;
            ok.then_some((key, v))
        })
        .next()
        .expect("a table of numbers");
    let t = post(&key, &json!({"changes": {"0": old + 1.0}}));
    assert_eq!(t["values"][0].as_f64(), Some(old + 1.0), "{key}");

    // one picked by its name
    let named = tables
        .iter()
        .find(|t| t["name"] == "recordsCharacterToCharID")
        .expect("a table of characters");
    let named = format!("/api/table?key={}", named["key"].as_str().unwrap());
    let t = post(&named, &json!({"changes": {"0": "CHAR_ID_LUIGI"}}));
    assert_eq!(
        (&t["values"][0], &t["original"][0]),
        (&json!(1.0), &json!(0.0))
    );
    let t = post(&named.replace("table?", "table/restore?"), &json!({}));
    assert_eq!(t["values"], t["original"]);

    // what stands in a park: one Thwomp moved, one deleted, one added
    let castle = "/api/stadiums/1/parts";
    let castle_was = get_json(castle);
    let of = |p: &Value| p["kinds"][0]["parts"].as_array().unwrap().clone();
    let mut now = of(&castle_was);
    let count = now.len();
    now[0]["pos"] = json!([1.25, 10.0, -40.5]);
    now.remove(1);
    now.push(castle_was["kinds"][0]["new"].clone());
    for t in &mut now {
        t["from"] = t["row"].clone();
    }
    let edit = json!({"stamp": castle_was["stamp"], "kinds": {"thwomps": now}});
    let made = post(castle, &edit);
    let thwomps = of(&made);
    assert_eq!(thwomps.len(), count);
    assert_eq!(thwomps[0]["pos"], json!([1.25, 10.0, -40.5]));
    assert_eq!(thwomps[1]["pos"], of(&castle_was)[2]["pos"]);
    assert_eq!(thwomps[count - 1]["pos"], of(&castle_was)[0]["pos"]);
    // the same page again, which doesn't know of that
    let (status, out) = send("POST", castle, "", edit.to_string().into());
    let out = String::from_utf8_lossy(&out).into_owned();
    assert!(status == 400 && out.contains("has changed"), "{out}");
    let full = json!({"stamp": made["stamp"], "kinds": {"thwomps": vec![now[0].clone(); 11]}});
    let (status, out) = send("POST", castle, "", full.to_string().into());
    let out = String::from_utf8_lossy(&out).into_owned();
    assert!(status == 400 && out.contains("room for 10"), "{out}");

    // how a park behaves, with what stands in it: one step, and only this park's
    let jungle = "/api/stadiums/5/parts";
    let (jungle_was, garden_was) = (get_json(jungle), get_json("/api/stadiums/4/parts"));
    let mut klaptraps = jungle_was["kinds"].as_array().unwrap().iter();
    let klaptraps = klaptraps.find(|k| k["id"] == "klaptraps").unwrap();
    let mut klaptraps = klaptraps["parts"].as_array().unwrap().clone();
    for k in &mut klaptraps {
        k["from"] = k["row"].take();
        k["area"] = Value::Null;
    }
    let area = json!([[-10.0, -66.0], [-12.0, -57.0], [17.0, -58.0], [15.0, -49.0]]);
    klaptraps[1]["area"] = area.clone();
    let rules = json!({"bounce": {"up-first": 0.9, "wall": 0.55}, "klaptrap-slows": {"slow": 0.5}});
    let edit = json!({
        "stamp": jungle_was["stamp"], "kinds": {"klaptraps": klaptraps}, "rules": rules,
    });
    let made = post(jungle, &edit);
    let rule = |p: &Value, set: &str, id: &str| {
        let find = |v: &Value, id: &str| {
            let mut all = v.as_array().unwrap().iter();
            all.find(|x| x["id"] == id).unwrap().clone()
        };
        find(&find(&p["rules"], set)["rules"], id)["value"].clone()
    };
    assert_eq!(rule(&made, "bounce", "up-first"), json!(0.9));
    assert_eq!(rule(&made, "bounce", "wall"), json!(0.55));
    assert_eq!(rule(&made, "klaptrap-slows", "slow"), json!(0.5));
    let mut kinds = made["kinds"].as_array().unwrap().iter();
    let now = kinds.find(|k| k["id"] == "klaptraps").unwrap();
    assert_eq!(now["parts"][1]["area"], area);
    let garden = get_json("/api/stadiums/4/parts");
    assert_eq!(garden["rules"], garden_was["rules"]);
    // too much, and nothing is written
    let much = json!({"stamp": made["stamp"], "rules": {"bounce": {"up-first": 9.0, "wall": 0.1}}});
    let (status, out) = send("POST", jungle, "", much.to_string().into());
    let out = String::from_utf8_lossy(&out).into_owned();
    assert!(status == 400 && out.contains("from 0 to 2"), "{out}");
    assert_eq!(get_json(jungle), made);
    // only the ball's go back
    let back = post(&format!("{jungle}/restore"), &json!({"kinds": ["bounce"]}));
    assert_eq!(
        rule(&back, "bounce", "wall"),
        rule(&jungle_was, "bounce", "wall")
    );
    assert_eq!(rule(&back, "klaptrap-slows", "slow"), json!(0.5));

    // the fielders, who stand in the same places in every park
    let (first, other) = ("/api/stadiums/0/parts", "/api/stadiums/6/parts");
    let fielders = |park: &Value, id: &str| -> Value {
        let mut kinds = park["kinds"].as_array().unwrap().iter();
        kinds.find(|k| k["id"] == id).unwrap()["parts"].clone()
    };
    let was = get_json(first);
    let mut normal = fielders(&was, "fielders");
    let mut bunt = fielders(&was, "fielders-bunt");
    assert_eq!(normal.as_array().unwrap().len(), 9);
    let draft = |parts: &Value| -> Vec<Value> {
        let all = parts.as_array().unwrap().iter();
        all.map(|p| {
            json!({"from": p["row"], "pos": p["pos"], "rot": p["rot"], "scale": p["scale"],
                   "fields": {}})
        })
        .collect()
    };
    normal[3]["pos"] = json!([3.0, 0.0, -30.0]);
    normal[7]["pos"] = json!([20.0, 0.0, -45.0]);
    bunt[1]["pos"] = json!([-12.0, 0.0, -14.0]);
    let edit = json!({"stamp": was["stamp"],
        "kinds": {"fielders": draft(&normal), "fielders-bunt": draft(&bunt)}});
    post(first, &edit);
    let now = get_json(other);
    assert_eq!(fielders(&now, "fielders"), normal);
    assert_eq!(fielders(&now, "fielders-bunt"), bunt);
    let holding = fielders(&now, "fielders-before");
    assert_eq!(holding, fielders(&was, "fielders-before"));
    // the pitcher stays on the mound
    normal[0]["pos"] = json!([3.0, 0.0, -14.0]);
    let edit = json!({"stamp": get_json(first)["stamp"], "kinds": {"fielders": draft(&normal)}});
    let (status, out) = send("POST", first, "application/json", edit.to_string().into());
    let out = String::from_utf8_lossy(&out).into_owned();
    assert!(status == 400 && out.contains("mound"), "{out}");

    // a character's name, size, stats and profile, for two of its colours, in one step
    let wizard = "/api/roster/25/parts";
    let wizard_was = get_json(wizard);
    let edit = json!({
        "stamp": wizard_was["stamp"],
        "slots": {
            "33": {"values": {"pitch-far": 1.25}, "name": "Bob"},
            "34": {"values": {"size-match": 2, "reach-up": 2.35, "slide-long": 30},
                   "long_name": "Bob the Blue"},
        },
        "stats": [{"row": 34, "field": "speed", "value": 99},
                  {"row": 34, "field": "chemistry.0", "value": 100}],
        "profile": {"title": "Bob", "text": "Not a wizard.\n"},
    });
    let made = post(wizard, &edit);
    let undo = || get_json("/api/undo")["undo"].clone();
    assert_eq!(undo()["what"], "Change");
    assert_eq!(undo()["name"], "Magikoopa");
    let blue = &made["slots"]["34"];
    assert_eq!(blue["values"]["size-match"], json!(2.0));
    assert_eq!(blue["values"]["reach-up"], json!(2.35));
    assert_eq!(blue["values"]["slide-long"], json!(30.0));
    // one for all colours
    assert_eq!(blue["values"]["pitch-far"], json!(1.25));
    assert_eq!(blue["name"]["now"], "Magikoopa");
    assert_eq!(blue["long_name"]["now"], "Bob the Blue");
    assert_eq!(made["slots"]["33"]["name"]["now"], "Bob");
    assert_eq!(made["slots"]["33"]["values"]["size-match"], json!(1.2));
    assert_eq!(made["profile"]["title"]["now"], "Bob");
    assert_eq!(made["profile"]["text"]["now"], "Not a wizard.\n");
    let roster = wizard_was["stats"].as_u64().unwrap();
    let speed = |row: usize| {
        let all = get_json(&format!("/api/entry/{roster}/roster"));
        all["stats"][row]["speed"].clone()
    };
    assert_eq!((speed(34), speed(33)), (json!(99), json!(20)));
    post("/api/undo", &json!({}));
    assert_eq!(get_json(wizard), wizard_was);
    post("/api/redo", &json!({}));
    assert_eq!(get_json(wizard), made);
    // nothing of an edit is saved when a part of it can't be
    for wrong in [
        json!({"slots": {"34": {"values": {"size-match": 9}}}}),
        json!({"slots": {"34": {"values": {"size-match": 1}, "name": " "}}}),
        json!({"slots": {"0": {"values": {"size-match": 1}}}}),
        json!({"stats": [{"row": 0, "field": "speed", "value": 1}]}),
        json!({"stamp": wizard_was["stamp"], "slots": {"34": {"values": {"size-match": 1}}}}),
    ] {
        let mut edit = wrong;
        if edit["stamp"].is_null() {
            edit["stamp"] = made["stamp"].clone();
        }
        let (status, _) = send("POST", wizard, "", edit.to_string().into());
        assert_eq!(status, 400, "{edit}");
        assert_eq!(get_json(wizard), made);
    }
    // Restore takes the pictures and a copied character back too, and is one step
    let files_of = || get_json("/api/roster/25")["files"].clone();
    post(
        "/api/characters/clone?source=0&target=35&copy=1",
        &json!({}),
    );
    let model = files_of()[0]["entry"].as_u64().unwrap();
    let png = picture(64, 64, [200, 40, 40, 255]);
    uploaded(
        &format!("/api/entry/{model}/tex/1/replace"),
        &[],
        "t.png",
        &png,
    );
    // the files in the order of their numbers, not of their edits
    let sorted = || {
        let mut m = modified();
        for k in ["ids", "edited"] {
            let ids = m[k].as_array_mut().unwrap();
            ids.sort_by_key(|i| i.as_u64());
        }
        m
    };
    let changed = sorted();
    assert_eq!(changed["clones"].as_array().unwrap().len(), 1);
    let back = post("/api/roster/25/restore", &json!({}));
    assert_eq!(back, wizard_was);
    let left = modified();
    assert_eq!(left["clones"], json!([]));
    assert!(!left["ids"].as_array().unwrap().contains(&json!(model)));
    assert_eq!(undo()["what"], "Restore");
    post("/api/undo", &json!({}));
    assert_eq!(sorted(), changed);
    assert_eq!(get_json(wizard), made);
    post("/api/redo", &json!({}));
    assert_eq!(get_json(wizard), wizard_was);

    // the light, the fog and the dugouts of one park, in one step
    let palace = "/api/stadiums/2/parts";
    let (palace_was, garden_was) = (get_json(palace), get_json("/api/stadiums/4/parts"));
    let mut places = fielders(&palace_was, "dugouts");
    assert_eq!(places.as_array().unwrap().len(), 2);
    places[1]["pos"] = json!([31.0, 0.0, -2.5]);
    let look = json!({
        "fog": {"kind": 2, "colour": 0x336699, "start": 50, "end": 200},
        "sky": {"turn": 12, "sun-y": 150},
        "light-1": {"colour": 0xFF8040, "from": 90, "height": 45},
        "footprints": {"on": 0},
    });
    let edit =
        json!({"stamp": palace_was["stamp"], "rules": look, "kinds": {"dugouts": draft(&places)}});
    let made = post(palace, &edit);
    assert_eq!(fielders(&made, "dugouts"), places);
    for (set, rules) in look.as_object().unwrap() {
        for (id, want) in rules.as_object().unwrap() {
            let off = rule(&made, set, id).as_f64().unwrap() - want.as_f64().unwrap();
            assert!(off.abs() <= 0.1, "{set} {id}: {off}");
        }
    }
    assert_eq!(
        rule(&made, "light-2", "from"),
        rule(&palace_was, "light-2", "from")
    );
    let garden = get_json("/api/stadiums/4/parts");
    assert_eq!(garden["rules"], garden_was["rules"]);
    assert_eq!(
        fielders(&garden, "dugouts"),
        fielders(&garden_was, "dugouts")
    );
    // a kind of fog that there isn't
    let edit = json!({"stamp": made["stamp"], "rules": {"fog": {"kind": 3}}});
    let (status, out) = send("POST", palace, "", edit.to_string().into());
    assert_eq!(status, 400, "{}", String::from_utf8_lossy(&out));
    let all = ["fog", "sky", "light-1", "footprints", "dugouts"];
    let back = post(&format!("{palace}/restore"), &json!({ "kinds": all }));
    assert_eq!(back, palace_was);

    // its pictures in the menus: one goes back without the others
    let extras = get_json("/api/stadiums/2/extras");
    assert_eq!(extras["music"], "wario_h.adp");
    let pics = extras["pictures"].as_array().unwrap();
    assert_eq!(pics.len(), 8);
    let panoramas = pics[0]["entry"].as_u64().unwrap();
    let one = |n: usize| format!("/api/entry/{panoramas}/tex/{}", pics[n]["n"]);
    let changed =
        || get_json(&format!("/api/entry/{panoramas}/textures/changed"))["changed"].clone();
    let was = get(&format!("{}.png", one(0)));
    let png = picture(100, 40, [200, 40, 40, 255]);
    // the names of all parks have one palette, and only this name changes
    uploaded(&format!("{}/replace", one(0)), &[], "a.png", &png);
    assert_eq!(changed(), json!([pics[0]["n"]]));
    let first = get(&format!("{}.png", one(0)));
    uploaded(&format!("{}/replace?resize=1", one(4)), &[], "a.png", &png);
    let mut both = vec![pics[0]["n"].clone(), pics[4]["n"].clone()];
    both.sort_by_key(Value::as_u64);
    assert_eq!(changed(), json!(both));
    post(&format!("{}/restore", one(4)), &json!({}));
    assert_eq!(changed(), json!([pics[0]["n"]]));
    assert!(get(&format!("{}.png", one(0))) == first);
    post(&format!("{}/restore", one(0)), &json!({}));
    assert_eq!(changed(), json!([]));
    assert!(get(&format!("{}.png", one(0))) == was);
    // with its last picture back, the file is the original's again
    let ids = get_json("/api/modified")["ids"].clone();
    assert!(!ids.as_array().unwrap().contains(&json!(panoramas)));

    // silence, for each way that the game has music and sounds
    let quiet = |wav: &[u8]| wav[44..].iter().all(|b| *b == 0);
    let park = extras["sounds"].as_u64().unwrap();
    let music = get_json("/api/music");
    let wario = music["tracks"].as_array().unwrap().iter();
    let wario = wario.clone().find(|t| t["file"] == "wario_h.adp").unwrap()["entry"].clone();
    let short = music["songs"].as_array().unwrap()[0].clone();
    let short = format!("/api/entry/{}/song/{}", short["entry"], short["n"]);
    for (heard, silence, restore) in [
        (
            format!("/api/entry/{park}/audio/0.wav"),
            format!("/api/entry/{park}/audio/0/silence"),
            format!("/api/entry/{park}/audio/0/restore"),
        ),
        (
            format!("{short}.wav"),
            format!("{short}/silence"),
            format!("{short}/restore"),
        ),
        (
            format!("/api/entry/{wario}/audio/0.wav"),
            "/api/music/silence?track=wario_h.adp".into(),
            "/api/music/restore?track=wario_h.adp".into(),
        ),
    ] {
        let was = get(&heard);
        assert!(!quiet(&was), "{heard}");
        post(&silence, &json!({}));
        assert!(quiet(&get(&heard)), "{silence}");
        post("/api/undo", &json!({}));
        assert!(get(&heard) == was, "{silence} undone");
        post("/api/redo", &json!({}));
        post(&restore, &json!({}));
        assert!(get(&heard) == was, "{restore}");
    }

    // the fence of a park with two files, saved in one step with how the ball plays there
    let yoshi = "/api/stadiums/3/parts";
    let line = "/api/stadiums/3/fence";
    let line_was = get_json(line);
    let parks: Vec<u64> = serde_json::from_value(line_was["files"].clone()).unwrap();
    assert_eq!(parks.len(), 2);
    let old: Vec<_> = parks.iter().map(|f| data(*f)).collect();
    let moves = line_was["points"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| match p["free"] == true {
            true => json!({"out": 4.0, "lift": 3.0}),
            false => json!({"out": 0.0, "lift": 0.0}),
        });
    let moves: Vec<Value> = moves.collect();
    let surfaces = line_was["stretches"].as_array().unwrap().iter();
    let surfaces: Vec<Value> = surfaces.map(|s| s["surface"].clone()).collect();
    let bend = json!({
        "stamp": line_was["stamp"], "points": moves, "surfaces": surfaces, "picture": true,
    });
    assert_eq!(post(&format!("{line}/check"), &bend)["problems"], json!([]));
    let edit = json!({
        "stamp": get_json(yoshi)["stamp"], "fence": bend, "rules": {"bounce": {"wall": 0.6}},
    });
    assert_eq!(rule(&post(yoshi, &edit), "bounce", "wall"), json!(0.6));
    let last = get_json("/api/undo")["undo"].clone();
    assert!(last.to_string().contains("Yoshi Park"), "{last}");
    // one step takes both back, and one brings them again
    post("/api/undo", &json!({}));
    assert_eq!(get_json(line), line_was);
    let wall = |p: &Value| rule(p, "bounce", "wall");
    assert_ne!(wall(&get_json(yoshi)), json!(0.6));
    post("/api/redo", &json!({}));
    assert_eq!(wall(&get_json(yoshi)), json!(0.6));
    let now = get_json(line);
    for (p, want) in now["points"].as_array().unwrap().iter().zip(&moves) {
        for way in ["out", "lift"] {
            let off = p[way].as_f64().unwrap() - want[way].as_f64().unwrap();
            assert!(off.abs() < 0.02, "{p} should be {want}");
        }
    }
    for (f, old) in parks.iter().zip(&old) {
        assert_ne!(data(*f), *old);
    }
    // the same page again, which doesn't know of that
    let (status, _) = send("POST", yoshi, "", edit.to_string().into());
    assert_eq!(status, 400);
    post(&format!("{line}/restore"), &json!({}));
    for (f, old) in parks.iter().zip(&old) {
        assert_eq!(data(*f), *old);
    }
    post(
        yoshi,
        &json!({"stamp": get_json(yoshi)["stamp"], "fence": {
            "stamp": get_json(line)["stamp"], "points": moves, "surfaces": surfaces, "picture": false,
        }}),
    );

    // a park replaced with a copy of another, whose fence moves like its own (one that fits
    // into its place, so that nothing is added to ZZZZ.dat)
    {
        let file = id_of("stadium/bowsers_castle.dat");
        let swap = "/api/stadiums/1/copy";
        let line = "/api/stadiums/1/fence";
        let (file_was, line_was) = (data(file), get_json(line));
        let tables = || get_json("/api/modified")["tables"].clone();
        let tables_was = tables();
        post(swap, &json!({"from": 5}));
        let copied = data(file);
        assert_ne!(copied, file_was);
        assert_ne!(tables(), tables_was);
        let now = get_json(line);
        assert_eq!(now["copy_of"], json!("DK Jungle"));
        assert_eq!(now["changed"], json!(false));
        assert!(now["slot"].as_array().unwrap().len() > 8);
        let points = now["points"].as_array().unwrap().iter();
        let moves = points.map(|p| match p["free"] == true {
            true => json!({"out": 5.0, "lift": 1.0}),
            false => json!({"out": 0.0, "lift": 0.0}),
        });
        let kinds = now["stretches"].as_array().unwrap().iter();
        let bend = json!({
            "stamp": now["stamp"], "points": moves.collect::<Vec<_>>(),
            "surfaces": kinds.map(|s| s["surface"].clone()).collect::<Vec<_>>(), "picture": true,
        });
        let parts = "/api/stadiums/1/parts";
        post(
            parts,
            &json!({"stamp": get_json(parts)["stamp"], "fence": bend}),
        );
        let bent = get_json(line);
        assert_eq!(bent["copy_of"], json!("DK Jungle"));
        assert_eq!(bent["changed"], json!(true));
        // the fence of the copied park, not of the one that was here
        post(&format!("{line}/restore"), &json!({}));
        assert_eq!(get_json(line)["points"], now["points"]);
        assert_eq!(get_json(line)["changed"], json!(false));
        for _ in 0..3 {
            post("/api/undo", &json!({}));
        }
        assert_eq!(data(file), file_was);
        assert_eq!((get_json(line), tables()), (line_was, tables_was.clone()));
        post("/api/redo", &json!({}));
        assert_eq!(data(file), copied);
        post(&format!("{swap}/restore"), &json!({}));
        assert_eq!((data(file), tables()), (file_was, tables_was));
        let (status, _) = send("POST", swap, "", json!({"from": 6}).to_string().into());
        assert_eq!(status, 400);
    }

    menu_pictures();

    // a model from its own export, twice: the file must not grow each time
    let park = id_of("stadium/mario_stadium.dat");
    let field = format!("/api/entry/{park}/model/3");
    assert_eq!(get_json(&format!("{field}/replace"))["why"], Value::Null);
    let glb = get(&format!("{field}.glb"));
    let out = uploaded(&format!("{field}/replace"), &[], "park.glb", &glb);
    assert_eq!(out["model"]["notes"], json!([]), "{out}");
    let once = data(park);
    uploaded(&format!("{field}/replace"), &[], "park.glb", &glb);
    assert_eq!(data(park), once);
    // and from the export of the new model
    let glb = get(&format!("{field}.glb"));
    let out = uploaded(&format!("{field}/replace"), &[], "park.glb", &glb);
    assert_eq!(out["model"]["notes"], json!([]), "{out}");
    // its walls and ground, twice, beside the new model
    let path = format!("/api/entry/{park}/collision");
    let glb = get(&format!("{path}.glb"));
    let out = uploaded(&format!("{path}/replace"), &[], "walls.glb", &glb);
    assert_eq!(out["collision"]["notes"], json!([]), "{out}");
    let both = data(park);
    assert_ne!(both, once);
    uploaded(&format!("{path}/replace"), &[], "walls.glb", &glb);
    assert_eq!(data(park), both);
    let (status, out) = upload(&format!("{path}/replace"), &[], "w.glb", b"glTF, or not");
    assert_eq!(status, 400, "{out}");
    let songs = id_of("audio/sequenced_songs.dat");
    song_from_midi(songs);
    // a park that is too large for the game's memory
    let mut large = once.clone();
    large.resize(2_600_000, 0);
    let (status, out) = upload(&format!("/api/entry/{park}/replace"), &[], "f.dat", &large);
    assert_eq!(status, 400, "{out}");
    let why = out["error"].as_str().unwrap();
    assert!(why.contains("unpacked: 2,600,000 bytes"), "{why}");
    // a match sets memory aside by the largest character
    let mut large = data(mario);
    large.resize(400_000, 0);
    let (status, out) = upload(&format!("/api/entry/{mario}/replace"), &[], "f.dat", &large);
    assert_eq!(status, 400, "{out}");
    let why = out["error"].as_str().unwrap();
    assert!(
        why.contains("char/mario/model.dat is too large for a match"),
        "{why}"
    );
    post(&format!("/api/entry/{park}/restore"), &json!({}));

    // a sound effect and a music track
    let group = 30;
    // the list of changes calls sounds and music what their pages call them
    let names = get_json("/api/catalog")["names"].clone();
    let named = |w: &str| names.as_object().unwrap().values().any(|n| n == w);
    assert!(named("Common sounds") && named("Mario Stadium - sounds"));
    assert!(named("Mario Stadium - music"));
    let was = get(&format!("/api/entry/{group}/audio/0.wav"));
    let wav = sound(16000, 0.1);
    uploaded(
        &format!("/api/entry/{group}/audio/0/replace"),
        &[],
        "d.wav",
        &wav,
    );
    assert_ne!(get(&format!("/api/entry/{group}/audio/0.wav")), was);
    // the menus' music is a sound effect that repeats
    let loop_of = || {
        let music = get_json("/api/music");
        let loops = music["loops"].as_array().unwrap();
        assert_eq!(loops.len(), 4);
        loops.iter().find(|l| l["id"] == 484).unwrap().clone()
    };
    let menu = loop_of();
    assert_eq!(menu["label"], "Main menu");
    assert_eq!(
        (&menu["stereo"], &menu["modified"]),
        (&json!(true), &json!(false))
    );
    let sample = format!("/api/entry/{}/audio/{}", menu["entry"], menu["sample"]);
    uploaded(
        &format!("{sample}/replace"),
        &[("stereo", "1")],
        "m.wav",
        &sound(32000, 2.0),
    );
    let now = loop_of();
    assert_eq!(now["modified"], json!(true));
    // a shorter one leaves as much room as there was, but for padding
    let room = |l: &Value| l["room"].as_u64().unwrap();
    assert!(room(&now).abs_diff(room(&menu)) <= 64, "{now} {menu}");
    post(&format!("{sample}/restore?stereo=1"), &json!({}));
    assert_eq!(loop_of(), menu);

    let music = get_json("/api/music");
    let song = |n: u64| {
        let music = get_json("/api/music");
        let mut all = music["songs"].as_array().unwrap().clone().into_iter();
        all.find(|s| s["entry"] == json!(songs) && s["n"] == json!(n))
            .unwrap()
    };
    assert_eq!(
        (&song(3)["modified"], &song(2)["modified"]),
        (&json!(true), &json!(false))
    );
    post(&format!("/api/entry/{songs}/song/3/restore"), &json!({}));
    assert_eq!(song(3)["modified"], json!(false));
    song_from_midi(songs);
    let track = music["tracks"].as_array().unwrap()[0]["file"]
        .as_str()
        .unwrap()
        .to_string();
    let job = uploaded(
        "/api/music/install",
        &[("track", &track)],
        "e.wav",
        &sound(32000, 1.0),
    );
    let job = format!("/api/job/{}", job["job"].as_str().unwrap());
    let state = loop {
        let j = get_json(&job);
        if j["state"] != "running" {
            break j;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    assert_eq!(state["state"], "done", "{state}");
    let named = |m: &BTreeMap<PathBuf, Vec<u8>>| {
        let p = m.keys().find(|p| p.ends_with(&track)).expect("the track");
        m[p].clone()
    };
    assert_ne!(named(&files(&game)), named(&before));

    // what can't be done changes nothing
    let now = files(&game);
    let mut huge = data(copy);
    // noise, so that packing it doesn't make it smaller
    huge.extend((0..3u32 << 20).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8));
    let (status, out) = upload(&format!("/api/entry/{copy}/replace"), &[], "f.dat", &huge);
    assert_eq!(status, 400, "{out}");
    let (status, out) = upload(&format!("{tex}/replace"), &[], "g.png", b"not a picture");
    assert_eq!(status, 400, "{out}");
    same_files(&game, &now, "after refused edits");

    let edited = modified()["edited"].clone();
    for id in [hands, mario, copy, menus, stats, group] {
        assert!(
            edited.as_array().unwrap().contains(&json!(id)),
            "{id} in {edited}"
        );
    }

    // the Undo button, all the way back and forward again
    let all = |ids: &Value| -> BTreeMap<u64, Vec<u8>> {
        let ids = ids.as_array().unwrap().iter().map(|i| i.as_u64().unwrap());
        ids.map(|i| (i, data(i))).collect()
    };
    let made = all(&edited);
    let value = |k: &str| get_json(k)["values"].clone();
    let song = |m: &BTreeMap<PathBuf, Vec<u8>>| named(m);
    let steps = |way: &str| {
        let mut n = 0;
        while !get_json("/api/undo")[way].is_null() {
            post(&format!("/api/{way}"), &json!({}));
            n += 1;
        }
        n
    };
    let numbers = value(&key);
    let n = steps("undo");
    assert!(n > 20, "{n} steps");
    nothing("after pressing Undo");
    same_files(&game, &before, "after pressing Undo");
    assert_eq!(steps("redo"), n);
    assert_eq!(modified()["edited"], edited);
    for (id, was) in &made {
        assert!(data(*id) == *was, "{id} after pressing Redo");
    }
    assert_eq!(value(&key), numbers);
    assert_eq!(song(&files(&game)), song(&now));

    // what another program did since then is not undone
    let last = get_json("/api/undo")["undo"].clone();
    assert_eq!(last["name"], json!(track), "{last}");
    let at = |m: &BTreeMap<PathBuf, Vec<u8>>| {
        let p = m.keys().find(|p| p.ends_with(&track)).expect("the track");
        game.join(p)
    };
    let mine = song(&now);
    fs::write(at(&now), &mine[..mine.len() / 2]).unwrap();
    let (status, out) = send("POST", "/api/undo", "", Vec::new());
    let out = String::from_utf8_lossy(&out).into_owned();
    assert!(status == 400 && out.contains(&track), "{out}");
    assert_eq!(song(&files(&game)).len(), mine.len() / 2);
    fs::write(at(&now), &mine).unwrap();

    // undone in another order than made
    let restore = |id: u64| post(&format!("/api/entry/{id}/restore"), &json!({}));
    restore(mario);
    restore(red_toad);
    post(&key.replace("table?", "table/restore?"), &json!({}));
    let all: Vec<_> = ["fielders", "fielders-bunt"].into();
    post(&format!("{other}/restore"), &json!({ "kinds": all }));
    let back = post(&format!("{castle}/restore"), &json!({"kinds": ["thwomps"]}));
    assert_eq!(back["kinds"], castle_was["kinds"]);
    // the rules about a kind go back with it
    let back = post(
        &format!("{jungle}/restore"),
        &json!({"kinds": ["klaptraps"]}),
    );
    assert_eq!(back, jungle_was);
    assert_eq!(post(&format!("{line}/restore"), &json!({})), line_was);
    post(&format!("{yoshi}/restore"), &json!({"kinds": ["bounce"]}));
    restore(hands);
    post(&format!("/api/music/restore?track={track}"), &json!({}));
    restore(group);
    restore(menus);
    restore(stats);
    restore(songs);
    nothing("after the undo");
    same_files(&game, &before, "after the undo");

    // one character in another's place
    let slots = |s: usize, t: usize| format!("/api/characters/clone?source={s}&target={t}");
    post(&slots(2, 30), &json!({}));
    assert_eq!(modified()["clones"].as_array().unwrap().len(), 1);
    post("/api/characters/restore?target=30", &json!({}));
    nothing("after undoing the clone");
    same_files(&game, &before, "after undoing the clone");

    // the same with the buttons, with a changed file of the clone's own
    post(&slots(2, 30), &json!({}));
    // a clone has files of its own, but none is edited yet
    assert_eq!(modified()["edited"], json!([]));
    let own = modified()["ids"].as_array().unwrap().clone();
    let copy = own.iter().filter_map(Value::as_u64).find(|id| {
        let e = get_json(&format!("/api/entry/{id}"));
        e["textures"].as_array().is_some_and(|t| !t.is_empty())
    });
    let copy = copy.expect("a copied file with textures");
    let (w, h, _) = middle(&get(&format!("{}.png", tex_of(copy))));
    replace(copy, w, h, red);
    let changed = data(copy);
    assert_eq!(modified()["edited"], json!([copy]));
    post("/api/characters/restore?target=30", &json!({}));
    nothing("after undoing the second clone");
    post("/api/undo", &json!({}));
    assert_eq!(modified()["clones"].as_array().unwrap().len(), 1);
    assert_eq!(data(copy), changed);
    post("/api/undo", &json!({}));
    assert_ne!(data(copy), changed);
    post("/api/undo", &json!({}));
    nothing("after pressing Undo on the clone");
    same_files(&game, &before, "after pressing Undo on the clone");
    post("/api/redo", &json!({}));
    post("/api/redo", &json!({}));
    assert_eq!(data(copy), changed);
    post("/api/redo", &json!({}));
    nothing("after pressing Redo to the end");

    // extracting the disc again keeps an edited file, whatever its size, and adds a missing one
    let music = game.join("files/snd/my_snd_h");
    let (mine, gone) = (music.join("toy_h.adp"), music.join("result_h.adp"));
    fs::write(&mine, b"mine").unwrap();
    fs::remove_file(&gone).unwrap();
    dump_iso(Some(&game), None, &mut |_| {}, None, Some(&image)).unwrap();
    assert_eq!(fs::read(&mine).unwrap(), b"mine");
    assert!(gone.is_file());
}

/// A character's pictures in the menus, which are in files of all characters.
fn menu_pictures() {
    let all = |cid: usize| {
        let all = get_json(&format!("/api/roster/{cid}/pictures"));
        all["pictures"].as_array().unwrap().clone()
    };
    let one = |cid: usize, slot: usize, id: &str| {
        let mut all = all(cid).into_iter();
        all.find(|p| p["slot"] == json!(slot) && p["id"] == json!(id))
            .unwrap()
    };
    let places = |p: &Value| -> Vec<String> {
        let all = p["places"].as_array().unwrap().iter();
        all.map(|x| format!("/api/entry/{}/tex/{}.png", x["entry"], x["n"]))
            .collect()
    };
    let changed = |cid: usize| -> Vec<Value> {
        let all = all(cid).into_iter();
        all.filter(|p| p["changed"] == json!(true))
            .map(|p| json!([p["slot"], p["id"]]))
            .collect()
    };
    let modified = || get_json("/api/modified");
    let before = modified();
    let of = |cid: usize, slot: usize, id: &str| format!("/api/roster/{cid}/picture/{slot}/{id}");
    let blue = [30, 60, 200, 255];
    // Toad's side face is in three files
    let side = one(13, 13, "side");
    assert_eq!(places(&side).len(), 3);
    let path = of(13, 13, "side");
    let made = picture(100, 100, blue);
    let out = uploaded(&format!("{path}/replace"), &[], "a.png", &made);
    assert_eq!(out["source_width"], json!(100));
    for p in places(&side) {
        let (w, h, c) = middle(&get(&p));
        assert!((w, h) == (50, 50) && near(c, blue), "{p}: {w}x{h} {c:?}");
    }
    // the names share a palette, so the others must keep theirs. The file must not grow either:
    // the game keeps it below its code, which would move
    let peach = get(&places(&one(4, 4, "name"))[0]);
    let name = of(13, 13, "name");
    let place = get_json("/api/moved");
    let made = picture(111, 18, blue);
    uploaded(&format!("{name}/replace"), &[], "a.png", &made);
    assert_eq!(get(&places(&one(4, 4, "name"))[0]), peach);
    assert_eq!(changed(13), [json!([13, "name"]), json!([13, "side"])]);
    let (_, _, c) = middle(&get(&places(&one(13, 13, "name"))[0]));
    assert_eq!(c, [255, 255, 255, 255]);
    let luigi = of(1, 1, "name");
    uploaded(&format!("{luigi}/replace"), &[], "a.png", &made);
    assert_eq!(get_json("/api/moved"), place);
    post("/api/undo", &json!({}));
    // nor when they are replaced on the file's own page, where one that needs colours still gets a
    // palette, and the page of the game says that it moves the code
    if get_json("/api/game")["version"] == "GYQE01" {
        let file = one(1, 1, "name")["places"][0]["entry"].clone();
        let size = || get(&format!("/api/entry/{file}/data")).len();
        let was = size();
        let replace = |n: usize| {
            let path = format!("/api/entry/{file}/tex/{n}/replace");
            uploaded(&path, &[], "a.png", &made)["texture"]["shades_lost"].clone()
        };
        assert_eq!([replace(1), replace(2)], [json!(true), json!(true)]);
        assert_eq!(size(), was);
        assert_eq!(get_json("/api/moved"), place);
        assert_eq!([replace(83), replace(84)], [json!(false), json!(false)]);
        assert_ne!(get_json("/api/moved"), place);
        // once they are back, the names that are still changed don't keep the file longer
        for n in [84, 83] {
            post(&format!("/api/entry/{file}/tex/{n}/restore"), &json!({}));
        }
        assert_eq!(get_json("/api/moved"), place);
        assert_eq!(size(), was);
        assert!([1, 2].iter().all(|&c| !changed(c).is_empty()));
        (0..6).for_each(|_| drop(post("/api/undo", &json!({}))));
        assert_eq!(get_json("/api/moved"), place);
    }
    assert_eq!(changed(4), Vec::<Value>::new());
    post(&format!("{name}/restore"), &json!({}));
    assert_eq!(changed(13), [json!([13, "side"])]);
    // and the three files are one step for Undo
    post("/api/undo", &json!({}));
    post("/api/undo", &json!({}));
    post("/api/undo", &json!({}));
    assert_eq!(changed(13), Vec::<Value>::new());
    assert_eq!(modified(), before);
    (0..3).for_each(|_| drop(post("/api/redo", &json!({}))));
    assert_eq!(changed(13), [json!([13, "side"])]);
    post(&format!("{path}/restore"), &json!({}));
    assert_eq!(modified(), before);
    let restore = format!("{path}/restore");
    assert_eq!(send("POST", &restore, "", Vec::new()).0, 400);
    let (status, _) = upload(
        &format!("{}/replace", of(13, 0, "side")),
        &[],
        "a.png",
        &made,
    );
    assert_eq!(status, 400);
}

/// A song from its own MIDI file, with a loop.
fn song_from_midi(songs: u64) {
    let imported = |n: usize| {
        let song = format!("/api/entry/{songs}/song/{n}");
        let mid = get(&format!("{song}.mid"));
        let plan = uploaded(&format!("{song}/plan"), &[], "a.mid", &mid);
        assert_eq!(plan["notes"], json!([]), "{plan}");
        let mut settings = plan["settings"].clone();
        settings["repeat"] = json!({"at": [4, 8]});
        let settings = settings.to_string();
        let fields = [("settings", &*settings)];
        upload(&format!("{song}/import"), &fields, "a.mid", &mid)
    };
    let (status, out) = imported(3);
    assert_eq!(status, 200, "{out}");
    let song = format!("/api/entry/{songs}/song/3");
    let mid = get(&format!("{song}.mid"));
    let plan = uploaded(&format!("{song}/plan"), &[], "a.mid", &mid);
    assert_eq!(plan["repeat"], json!([4.0, 8.0]));
    assert_eq!(plan["original_repeat"], Value::Null);
    // the game would wait for this one to end
    let (status, out) = imported(8);
    assert_eq!(status, 400, "{out}");
    let (status, out) = upload(&format!("{song}/plan"), &[], "a.mid", b"MThd, or not");
    assert_eq!(status, 400, "{out}");
}
