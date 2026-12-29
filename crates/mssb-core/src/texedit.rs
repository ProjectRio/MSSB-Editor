//! Port of zzzzdat/texedit.py.
//!
//! Replace one texture inside an entry's decompressed bytes.
//!
//! The new image is written *in place* by default: same width, height, GX
//! format, mip count and palette size as the original, so every offset in the
//! texture table and in the sections around it stays valid. With `resize` the
//! texture takes the image's own size instead and the table and container are
//! rebuilt around it (see `rebase`). Anything else in the file is untouched,
//! which keeps this safe for the shared-data and odd-padding layouts seen in
//! the archive (some records point at the same pixels, some tables leave
//! gaps). The image is resampled to the original size when it differs; mip
//! levels are regenerated with a box filter.

use std::collections::HashMap;

use anyhow::{anyhow, bail, Result};
use serde_json::{json, Value};

use crate::formats::{FileInfo, Section, Texture};
use crate::gx::{self, Rgba};
use crate::{formats, image, rebase};

/// Pixel data for every level, the TLUT bytes (if any), the summary and the pixel size.
pub type EncodedTexture = (Vec<u8>, Option<Vec<u8>>, Replaced, usize);

/// What a replacement wrote, as the editor reports it.
#[derive(Debug, Clone, PartialEq)]
pub struct Replaced {
    /// index into `FileInfo::all_textures()`
    pub n: usize,
    pub width: usize,
    pub height: usize,
    pub fmt: String,
    /// base level plus mips
    pub levels: usize,
    /// the image's size before any resampling
    pub source_size: (usize, usize),
    pub resized: bool,
    /// colours used, 0 for direct formats
    pub palette: usize,
    /// bytes of the encoding the table has no room for (see `reserved_span`)
    pub truncated: usize,
    /// the texture kept a palette it shares, which lacks shades that the image has
    pub shades_lost: bool,
}

impl Replaced {
    /// The same keys as Python's `Replaced.as_dict`.
    pub fn as_dict(&self) -> Value {
        json!({
            "n": self.n,
            "width": self.width,
            "height": self.height,
            "fmt": self.fmt,
            "levels": self.levels,
            "source_width": self.source_size.0,
            "source_height": self.source_size.1,
            "resized": self.resized,
            "palette": self.palette,
            "truncated": self.truncated,
            "shades_lost": self.shades_lost,
        })
    }
}

/// (w, h) of the base level and each mip level stored after it.
pub fn level_dims(t: &Texture) -> Vec<(usize, usize)> {
    let mut dims = Vec::new();
    let (mut w, mut h) = (t.width, t.height);
    for _ in 0..=t.mips {
        dims.push((w, h));
        w = (w / 2).max(1);
        h = (h / 2).max(1);
    }
    dims
}

/// How many bytes the file reserves from relative offset `at` in this
/// texture's table before the next record's data or palette starts. Some
/// tables allocate less than the block-rounded size (the last block row of
/// an odd-sized C8 image overlaps the next texture), so writes are capped.
///
/// Signed: the Python can go negative when a table runs past its section.
pub fn reserved_span(fi: &FileInfo, sec: Option<&Section>, t: &Texture, at: usize) -> i64 {
    let siblings: &[Texture] = match sec {
        Some(s) => &s.textures,
        None => &fi.textures,
    };
    let mut nxt: Option<usize> = None;
    for s in siblings {
        for o in [s.data_offset, s.tlut_offset] {
            if o > at && (o != s.tlut_offset || s.tlut_count != 0) {
                nxt = Some(nxt.map_or(o, |m| m.min(o)));
            }
        }
    }
    let end = sec.map(|s| (s.offset + s.size) as i64);
    match nxt {
        None => match end {
            Some(e) => e - t.base as i64 - at as i64,
            None => 1i64 << 31,
        },
        Some(limit) => limit as i64 - at as i64,
    }
}

/// Encode an RGBA image for texture record `t`: (pixel data for every
/// level, TLUT bytes or None, summary, size of the pixel data).
pub fn encode_texture(t: &Texture, rgba: &[u8], w: usize, h: usize) -> Result<EncodedTexture> {
    let resized = (w, h) != (t.width, t.height);
    let src = (w, h);
    let (mut pix, mut w, mut h) = (rgba.to_vec(), w, h);
    if resized {
        pix = image::resize(rgba, w, h, t.width, t.height)?;
        w = t.width;
        h = t.height;
    }
    let mut tlut = None;
    let mut pal: Option<Vec<Rgba>> = None;
    if matches!(t.fmt, gx::GX_TF_C4 | gx::GX_TF_C8 | gx::GX_TF_C14X2) {
        if t.tlut_count == 0 || t.tlut_offset == 0 {
            bail!("this palette texture has no palette to write");
        }
        let p = gx::make_palette(&pix, t.fmt, t.tlut_fmt, t.tlut_count)?;
        tlut = Some(gx::encode_tlut(&p, t.tlut_fmt, t.tlut_count)?);
        pal = Some(p);
    }
    let mut out: Vec<u8> = Vec::new();
    let (mut lw, mut lh) = (w, h);
    let mut level = pix;
    for (i, (dw, dh)) in level_dims(t).into_iter().enumerate() {
        if i > 0 {
            let (next, nw, nh) = image::halve(&level, lw, lh)?;
            level = next;
            lw = nw;
            lh = nh;
            if (lw, lh) != (dw, dh) {
                level = image::resize(&level, lw, lh, dw, dh)?;
                lw = dw;
                lh = dh;
            }
        }
        out.extend(gx::encode(t.fmt, dw, dh, &level, pal.as_deref())?);
    }
    let size = out.len();
    let palette = pal.as_ref().map_or(0, |p| p.len());
    let info = Replaced {
        n: 0,
        width: t.width,
        height: t.height,
        fmt: t.fmt_name(),
        levels: t.mips as usize + 1,
        source_size: src,
        resized,
        palette,
        truncated: 0,
        shades_lost: false,
    };
    Ok((out, tlut, info, size))
}

/// The entry's bytes with texture `n` (index into `fi.all_textures()`)
/// replaced by `image` (a PNG file). In place by default (the image is
/// resampled to the record's size); with `resize` the texture takes the
/// image's size and the file is rebuilt around it (`rebase`), which may make
/// it longer. `n` is signed so a negative index is refused, as in Python.
pub fn replace_texture(
    data: &[u8],
    fi: &FileInfo,
    n: i64,
    image_png: &[u8],
    resize: bool,
) -> Result<(Vec<u8>, Replaced)> {
    let texs = fi.all_textures();
    if n < 0 || n as usize >= texs.len() {
        bail!("no texture {n} (the file has {})", texs.len());
    }
    let n = n as usize;
    let (sec, t) = texs[n];
    let (w, h, rgba) = image::read_png(image_png).map_err(|e| anyhow!("{e}"))?;
    if resize && (w, h) != (t.width, t.height) {
        return replace_resized(data, fi, n, sec, t, &rgba, w, h);
    }
    let (pixels, tlut, mut info, size) = encode_texture(t, &rgba, w, h)?;
    info.n = n;
    // Pictures of a menu often share a palette. This one then gets a palette of its own, or the
    // others would change with it.
    let siblings = sec.map_or(&fi.textures, |s| &s.textures);
    let palette = |o: &Texture| o.tlut_count != 0 && o.tlut_offset == t.tlut_offset;
    let shared = siblings
        .iter()
        .any(|o| palette(o) && o.data_offset != t.data_offset);
    if tlut.is_some() && shared && stored(data, fi, sec, t)?.1 != tlut.as_deref() {
        let change = rebase::TextureChange {
            width: t.width,
            height: t.height,
            pixels,
            tlut,
            mips: t.mips,
        };
        let same = |o: &&Texture| palette(o) && o.data_offset == t.data_offset;
        let all = siblings.iter().filter(same);
        let changes = all.map(|o| (o.index, change.clone())).collect();
        return Ok((rebuilt(data, fi, sec, &changes)?, info));
    }
    let start = t.abs_data_offset() as i64;
    let room = (size as i64)
        .min(reserved_span(fi, sec, t, t.data_offset))
        .min(data.len() as i64 - start);
    if room <= 0 {
        bail!("texture data runs past the end of the file");
    }
    let room = room as usize;
    info.truncated = size - room;
    let mut out = data.to_vec();
    let start = start as usize;
    out[start..start + room].copy_from_slice(&pixels[..room]);
    if let Some(tlut) = tlut {
        let ts = (t.base + t.tlut_offset) as i64;
        let troom = (tlut.len() as i64)
            .min(reserved_span(fi, sec, t, t.tlut_offset))
            .min(data.len() as i64 - ts);
        if troom <= 0 {
            bail!("palette runs past the end of the file");
        }
        let troom = troom as usize;
        let ts = ts as usize;
        out[ts..ts + troom].copy_from_slice(&tlut[..troom]);
    }
    Ok((out, info))
}

/// Whether texture `n` shares its palette with other pictures and that palette can't hold
/// colours, only shades from black to white.
pub fn shares_grey_palette(fi: &FileInfo, n: usize) -> bool {
    let texs = fi.all_textures();
    let Some(&(sec, t)) = texs.get(n) else {
        return false;
    };
    let siblings = sec.map_or(&fi.textures, |s| &s.textures);
    t.mips == 0
        && t.tlut_count != 0
        && t.tlut_fmt == gx::GX_TL_IA8
        && siblings.iter().any(|o| {
            o.tlut_count != 0 && o.tlut_offset == t.tlut_offset && o.data_offset != t.data_offset
        })
}

/// Whether many of the pixels that can be seen are much lighter or darker in `now`.
fn shades_lost(was: &[u8], now: &[Rgba]) -> bool {
    let light =
        |c: &[u8]| (299 * u32::from(c[0]) + 587 * u32::from(c[1]) + 114 * u32::from(c[2])) / 1000;
    let (mut seen, mut off) = (0, 0);
    for (a, b) in was.as_chunks::<4>().0.iter().zip(now) {
        if a[3] >= 128 {
            seen += 1;
            off += usize::from(light(a).abs_diff(light(b)) > 64);
        }
    }
    off * 50 > seen
}

/// Like [`replace_texture`] at the size the texture has, but with the palette it has: each pixel
/// gets the nearest colour of that. The file keeps its size, also when others use the palette.
pub fn replace_in_palette(
    data: &[u8],
    fi: &FileInfo,
    n: usize,
    image_png: &[u8],
) -> Result<(Vec<u8>, Replaced)> {
    let texs = fi.all_textures();
    let &(sec, t) = texs.get(n).ok_or_else(|| anyhow!("no texture {n}"))?;
    let (here, Some(palette)) = stored(data, fi, sec, t)? else {
        bail!("texture {n} has no palette");
    };
    if t.mips != 0 {
        bail!("texture {n} has smaller levels");
    }
    let (w, h, rgba) = image::read_png(image_png).map_err(|e| anyhow!("{e}"))?;
    let palette = gx::decode_tlut(palette, t.tlut_fmt, t.tlut_count)?;
    let rgba = image::resize(&rgba, w, h, t.width, t.height)?;
    let pixels = gx::encode(t.fmt, t.width, t.height, &rgba, Some(&palette))?;
    let len = here.len().min(pixels.len());
    let at = t.abs_data_offset();
    let mut out = data.to_vec();
    out[at..at + len].copy_from_slice(&pixels[..len]);
    let shown = gx::decode(t.fmt, t.width, t.height, &pixels, Some(&palette))?;
    let info = Replaced {
        n,
        width: t.width,
        height: t.height,
        fmt: t.fmt_name(),
        levels: 1,
        source_size: (w, h),
        resized: (w, h) != (t.width, t.height),
        palette: palette.len(),
        truncated: pixels.len() - len,
        shades_lost: shades_lost(&rgba, shown.as_chunks::<4>().0),
    };
    Ok((out, info))
}

#[allow(clippy::too_many_arguments)]
fn replace_resized(
    data: &[u8],
    fi: &FileInfo,
    n: usize,
    sec: Option<&Section>,
    t: &Texture,
    rgba: &[u8],
    w: usize,
    h: usize,
) -> Result<(Vec<u8>, Replaced)> {
    if !((1..=1024).contains(&w) && (1..=1024).contains(&h)) {
        bail!("texture sizes must be 1 to 1024 pixels a side");
    }
    // keep as many mip levels as the new size supports
    let mut mips = t.mips;
    while (mips != 0 && w.checked_shr(mips).unwrap_or(0) < 1)
        || (mips != 0 && h.checked_shr(mips).unwrap_or(0) < 1)
    {
        mips -= 1;
    }
    let mut nt = t.clone();
    nt.width = w;
    nt.height = h;
    nt.mips = mips;
    let (pixels, tlut, mut info, _size) = encode_texture(&nt, rgba, w, h)?;
    info.n = n;
    let change = rebase::TextureChange {
        width: w,
        height: h,
        pixels,
        tlut,
        mips,
    };
    Ok((rebuilt(data, fi, sec, &one(t, change))?, info))
}

/// By the number of the texture in its table.
type Changes = HashMap<usize, rebase::TextureChange>;

fn one(t: &Texture, change: rebase::TextureChange) -> Changes {
    HashMap::from([(t.index, change)])
}

/// The file with textures of one table changed and everything around them moved to fit.
fn rebuilt(
    data: &[u8],
    fi: &FileInfo,
    sec: Option<&Section>,
    changes: &Changes,
) -> Result<Vec<u8>> {
    match sec {
        // a bare texture table: the file is the table
        None => rebase::rebuild_texture_table(data, 0, &fi.textures, changes, None),
        Some(s) => {
            let table = rebase::rebuild_texture_table(
                data,
                s.offset,
                &s.textures,
                changes,
                Some(s.offset + s.size),
            )?;
            let mut replaced = HashMap::new();
            replaced.insert(s.index, table);
            rebase::rebuild_container(data, &fi.sections, &replaced)
        }
    }
}

/// The bytes a texture has in its file: its pixels, and its palette.
fn stored<'a>(
    data: &'a [u8],
    fi: &FileInfo,
    sec: Option<&Section>,
    t: &Texture,
) -> Result<(&'a [u8], Option<&'a [u8]>)> {
    let part = |at: usize, size: usize| {
        let start = (t.base + at).min(data.len());
        let room = reserved_span(fi, sec, t, at).max(0) as usize;
        &data[start..start + size.min(room).min(data.len() - start)]
    };
    let mut size = 0;
    for (w, h) in level_dims(t) {
        size += gx::encoded_size(t.fmt, w, h)?;
    }
    let palette = (t.tlut_count != 0).then(|| part(t.tlut_offset, t.tlut_count * 2));
    Ok((part(t.data_offset, size), palette))
}

fn same_shape(a: &Texture, b: &Texture) -> bool {
    let of = |t: &Texture| (t.width, t.height, t.fmt, t.mips, t.tlut_count, t.tlut_fmt);
    of(a) == of(b)
}

/// The numbers of the textures that aren't as in the original file.
pub fn changed_textures(
    data: &[u8],
    fi: &FileInfo,
    original: &[u8],
    was: &FileInfo,
) -> Result<Vec<usize>> {
    let (now, old) = (fi.all_textures(), was.all_textures());
    let mut out = Vec::new();
    for (n, ((s, t), (os, o))) in now.into_iter().zip(old).enumerate() {
        let (a, pa) = stored(data, fi, s, t)?;
        let (b, pb) = stored(original, was, os, o)?;
        // a record can have less room than its last blocks take, and more once a neighbour moved
        let room = a.len().min(b.len());
        if !same_shape(t, o) || a[..room] != b[..room] || pa != pb {
            out.push(n);
        }
    }
    Ok(out)
}

/// Whether the file has nothing that the original doesn't: at most its textures lie elsewhere in
/// it. That is what is left of a palette that was split once every picture is back.
pub fn only_moved(data: &[u8], fi: &FileInfo, original: &[u8], was: &FileInfo) -> Result<bool> {
    let (now, old) = (fi.all_textures(), was.all_textures());
    if now.is_empty() || now.len() != old.len() || fi.sections.len() != was.sections.len() {
        return Ok(false);
    }
    let settings = |t: &Texture| (t.flags, t.lod_bias.to_bits());
    if now
        .iter()
        .zip(&old)
        .any(|(a, b)| settings(a.1) != settings(b.1))
    {
        return Ok(false);
    }
    // a section ends where the next one starts, so it can have more padding
    fn bytes<'a>(data: &'a [u8], s: &Section) -> &'a [u8] {
        let all = &data[s.offset.min(data.len())..(s.offset + s.size).min(data.len())];
        &all[..all.iter().rposition(|&b| b != 0).map_or(0, |i| i + 1)]
    }
    let mut both = fi.sections.iter().zip(&was.sections);
    let same = both.all(|(a, b)| {
        a.textures.len() == b.textures.len()
            && (!a.textures.is_empty() || bytes(data, a) == bytes(original, b))
    });
    Ok(same && changed_textures(data, fi, original, was)?.is_empty())
}

/// The same file laid out as the original, which has no room for palettes that nothing uses any
/// more. None when a texture needs its own size or palette, or something else was changed.
pub fn as_laid_out(
    data: &[u8],
    fi: &FileInfo,
    original: &[u8],
    was: &FileInfo,
) -> Result<Option<Vec<u8>>> {
    let (now, old) = (fi.all_textures(), was.all_textures());
    let mut out = original.to_vec();
    for n in changed_textures(data, fi, original, was)? {
        let ((sec, t), (os, o)) = (now[n], old[n]);
        let (pixels, palette) = stored(data, fi, sec, t)?;
        let (there, original_palette) = stored(original, was, os, o)?;
        if !same_shape(t, o) || palette != original_palette {
            return Ok(None);
        }
        let len = pixels.len().min(there.len());
        let at = o.base + o.data_offset;
        out[at..at + len].copy_from_slice(&pixels[..len]);
    }
    let made = formats::identify(&out)?;
    Ok(only_moved(data, fi, &out, &made)?.then_some(out))
}

/// The file with texture `n` as it is in the original, byte for byte.
pub fn restore_texture(
    data: &[u8],
    fi: &FileInfo,
    original: &[u8],
    was: &FileInfo,
    n: usize,
) -> Result<Vec<u8>> {
    let (now, old) = (fi.all_textures(), was.all_textures());
    let (Some(&(sec, t)), Some(&(os, o))) = (now.get(n), old.get(n)) else {
        bail!("the original file has no texture {n}");
    };
    let (pixels, palette) = stored(original, was, os, o)?;
    if !same_shape(t, o) {
        if (t.fmt, t.tlut_count) != (o.fmt, o.tlut_count) {
            bail!("the file was replaced with one that has other textures: restore the whole file");
        }
        let change = rebase::TextureChange {
            width: o.width,
            height: o.height,
            pixels: pixels.to_vec(),
            tlut: palette.map(<[u8]>::to_vec),
            mips: o.mips,
        };
        return rebuilt(data, fi, sec, &one(t, change));
    }
    let mut out = data.to_vec();
    let (here, table) = stored(data, fi, sec, t)?;
    let len = here.len().min(pixels.len());
    let at = t.base + t.data_offset;
    out[at..at + len].copy_from_slice(&pixels[..len]);
    if let (Some(table), Some(palette)) = (table, palette) {
        let (at, len) = (t.base + t.tlut_offset, table.len().min(palette.len()));
        out[at..at + len].copy_from_slice(&palette[..len]);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(w: usize, h: usize, seed: u64) -> Vec<u8> {
        // a small LCG: any fixed pseudo-random bytes will do
        let mut s = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (0..w * h * 4)
            .map(|_| {
                s = s
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                (s >> 33) as u8
            })
            .collect()
    }

    fn gradient(w: usize, h: usize) -> Vec<u8> {
        let mut out = Vec::new();
        for y in 0..h {
            for x in 0..w {
                out.extend_from_slice(&[
                    (x * 255 / (w.max(2) - 1)) as u8,
                    (y * 255 / (h.max(2) - 1)) as u8,
                    128,
                    255,
                ]);
            }
        }
        out
    }

    /// A standalone texture table: (w, h, fmt, mips, tlut_fmt, tlut_count) per record.
    fn texture_file(entries: &[(usize, usize, u32, u32, u32, usize)]) -> Vec<u8> {
        let n = entries.len();
        let mut table = vec![0u8; 0x20 * n];
        let mut body: Vec<u8> = Vec::new();
        let base = 0x20 * n;
        for (i, &(w, h, fmt, mips, tf, tc)) in entries.iter().enumerate() {
            let mut toff = 0;
            if tc != 0 {
                toff = base + body.len();
                body.extend(std::iter::repeat_n(0, tc * 2));
            }
            let doff = base + body.len();
            let (mut lw, mut lh) = (w, h);
            for _ in 0..=mips {
                body.extend(std::iter::repeat_n(
                    0,
                    gx::encoded_size(fmt, lw, lh).unwrap(),
                ));
                lw = (lw / 2).max(1);
                lh = (lh / 2).max(1);
            }
            while !body.len().is_multiple_of(32) {
                body.push(0);
            }
            let rec = &mut table[i * 0x20..(i + 1) * 0x20];
            let count = if i == 0 { n as u16 } else { 0 };
            rec[0..2].copy_from_slice(&count.to_be_bytes());
            rec[4..8].copy_from_slice(&(doff as u32).to_be_bytes());
            rec[8..12].copy_from_slice(&(toff as u32).to_be_bytes());
            rec[12..14].copy_from_slice(&(h as u16).to_be_bytes());
            rec[14..16].copy_from_slice(&(w as u16).to_be_bytes());
            rec[16..20].copy_from_slice(&[1, 1, 1, 1]);
            rec[26] = mips as u8;
            rec[27] = fmt as u8;
            rec[28..30].copy_from_slice(&(tc as u16).to_be_bytes());
            rec[30] = tf as u8;
        }
        table.extend_from_slice(&body);
        table
    }

    /// A section container: a 0x20-byte header of u32 section offsets, then 32-aligned sections.
    fn container(sections: &[Vec<u8>]) -> Vec<u8> {
        let mut out = vec![0u8; 0x20];
        let mut offs = Vec::new();
        for blob in sections {
            while !out.len().is_multiple_of(32) {
                out.push(0);
            }
            offs.push(out.len());
            out.extend_from_slice(blob);
        }
        for (i, o) in offs.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&(*o as u32).to_be_bytes());
        }
        out
    }

    fn mean_err(a: &[u8], b: &[u8]) -> f64 {
        a.iter()
            .zip(b)
            .map(|(x, y)| (*x as i64 - *y as i64).unsigned_abs() as f64)
            .sum::<f64>()
            / a.len() as f64
    }

    #[test]
    fn replace_texture_in_place() {
        let data = texture_file(&[
            (16, 8, 14, 2, 0, 0),
            (8, 8, 9, 0, 2, 256),
            (4, 4, 6, 0, 0, 0),
        ]);
        let fi = formats::identify(&data).unwrap();
        assert_eq!(fi.kind, "textures");
        assert_eq!(fi.textures.len(), 3);
        let img = gradient(16, 8);
        let (new, info) =
            replace_texture(&data, &fi, 0, &gx::to_png(16, 8, &img).unwrap(), false).unwrap();
        assert_eq!(new.len(), data.len());
        assert_eq!(info.levels, 3);
        assert!(!info.resized);
        let fi2 = formats::identify(&new).unwrap();
        let shape = |f: &FileInfo| {
            f.textures
                .iter()
                .map(|t| (t.width, t.height, t.fmt))
                .collect::<Vec<_>>()
        };
        assert_eq!(shape(&fi2), shape(&fi));
        let dec = fi2.textures[0].decode_rgba(&new).unwrap();
        assert!(mean_err(&img, &dec) < 6.0);
        // bytes outside the texture's own span are untouched
        let t = &fi.textures[0];
        let span: usize = level_dims(t)
            .iter()
            .map(|&(w, h)| gx::encoded_size(14, w, h).unwrap())
            .sum();
        assert_eq!(new[..t.abs_data_offset()], data[..t.abs_data_offset()]);
        assert_eq!(
            new[t.abs_data_offset() + span..],
            data[t.abs_data_offset() + span..]
        );
        // palette texture: exact for a 4-colour image, TLUT written, sized image resampled
        let cols: [[u8; 4]; 4] = [
            [255, 0, 0, 255],
            [0, 255, 0, 255],
            [0, 0, 255, 255],
            [0, 0, 0, 0],
        ];
        let few: Vec<u8> = (0..64).flat_map(|i| cols[i % 4]).collect();
        let (new2, info2) =
            replace_texture(&data, &fi, 1, &gx::to_png(8, 8, &few).unwrap(), false).unwrap();
        assert_eq!(info2.palette, 4);
        assert_eq!(
            formats::identify(&new2).unwrap().textures[1]
                .decode_rgba(&new2)
                .unwrap(),
            few
        );
        let (new3, info3) = replace_texture(
            &data,
            &fi,
            2,
            &gx::to_png(9, 3, &noise(9, 3, 1)).unwrap(),
            false,
        )
        .unwrap();
        assert!(info3.resized && info3.source_size == (9, 3));
        assert_eq!(new3.len(), data.len());
        // refusals
        assert!(replace_texture(
            &data,
            &fi,
            7,
            &gx::to_png(1, 1, &[0, 0, 0, 0]).unwrap(),
            false
        )
        .is_err());
        assert!(replace_texture(
            &data,
            &fi,
            -1,
            &gx::to_png(1, 1, &[0, 0, 0, 0]).unwrap(),
            false
        )
        .is_err());
        assert!(replace_texture(&data, &fi, 0, b"junk", false).is_err());
    }

    #[test]
    fn resize_texture_rebuilds_table_and_container() {
        let table = texture_file(&[
            (16, 8, 14, 2, 0, 0),
            (8, 8, 9, 0, 2, 256),
            (4, 4, 6, 0, 0, 0),
        ]);
        let fi = formats::identify(&table).unwrap();
        let img = gradient(32, 32);
        let (new, info) =
            replace_texture(&table, &fi, 0, &gx::to_png(32, 32, &img).unwrap(), true).unwrap();
        assert_eq!((info.width, info.height), (32, 32));
        assert!(!info.resized);
        assert!(new.len() > table.len());
        let fi2 = formats::identify(&new).unwrap();
        assert_eq!(fi2.kind, "textures");
        let sizes: Vec<(usize, usize)> = fi2.textures.iter().map(|t| (t.width, t.height)).collect();
        assert_eq!(sizes, vec![(32, 32), (8, 8), (4, 4)]);
        let dec = fi2.textures[0].decode_rgba(&new).unwrap();
        assert!(mean_err(&img, &dec) < 6.0);
        // the untouched textures keep their pixels and palette
        assert_eq!(
            fi2.textures[1].decode_rgba(&new).unwrap(),
            fi.textures[1].decode_rgba(&table).unwrap()
        );
        assert_eq!(fi2.textures[1].tlut_count, 256);
        assert_ne!(fi2.textures[1].tlut_offset, 0);

        // inside a container with a section after the textures: the trailing section slides and stays intact
        let trailer: Vec<u8> = (0..256 * 3).map(|i| (i % 256) as u8).collect();
        let cont = container(&[table.clone(), trailer.clone()]);
        let fic = formats::identify(&cont).unwrap();
        assert_eq!(fic.kind, "container");
        assert_eq!(fic.sections.len(), 2);
        assert!(!fic.sections[0].textures.is_empty());
        let (new2, _) = replace_texture(
            &cont,
            &fic,
            0,
            &gx::to_png(64, 16, &gradient(64, 16)).unwrap(),
            true,
        )
        .unwrap();
        let fic2 = formats::identify(&new2).unwrap();
        assert_eq!(fic2.sections.len(), 2);
        assert_eq!(fic2.sections[0].textures[0].width, 64);
        let s1 = &fic2.sections[1];
        assert_eq!(new2[s1.offset..s1.offset + trailer.len()], trailer[..]);
        assert_eq!(s1.offset % 32, 0);
        // header slot order is kept
        assert_eq!(u32::from_be_bytes(new2[0..4].try_into().unwrap()), 0x20);
        // smaller than before also works and the same-size case stays in place
        let (new3, _) = replace_texture(
            &cont,
            &fic,
            0,
            &gx::to_png(8, 4, &gradient(8, 4)).unwrap(),
            true,
        )
        .unwrap();
        assert_eq!(
            formats::identify(&new3).unwrap().sections[0].textures[0].width,
            8
        );
        let (same, _) = replace_texture(
            &cont,
            &fic,
            0,
            &gx::to_png(16, 8, &gradient(16, 8)).unwrap(),
            true,
        )
        .unwrap();
        assert_eq!(same.len(), cont.len());
    }

    #[test]
    fn a_shared_grey_palette_can_be_kept() {
        // two pictures with one palette of 16 shades of white, from nothing to full
        let c4 = gx::GX_TF_C4;
        let mut table = texture_file(&[(16, 8, c4, 0, 0, 16), (16, 8, c4, 0, 0, 16)]);
        let fi = formats::identify(&table).unwrap();
        assert!(!shares_grey_palette(&fi, 1));
        let at = fi.textures[0].tlut_offset;
        for i in 0..16 {
            table[at + 2 * i] = 17 * i as u8;
            table[at + 2 * i + 1] = 255;
        }
        table.copy_within(8..12, 0x20 + 8);
        let fi = formats::identify(&table).unwrap();
        assert!(shares_grey_palette(&fi, 0) && shares_grey_palette(&fi, 1));
        assert!(!shares_grey_palette(&fi, 2));

        let white: Vec<u8> = (0..16 * 8)
            .flat_map(|i| [255, 255, 255, if i % 16 < 8 { 255 } else { 0 }])
            .collect();
        let png = gx::to_png(16, 8, &white).unwrap();
        let (new, info) = replace_in_palette(&table, &fi, 1, &png).unwrap();
        assert_eq!(new.len(), table.len());
        assert!(!info.shades_lost && !info.resized);
        assert_eq!(fi.textures[1].decode_rgba(&new).unwrap(), white);
        assert_eq!(
            fi.textures[0].decode_rgba(&new).unwrap(),
            fi.textures[0].decode_rgba(&table).unwrap()
        );
        // otherwise it gets a palette of its own
        let (own, _) = replace_texture(&table, &fi, 1, &png, false).unwrap();
        assert!(!shares_grey_palette(&formats::identify(&own).unwrap(), 1));

        // the palette has no black
        let black = gx::to_png(16, 8, &[0, 0, 0, 255].repeat(16 * 8)).unwrap();
        let (_, info) = replace_in_palette(&table, &fi, 1, &black).unwrap();
        assert!(info.shades_lost);
        // a palette for colours isn't kept
        table[0x20 + 30] = 2;
        let fi = formats::identify(&table).unwrap();
        assert!(!shares_grey_palette(&fi, 1));
    }

    #[test]
    fn oversize_resize_is_refused() {
        let table = texture_file(&[(4, 4, 6, 0, 0, 0)]);
        let fi = formats::identify(&table).unwrap();
        // without resize the image is resampled, so any size is fine
        assert!(replace_texture(
            &table,
            &fi,
            0,
            &gx::to_png(1025, 2, &noise(1025, 2, 3)).unwrap(),
            false
        )
        .is_ok());
        assert!(replace_texture(
            &table,
            &fi,
            0,
            &gx::to_png(1025, 2, &noise(1025, 2, 3)).unwrap(),
            true
        )
        .is_err());
    }
}
