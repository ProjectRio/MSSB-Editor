//! The layouts of the menus' picture files: which picture an element draws at a frame.
//!
//! A picture file has a table of textures and a layout (`src/main/ui/ui_draw.c` in the decomp). The
//! layout has elements, an element has parts, and a part has records that say what it draws from a
//! frame on. The game shows a character, a team or a digit by setting an element's frame to its
//! number, so the layout is what ties the pictures to them.

const BASE: u16 = 0;
const WHOLE: u16 = 1;
const WORDS: u16 = 2;
const SPANS: u16 = 3;

/// `UIKeyframe.mode`: another element, or from `SPRITE` up a texture.
const ELEMENT: u8 = 3;
const SPRITE: u8 = 4;

pub struct Layout<'a> {
    data: &'a [u8],
    /// Where the table of elements is.
    table: usize,
    count: usize,
    /// The size of a whole record.
    record: usize,
}

/// What a part draws from a frame on.
struct Record {
    time: u16,
    mode: u8,
    index: u16,
}

fn u16_at(d: &[u8], at: usize) -> Option<u16> {
    let b = d.get(at..at.checked_add(2)?)?;
    Some(u16::from_be_bytes([b[0], b[1]]))
}

fn u32_at(d: &[u8], at: usize) -> Option<usize> {
    let b = d.get(at..at.checked_add(4)?)?;
    Some(u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize)
}

impl<'a> Layout<'a> {
    /// The layout of a picture file. None for another kind of file, and for the few layouts with
    /// the second kind of record.
    pub fn read(data: &'a [u8]) -> Option<Layout<'a>> {
        let at = u32_at(data, 4)?;
        if at == 0 || u16_at(data, at + 6)? == 0 {
            return None;
        }
        let table = at + u32_at(data, at + 8)?;
        let record = usize::from(*data.get(at + 5)?) * 4;
        (record >= 8).then_some(Layout {
            data,
            table,
            count: u32_at(data, table)?,
            record,
        })
    }

    /// Where the parts of an element are. The first is its timeline.
    fn parts(&self, element: usize) -> Option<Vec<usize>> {
        if element >= self.count {
            return None;
        }
        let at = self.table + u32_at(self.data, self.table + 8 + element * 4)?;
        let count = u32_at(self.data, at)? & 0x7fff_ffff;
        if count > self.data.len() / 4 {
            return None;
        }
        (1..count)
            .map(|i| Some(at + u32_at(self.data, at + 8 + i * 4)?))
            .collect()
    }

    /// The record that a part draws at this frame. The last frame's record comes first.
    fn record(&self, part: usize, frame: u16) -> Option<Record> {
        let d = self.data;
        let count = u16_at(d, part)?;
        let sub = usize::from(u16_at(d, part + 2)?);
        let base = d.get(part + 4..part + 4 + sub)?;
        let mut at = part + 4;
        for _ in 0..count {
            let kind = u16_at(d, at)? & 0x7fff;
            let time = u16_at(d, at + 2)?;
            let words = usize::from(u16_at(d, at + 6)?) * 4;
            let size = match kind {
                BASE => sub,
                WHOLE => self.record,
                WORDS | SPANS => words,
                _ => return None,
            };
            if size == 0 {
                return None;
            }
            // the first record has its own time, and each of the others its own
            let time = if kind == BASE { u16_at(base, 2)? } else { time };
            if frame >= time {
                // the mode is the first byte after the time, and the number is two after that
                let mut head: [u8; 4] = match kind {
                    WHOLE => d.get(at + 4..at + 8)?.try_into().ok()?,
                    _ => base.get(4..8)?.try_into().ok()?,
                };
                let changes = usize::from(u16_at(d, at + 4)?);
                if kind == WORDS {
                    // from the last to the first, so the first of a kind wins
                    for i in (0..changes).rev() {
                        if u16_at(d, at + 8 + i * 2)? == 0 {
                            let v = (at + size).checked_sub((changes - i) * 4)?;
                            head = d.get(v..v + 4)?.try_into().ok()?;
                        }
                    }
                }
                if kind == SPANS {
                    let mut from = at + 8 + changes * 4;
                    for i in 0..changes {
                        let to = usize::from(u16_at(d, at + 8 + i * 4)?);
                        let len = usize::from(u16_at(d, at + 10 + i * 4)?);
                        for (k, b) in d.get(from..from + len)?.iter().enumerate() {
                            if let Some(h) = head.get_mut(to + k) {
                                *h = *b;
                            }
                        }
                        from += len;
                    }
                }
                return Some(Record {
                    time,
                    mode: head[0],
                    index: u16::from_be_bytes([head[2], head[3]]),
                });
            }
            at += size;
        }
        None
    }

    fn draw(&self, element: usize, frame: u16, depth: usize, out: &mut Vec<usize>) -> Option<()> {
        for part in self.parts(element)? {
            let Some(r) = self.record(part, frame) else {
                continue;
            };
            if r.mode >= SPRITE {
                out.push(r.index.into());
            } else if r.mode == ELEMENT && depth > 0 {
                self.draw(r.index.into(), frame - r.time, depth - 1, out)?;
            }
        }
        Some(())
    }

    /// The number of the texture that an element draws at this frame, when it is just one.
    pub fn picture(&self, element: usize, frame: u16) -> Option<usize> {
        let mut out = Vec::new();
        self.draw(element, frame, 4, &mut out)?;
        match out[..] {
            [n] => Some(n),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn be(words: &[u16]) -> Vec<u8> {
        words.iter().flat_map(|w| w.to_be_bytes()).collect()
    }

    /// One element with one part: frame 2 draws texture 9, frame 1 texture 7, frame 0 texture 5.
    fn file(newer: &[u16]) -> Vec<u8> {
        let mut words = vec![0, 0x20, 0, 0x20];
        words.resize(16, 0);
        // the layout: 640 by 448, records of 3 words, the table after 12 bytes
        words.extend([640, 448, 3, 1, 0, 12]);
        // the table: one element
        words.extend([0, 1, 0, 0, 0, 12]);
        // the element: a timeline, which isn't read here, and a part
        words.extend([0, 2, 0, 0, 0, 0, 0, 16]);
        // the part: 3 records, of which the first has 12 bytes
        words.extend([3, 12]);
        words.extend([0, 2, 0x0400, 9, 0xaaaa, 0xbbbb]);
        words.extend(newer);
        words.extend([1, 0, 0x0400, 5, 0, 0]);
        be(&words)
    }

    #[test]
    fn a_frame_draws_its_picture() {
        // as a changed word, and as changed bytes
        for newer in [
            &[2, 1, 1, 7, 0, 0, 0, 0, 0, 0, 0, 0, 0x0400, 7][..],
            &[3, 1, 1, 7, 2, 2, 7][..],
        ] {
            let mut newer = newer.to_vec();
            newer[3] = (newer.len().div_ceil(2)) as u16;
            newer.resize(newer[3] as usize * 2, 0);
            let data = file(&newer);
            let l = Layout::read(&data).unwrap();
            let drawn: Vec<_> = (0..4).map(|f| l.picture(0, f)).collect();
            assert_eq!(drawn, [Some(5), Some(7), Some(9), Some(9)], "{newer:?}");
            assert_eq!(l.picture(1, 0), None);
        }
        assert!(Layout::read(&[0; 64]).is_none());
        assert!(Layout::read(&[]).is_none());
    }
}
