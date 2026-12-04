//! Captions (PLAN.md §3, "Captions"): text in the margin, drawn with a
//! single-stroke font, Hershey's Roman Simplex. A caption is paths like any
//! other, so once it joins the picture its ink counts in the ledger and its
//! time in the budget.
//!
//! The font is `caption/futural.jhf`, in James Hurt's format: one glyph per
//! line, for the characters 32 to 127 in order. A line is a 5-character
//! glyph number, a 3-character count of coordinate pairs (the first one
//! included), then the pairs, two characters each, a coordinate being the
//! character's code less `R`'s. The first pair is the glyph's left and
//! right bearing; after it, `" R"` lifts the pen. y grows downward, as in
//! the engine. Its licence asks for acknowledgements to travel with the
//! data: `caption/NOTICE.md`.
//!
//! The capitals stand 21 font units tall, from y = −12 to the baseline at
//! y = 9, so a cap height of h µm makes a unit h/21 µm. A point is the exact
//! product of its whole units and h, divided by 21 and rounded once
//! ([`to_coord`]). That is never a tie (n·h/21 = k + ½ would make 2·n·h,
//! an even number, equal 21·(2k + 1), an odd one), so rounding the sum
//! with an integer origin is the same as rounding the offset and adding
//! it: text lands on the same micrometres wherever it is set.
//!
//! The font's shortest stroke is G's bar, 5 units: 5/21 of the cap height,
//! 476 µm at [`MIN_CAP_HEIGHT_UM`]. (The dots of `. : ; ! ? i j` are closed
//! loops about 5.7 units round.) A stage that drops short paths, as the
//! order stage drops those under 500 µm, must leave captions alone, or it
//! takes their bars and dots away.
//!
//! The font draws ASCII. An accented Latin letter (Latin-1 and Latin
//! Extended-A, U+00C0 to U+017F) is drawn as its base letter, and the
//! combining accents of a decomposed name (U+0300 to U+036F, as macOS
//! writes file names) are left out, so "Kármán" is set as "Karman" either
//! way. Anything else the font lacks draws as `?`.
//!
//! The font is parsed where it is used, from the text included at build
//! time: it is 3.5 KB, and reading it costs less than keeping it would.

use alloc::vec::Vec;

use crate::geom::{Point, Rect, round_half_up, to_coord};
use crate::paths::{Paths, Pen};

/// The smallest cap height [`caption`] sets text at, in µm. Text that
/// doesn't fit its box at this height is cut, not shrunk further.
pub const MIN_CAP_HEIGHT_UM: u32 = 2_000;

/// The font file.
const FONT: &str = include_str!("caption/futural.jhf");

/// Glyphs in the file: the characters 32 to 127.
const GLYPHS: usize = 96;

/// The characters the font draws: 32 to 126. (Its glyph for 127, DEL, is
/// a filled box, not a character.)
const FIRST: u8 = b' ';
const LAST: u8 = b'~';

/// What stands in for a character the font doesn't draw.
const REPLACEMENT: u8 = b'?';

/// What ends a caption that was cut: three full stops (the font has no
/// ellipsis).
const ELLIPSIS: &str = "...";

/// The base letters of U+00C0 to U+017F, sixteen to a row. `*` marks the
/// letters spelt with two, which [`fold`] takes first; the two signs that
/// aren't letters, × and ÷, are `x` and `?`.
const LATIN: [&[u8; 16]; 12] = [
    b"AAAAAA*CEEEEIIII", // ÀÁÂÃÄÅÆÇÈÉÊËÌÍÎÏ
    b"DNOOOOOxOUUUUY**", // ÐÑÒÓÔÕÖ×ØÙÚÛÜÝÞß
    b"aaaaaa*ceeeeiiii", // àáâãäåæçèéêëìíîï
    b"dnooooo?ouuuuy*y", // ðñòóôõö÷øùúûüýþÿ
    b"AaAaAaCcCcCcCcDd", // ĀāĂăĄąĆćĈĉĊċČčĎď
    b"DdEeEeEeEeEeGgGg", // ĐđĒēĔĕĖėĘęĚěĜĝĞğ
    b"GgGgHhHhIiIiIiIi", // ĠġĢģĤĥĦħĨĩĪīĬĭĮį
    b"Ii**JjKkkLlLlLlL", // İıĲĳĴĵĶķĸĹĺĻļĽľĿ
    b"lLlNnNnNnnNnOoOo", // ŀŁłŃńŅņŇňŉŊŋŌōŎŏ
    b"Oo**RrRrRrSsSsSs", // ŐőŒœŔŕŖŗŘřŚśŜŝŞş
    b"SsTtTtTtUuUuUuUu", // ŠšŢţŤťŦŧŨũŪūŬŭŮů
    b"UuUuWwYyYZzZzZzs", // ŰűŲųŴŵŶŷŸŹźŻżŽžſ
];

/// The capitals' height, in font units.
const CAP_UNITS: f64 = 21.0;

/// The baseline's y, in font units.
const BASELINE: i32 = 9;

/// How far the font reaches above the baseline (brackets, braces, `|`)
/// and below it (descenders), in font units.
const ASCENT: i32 = 25;
const DESCENT: i32 = 7;

/// The character that stands for the coordinate 0.
const ZERO: u8 = b'R';

/// The pair that lifts the pen.
const PEN_UP: [u8; 2] = *b" R";

/// Where a caption sits across its box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Centre,
    Right,
}

/// The advance width of `text` at a cap height: how far its last glyph
/// ends from its origin, in µm. [`text`] places each glyph at the
/// advance of the text before it, rounded the same way, so this is where
/// a following glyph would go. Characters count as [`text`] draws them.
pub fn text_width(text: &str, cap_height_um: u32) -> i32 {
    to_coord(scale(Font::new().advance(glyphs(text)), cap_height_um))
}

/// Draws `text` with its baseline's left end at `origin`, appending one
/// path per pen-down run of each glyph to `out`.
///
/// Glyphs reach up to 25/21 of the cap height above the baseline and 7/21
/// below it, and across from `origin.x` to `origin.x` + [`text_width`].
/// Accented Latin letters draw as their base letters, combining accents
/// draw nothing, and other characters outside 32–126 draw as `?` (the
/// module doc); a space draws nothing but moves on. A cap height of 0 draws
/// nothing, and there is no floor here: below [`MIN_CAP_HEIGHT_UM`] strokes
/// get short, and below 21 µm points merge (a stroke never repeats one).
/// Points are held within ±[`MAX_COORD`](crate::geom::MAX_COORD), so text
/// set near the edge of the range is squashed there rather than refused.
pub fn text(text: &str, origin: Point, cap_height_um: u32, pen: Pen, out: &mut Paths) {
    Font::new().text(glyphs(text), origin, cap_height_um, pen, out);
}

/// The largest cap height up to `cap_height_um` at which `text` fits
/// `bbox`: no wider than the box, and the font's line (from the top of a
/// bracket to the foot of a descender, 32/21 of the cap height) no taller.
/// Trailing spaces, and combining accents among them, don't count: they
/// draw nothing. 0 when nothing fits, or when the text is empty or only
/// spaces and combining accents. This is the fit alone: [`caption`] cuts
/// the text instead where this is under [`MIN_CAP_HEIGHT_UM`].
pub fn fit_cap_height(text: &str, bbox: Rect, cap_height_um: u32) -> u32 {
    fit(Font::new().advance(glyphs(trim_end(text))), bbox, cap_height_um)
}

/// `text` set in `bbox`, aligned across it, with its baseline far enough
/// above the bottom for descenders. Every point is inside the box.
///
/// Trailing spaces are left out before the text is fitted and set, and so
/// are combining accents among them (they fold to nothing): a caption ends
/// with the advance of its last glyph that draws, whatever the alignment.
///
/// The cap height is `cap_height_um`, or less where the text would be too
/// wide or the font's line too tall for the box ([`fit_cap_height`]), but
/// never less than [`MIN_CAP_HEIGHT_UM`]: a smaller one asked for is raised
/// to it. Text too long for the box at that floor is cut: it keeps the
/// most whole characters that fit at the floor with "..." after them, less
/// any spaces and combining accents just before the cut, and is set at the
/// floor.
///
/// Empty when no glyph of the text has a stroke (no text, or only spaces
/// and combining accents), when not even "..." fits at the floor (the box
/// must be 32/21 of it tall, 3,048 µm), and when the box isn't within
/// ±[`MAX_COORD`](crate::geom::MAX_COORD), where no point could lie.
pub fn caption(text: &str, bbox: Rect, cap_height_um: u32, align: Align, pen: Pen) -> Paths {
    let mut out = Paths::new();
    let in_range = Point::new(bbox.x0, bbox.y0).in_range() && Point::new(bbox.x1, bbox.y1).in_range();
    let font = Font::new();
    let text = trim_end(text);
    if !in_range || !font.draws(glyphs(text)) {
        return out;
    }
    let wanted = if cap_height_um < MIN_CAP_HEIGHT_UM { MIN_CAP_HEIGHT_UM } else { cap_height_um };
    let cap = fit(font.advance(glyphs(text)), bbox, wanted);
    if cap >= MIN_CAP_HEIGHT_UM {
        font.place(glyphs(text), bbox, cap, align, pen, &mut out);
    } else if let Some(end) = font.cut(text, bbox) {
        let kept = trim_end(&text[..end]);
        font.place(glyphs(kept).chain(ELLIPSIS.bytes()), bbox, MIN_CAP_HEIGHT_UM, align, pen, &mut out);
    }
    out
}

/// `text` less the characters at its end that draw nothing: spaces and
/// combining accents ([`fold`]), and any other white space (a newline, a
/// tab, a no-break space), which inside a text draws as '?', in any order.
fn trim_end(text: &str) -> &str {
    text.trim_end_matches(|c: char| c.is_whitespace() || fold(c).all(|b| b == b' '))
}

/// The largest cap height up to `cap` at which `units` font units of
/// advance fit the box's width, and the font's line its height. Exact, in
/// integers, so the rounded points fit too (see [`Font::place`]).
fn fit(units: i64, bbox: Rect, cap: u32) -> u32 {
    let width = bbox.x1 as i64 - bbox.x0 as i64;
    let height = bbox.y1 as i64 - bbox.y0 as i64;
    if units <= 0 || width < 0 || height < 0 {
        return 0;
    }
    let cap_units = CAP_UNITS as i64;
    let by_width = width * cap_units / units;
    let by_height = height * cap_units / (ASCENT + DESCENT) as i64;
    (cap as i64).min(by_width).min(by_height) as u32
}

/// `units` font units at a cap height, in µm: the product, exact for any
/// caption, divided by 21.
fn scale(units: i64, cap_height_um: u32) -> f64 {
    units as f64 * cap_height_um as f64 / CAP_UNITS
}

/// The characters the font draws for `text`, in order ([`fold`]).
fn glyphs(text: &str) -> impl Iterator<Item = u8> + Clone + '_ {
    text.chars().flat_map(fold)
}

/// The characters, 32 to 126, that the font draws for `c`: `c` itself in
/// that range; an accented Latin letter's base letter, or two letters for
/// Æ æ Œ œ Ĳ ĳ Þ þ ß (AE ae OE oe IJ ij Th th ss); nothing for a combining
/// accent; `!` and `?` for `¡` and `¿`; `?` for anything else.
fn fold(c: char) -> impl Iterator<Item = u8> + Clone {
    let (letters, n) = match c {
        ' '..='~' => ([c as u8, 0], 1),
        '\u{300}'..='\u{36f}' => ([0, 0], 0),
        '¡' => ([b'!', 0], 1),
        '¿' => ([b'?', 0], 1),
        'Æ' => (*b"AE", 2),
        'æ' => (*b"ae", 2),
        'Œ' => (*b"OE", 2),
        'œ' => (*b"oe", 2),
        'Ĳ' => (*b"IJ", 2),
        'ĳ' => (*b"ij", 2),
        'Þ' => (*b"Th", 2),
        'þ' => (*b"th", 2),
        'ß' => (*b"ss", 2),
        '\u{c0}'..='\u{17f}' => {
            let i = c as usize - 0xc0;
            ([LATIN[i / 16][i % 16], 0], 1)
        }
        _ => ([REPLACEMENT, 0], 1),
    };
    letters.into_iter().take(n)
}

/// The font file, split into its lines.
struct Font {
    lines: [&'static [u8]; GLYPHS],
}

impl Font {
    fn new() -> Font {
        let mut lines: [&'static [u8]; GLYPHS] = [&[]; GLYPHS];
        for (slot, line) in lines.iter_mut().zip(FONT.lines()) {
            *slot = line.as_bytes();
        }
        Font { lines }
    }

    /// The glyph for a character from 32 to 126 (`?` for any other).
    fn glyph(&self, c: u8) -> Glyph {
        let c = if (FIRST..=LAST).contains(&c) { c } else { REPLACEMENT };
        let line = self.lines[(c - FIRST) as usize];
        Glyph::parse(line).expect("the font's glyphs parse (a test reads every one)")
    }

    /// The advance width of `glyphs`, in font units.
    fn advance(&self, glyphs: impl Iterator<Item = u8>) -> i64 {
        glyphs.map(|c| self.glyph(c).advance() as i64).sum()
    }

    /// Whether any of `glyphs` has a stroke.
    fn draws(&self, mut glyphs: impl Iterator<Item = u8>) -> bool {
        glyphs.any(|c| self.glyph(c).points().any(|p| p.is_some()))
    }

    /// Where to cut `text` so that it fits `bbox` at the floor with the
    /// ellipsis after it: the end, in bytes, of the longest prefix of whole
    /// characters that does. `None` when not even the ellipsis fits.
    fn cut(&self, text: &str, bbox: Rect) -> Option<usize> {
        let fits = |units: i64| fit(units, bbox, MIN_CAP_HEIGHT_UM) == MIN_CAP_HEIGHT_UM;
        let mut units = self.advance(ELLIPSIS.bytes());
        if !fits(units) {
            return None;
        }
        let mut end = 0;
        for (i, c) in text.char_indices() {
            units += self.advance(fold(c));
            if !fits(units) {
                break;
            }
            end = i + c.len_utf8();
        }
        Some(end)
    }

    /// Sets `glyphs` in `bbox` at a cap height that fits it ([`fit`]):
    /// aligned across, with descenders reaching the bottom.
    fn place(
        &self,
        glyphs: impl Iterator<Item = u8> + Clone,
        bbox: Rect,
        cap: u32,
        align: Align,
        pen: Pen,
        out: &mut Paths,
    ) {
        // Inside the box, by the fit. Rounding keeps order, so across, the
        // glyphs' offsets from the origin stay within [0, width], and width ≤
        // the box's width. Down, the lowest point is the baseline plus the
        // descent: the bottom. The highest is the baseline less 25·cap/21
        // rounded; the two roundings add less than 1 to 32·cap/21 ≤ the box's
        // height, so it can't pass the top either. The box is within
        // ±MAX_COORD, so no point is held back by `to_coord`.
        let width = round_half_up(scale(self.advance(glyphs.clone()), cap)) as i64;
        let descent = round_half_up(scale(DESCENT as i64, cap)) as i64;
        let room = bbox.x1 as i64 - bbox.x0 as i64 - width;
        let x = bbox.x0 as i64
            + match align {
                Align::Left => 0,
                Align::Centre => room / 2,
                Align::Right => room,
            };
        let baseline = bbox.y1 as i64 - descent;
        self.text(glyphs, Point::new(x as i32, baseline as i32), cap, pen, out);
    }

    /// [`text`].
    fn text(&self, glyphs: impl Iterator<Item = u8>, origin: Point, cap_height_um: u32, pen: Pen, out: &mut Paths) {
        if cap_height_um == 0 {
            return;
        }
        let at = |x: i64, y: i64| {
            Point::new(
                to_coord(origin.x as f64 + scale(x, cap_height_um)),
                to_coord(origin.y as f64 + scale(y, cap_height_um)),
            )
        };
        let mut stroke: Vec<Point> = Vec::new();
        let mut advance = 0i64;
        for c in glyphs {
            let glyph = self.glyph(c);
            for point in glyph.points() {
                match point {
                    Some((x, y)) => {
                        // Below a micrometre a unit, neighbours can round to
                        // one point; a stroke never repeats one.
                        let p = at(advance + x as i64, y as i64);
                        if stroke.last() != Some(&p) {
                            stroke.push(p);
                        }
                    }
                    None => flush(&mut stroke, pen, out),
                }
            }
            flush(&mut stroke, pen, out);
            advance += glyph.advance() as i64;
        }
    }
}

/// Ends a pen-down run: the stroke so far becomes a path.
fn flush(stroke: &mut Vec<Point>, pen: Pen, out: &mut Paths) {
    if !stroke.is_empty() {
        out.push(pen, stroke);
        stroke.clear();
    }
}

/// One glyph, borrowed from the font file.
#[derive(Clone, Copy, Debug)]
struct Glyph {
    /// The left and right bearings, in font units: where the glyph's
    /// advance begins and ends.
    left: i32,
    right: i32,
    /// The pairs after the bearings: points, and [`PEN_UP`] between
    /// strokes.
    pairs: &'static [u8],
}

impl Glyph {
    /// One line of the font file; `None` if it isn't a glyph.
    fn parse(line: &'static [u8]) -> Option<Glyph> {
        let count: usize = core::str::from_utf8(line.get(5..8)?).ok()?.trim_start().parse().ok()?;
        let pairs = line.get(8..)?;
        if count == 0 || pairs.len() != 2 * count {
            return None;
        }
        Some(Glyph { left: unit(pairs[0]), right: unit(pairs[1]), pairs: &pairs[2..] })
    }

    /// The advance width, in font units.
    fn advance(&self) -> i32 {
        self.right - self.left
    }

    /// The strokes' points in order, in font units from the left bearing
    /// and the baseline; `None` where the pen lifts.
    fn points(&self) -> impl Iterator<Item = Option<(i32, i32)>> + 'static {
        let left = self.left;
        let (pairs, _) = self.pairs.as_chunks::<2>();
        pairs
            .iter()
            .map(move |&[x, y]| if [x, y] == PEN_UP { None } else { Some((unit(x) - left, unit(y) - BASELINE)) })
    }
}

/// A coordinate from its character.
fn unit(c: u8) -> i32 {
    c as i32 - ZERO as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::MAX_COORD;
    use crate::hash::fnv1a32;
    use crate::rand::Mulberry32;
    use alloc::string::{String, ToString};

    /// The A3 profile's caption box, written out so that moving it there
    /// moves nothing pinned here.
    const A3_BOX: Rect = Rect::mm(8, 290, 404, 5);

    fn set(s: &str, origin: Point, cap: u32) -> Paths {
        let mut out = Paths::new();
        text(s, origin, cap, 0, &mut out);
        out
    }

    /// The advance in font units, from the width at 1 mm a unit.
    fn units(s: &str) -> i64 {
        text_width(s, 21_000) as i64 / 1_000
    }

    /// The narrowest box `s` fits at a cap height: its advance there,
    /// rounded up.
    fn width_at(s: &str, cap: u32) -> i32 {
        ((units(s) * cap as i64 + 20) / 21) as i32
    }

    /// The narrowest box `s` fits at the floor.
    fn floor_width(s: &str) -> i32 {
        width_at(s, MIN_CAP_HEIGHT_UM)
    }

    /// What `fold` makes of a character, as a string.
    fn folded(c: char) -> String {
        fold(c).map(char::from).collect()
    }

    fn rnd(r: &mut Mulberry32, lo: i64, hi: i64) -> i64 {
        lo + (r.next_f64() * (hi - lo + 1) as f64) as i64
    }

    /// Random text: printable ASCII, accented and other letters, combining
    /// accents, control characters.
    fn random_text(r: &mut Mulberry32, max: usize) -> String {
        let mut s = String::new();
        for _ in 0..rnd(r, 0, max as i64) {
            s.push(match rnd(r, 0, 24) {
                0 => '\u{7f}',
                1 => 'é',
                2 => '\n',
                3 => '€',
                4 => ' ',
                5 => '\u{301}',
                6 => 'ß',
                7 => char::from_u32(rnd(r, 0xc0, 0x17f) as u32).unwrap(),
                _ => char::from_u32(rnd(r, 32, 126) as u32).unwrap(),
            });
        }
        s
    }

    #[test]
    fn every_printable_glyph_parses() {
        assert_eq!(FONT.lines().count(), GLYPHS);
        let font = Font::new();
        let (mut top, mut bottom) = (0, 0);
        for c in FIRST..=LAST {
            let line = font.lines[(c - FIRST) as usize];
            let g = Glyph::parse(line).unwrap_or_else(|| panic!("{c:?} doesn't parse"));
            assert!(g.advance() > 0, "{c:?}");
            // Every pair is a point or a pen lift, every stroke has two
            // points or more, and the ink stays within the bearings and the
            // font's line.
            assert_eq!(g.pairs.len() % 2, 0, "{c:?}");
            for pair in g.pairs.as_chunks::<2>().0 {
                assert!(*pair == PEN_UP || pair.iter().all(|b| (b'A'..=b'z').contains(b)), "{c:?}: {pair:?}");
            }
            let mut run = 0;
            for p in g.points().chain([None]) {
                match p {
                    Some((x, y)) => {
                        assert!((0..=g.advance()).contains(&x), "{c:?} at x {x}");
                        assert!((-ASCENT..=DESCENT).contains(&y), "{c:?} at y {y}");
                        (top, bottom) = (top.min(y), bottom.max(y));
                        run += 1;
                    }
                    None => {
                        assert!(run != 1, "{c:?} has a one-point stroke");
                        run = 0;
                    }
                }
            }
            assert_eq!(font.glyph(c).pairs, g.pairs);
        }
        // The ascent and descent are the font's own.
        assert_eq!((top, bottom), (-ASCENT, DESCENT));
        // The last line, DEL, parses too, but isn't drawn.
        assert!(Glyph::parse(font.lines[95]).is_some());
        assert_eq!(font.glyph(127).pairs, font.glyph(b'?').pairs);
    }

    #[test]
    fn the_shortest_stroke_is_five_units() {
        // At 1 mm a unit: G's bar, 5 mm; the dots, about 5.7 mm round.
        let mut shortest = (f64::INFINITY, ' ');
        for c in FIRST..=LAST {
            for p in set(&char::from(c).to_string(), Point::new(0, 0), 21_000).iter() {
                if p.length() < shortest.0 {
                    shortest = (p.length(), char::from(c));
                }
            }
        }
        assert_eq!(shortest, (5_000.0, 'G'));
        let dot = set(".", Point::new(0, 0), 21_000).path(0).length();
        assert!((5_600.0..5_700.0).contains(&dot), "{dot}");
        // At the floor, 476 µm.
        let g = set("G", Point::new(0, 0), MIN_CAP_HEIGHT_UM);
        let bar = g.iter().map(|p| p.length()).fold(f64::INFINITY, |a, b| if b < a { b } else { a });
        assert_eq!(bar, 476.0);
    }

    #[test]
    fn the_space_has_no_strokes() {
        assert!(set(" ", Point::new(0, 0), 3_000).is_empty());
        assert!(set("   ", Point::new(0, 0), 3_000).is_empty());
        assert_eq!(text_width(" ", 21_000), 16_000);
        // A space moves the next glyph on.
        let a = set("I", Point::new(16_000, 0), 21_000);
        assert_eq!(set(" I", Point::new(0, 0), 21_000), a);
    }

    #[test]
    fn glyphs_are_the_fonts() {
        // L: bearings −10 and 7; strokes (−6, −12)–(−6, 9) and (−6, 9)–(6, 9).
        let p = Point::new;
        let l = set("L", p(100, 50_000), 21_000);
        assert_eq!(l.len(), 2);
        assert_eq!(l.path(0).points, [p(4_100, 29_000), p(4_100, 50_000)]);
        assert_eq!(l.path(1).points, [p(4_100, 50_000), p(16_100, 50_000)]);
        assert_eq!(text_width("L", 21_000), 17_000);
        // Each pen-down run is a path: H has three.
        assert_eq!(set("H", p(0, 0), 3_000).len(), 3);
    }

    #[test]
    fn h_is_exactly_the_cap_height_tall() {
        for cap in [1, 20, 21, 1_000, 2_500, 3_000, 3_333, 7_777, 100_000] {
            let h = set("H", Point::new(-3, 1_000), cap);
            let b = h.bounds().unwrap();
            assert_eq!((b.y0, b.y1), (1_000 - cap as i32, 1_000), "cap height {cap}");
        }
        assert!(set("H", Point::new(0, 0), 0).is_empty());
    }

    #[test]
    fn widths_add_up() {
        let s = "Flow field, seed 42: 2026-12-04";
        let sum: i64 = s.bytes().map(|c| Font::new().glyph(c).advance() as i64).sum();
        assert_eq!(units(s), sum);
        // At a whole number of micrometres a unit (a cap height a multiple of
        // 21), exactly.
        let parts: i32 = s.chars().map(|c| text_width(&c.to_string(), 21_000)).sum();
        assert_eq!(text_width(s, 21_000), parts);
        assert_eq!(text_width(s, 42_000), 2 * parts);
        // Otherwise within the rounding of the two parts.
        for cap in [1, 20, 2_500, 3_333] {
            let (a, b) = s.split_at(9);
            let whole = text_width(s, cap);
            assert!((whole - text_width(a, cap) - text_width(b, cap)).abs() <= 1, "cap height {cap}");
            assert_eq!(whole, round_half_up(sum as f64 * cap as f64 / 21.0) as i32);
        }
        // A glyph is set where the width of the text before it ends.
        let p = Point::new(7, 7);
        let mut two = set("A", p, 21_000);
        two.extend(&set("g", Point::new(p.x + text_width("A", 21_000), p.y), 21_000));
        assert_eq!(set("Ag", p, 21_000), two);
        assert_eq!(text_width("", 3_000), 0);
    }

    #[test]
    fn accented_letters_draw_as_their_base_letters() {
        let origin = Point::new(0, 5_000);
        for (accented, plain) in [
            ("Kármán örvény", "Karman orveny"),
            ("Árvíztűrő tükörfúrógép", "Arvizturo tukorfurogep"),
            ("ÁRVÍZTŰRŐ TÜKÖRFÚRÓGÉP", "ARVIZTURO TUKORFUROGEP"),
            // Decomposed, as macOS writes file names: the accents go.
            ("a\u{301}", "a"),
            ("Ka\u{301}rma\u{301}n o\u{308}rve\u{301}ny", "Karman orveny"),
            ("Straße, Æsir, Œuvre, Øre, Þórr", "Strasse, AEsir, OEuvre, Ore, Thorr"),
            ("đ Đ ð Ð ł Ł þ ı ĳ Ĳ ſ ŉ ħ Ħ ŀ Ŀ ĸ", "d D d D l L th i ij IJ s n h H l L k"),
            ("3×4, ¿qué? ¡olé!", "3x4, ?que? !ole!"),
        ] {
            assert_eq!(set(accented, origin, 2_500), set(plain, origin, 2_500), "{accented:?}");
            assert_eq!(text_width(accented, 2_500), text_width(plain, 2_500), "{accented:?}");
        }
        assert_eq!(folded('÷'), "?");
    }

    #[test]
    fn every_latin_letter_folds_to_ascii_letters() {
        for c in '\u{c0}'..='\u{17f}' {
            let f = folded(c);
            assert!(!f.contains('*'), "{c:?}");
            if !c.is_alphabetic() {
                assert!("×÷".contains(c), "{c:?}");
                continue;
            }
            assert!((1..=2).contains(&f.len()) && f.chars().all(|l| l.is_ascii_alphabetic()), "{c:?}: {f:?}");
            // Upper case starts upper (Þ is Th), lower case stays lower; and
            // a letter's other case folds to the same letters (the table's
            // pairs agree).
            assert_eq!(c.is_uppercase(), f.starts_with(|l: char| l.is_ascii_uppercase()), "{c:?}: {f:?}");
            assert_eq!(c.is_lowercase(), f.chars().all(|l| l.is_ascii_lowercase()), "{c:?}: {f:?}");
            for other in [
                c.to_uppercase().flat_map(folded_chars).collect::<String>(),
                c.to_lowercase().flat_map(folded_chars).collect(),
            ] {
                if !other.contains('?') {
                    assert_eq!(other.to_ascii_lowercase(), f.to_ascii_lowercase(), "{c:?}");
                }
            }
        }
    }

    fn folded_chars(c: char) -> impl Iterator<Item = char> {
        fold(c).map(char::from)
    }

    #[test]
    fn other_characters_draw_as_a_question_mark() {
        let origin = Point::new(0, 5_000);
        assert_eq!(set("\t\n\u{7f}€\u{a0}ǎ字", origin, 2_500), set("???????", origin, 2_500));
        assert_eq!(text_width("Ünïcödé ✓", 2_500), text_width("Unicode ?", 2_500));
        // The last character drawn: two strokes.
        assert_eq!(set("~", origin, 2_500).len(), 2);
        // The combining accents, U+0300 to U+036F, draw nothing, to both
        // ends; the characters just outside draw as '?'.
        assert_eq!(set("a\u{300}b\u{36f}c", origin, 2_500), set("abc", origin, 2_500));
        assert_eq!(set("a\u{2ff}b\u{370}c", origin, 2_500), set("a?b?c", origin, 2_500));
        let f = ['\u{2ff}', '\u{300}', '\u{36f}', '\u{370}'].map(folded);
        assert_eq!(f, ["?", "", "", "?"]);
    }

    #[test]
    fn captions_stay_inside_their_box_at_each_alignment() {
        let texts = ["Flow field, seed 42, 2026-12-04", "{[(|)]} gjpqy $@_", "W", "Kármán", ""];
        let boxes = [
            A3_BOX,
            Rect::new(-5_000, 1_000, 60_000, 5_000),
            Rect::new(3, 5, 9_000, 4_000),
            Rect::new(0, 0, 0, 0),
            Rect::new(1, 1, 0, 0),
        ];
        for s in texts {
            for bbox in boxes {
                for cap in [0, 300, 2_000, 2_500, 3_000, 10_000] {
                    let wanted = cap.max(MIN_CAP_HEIGHT_UM);
                    let fitted = fit_cap_height(s, bbox, wanted);
                    for align in [Align::Left, Align::Centre, Align::Right] {
                        let out = caption(s, bbox, cap, align, 0);
                        for &p in out.points() {
                            assert!(bbox.contains(p), "{s:?} in {bbox:?} at {cap}, {align:?}: {p:?}");
                        }
                        if fitted < MIN_CAP_HEIGHT_UM {
                            // Cut, or nothing: see captions_are_cut_at_the_floor.
                            continue;
                        }
                        // Set at the fitted height, from the aligned origin.
                        let width = text_width(s, fitted);
                        let room = bbox.x1 - bbox.x0 - width;
                        assert!(room >= 0);
                        let x = match align {
                            Align::Left => 0,
                            Align::Centre => room / 2,
                            Align::Right => room,
                        };
                        let baseline = bbox.y1 - round_half_up(7.0 * fitted as f64 / 21.0) as i32;
                        let origin = Point::new(bbox.x0 + x, baseline);
                        assert_eq!(out, set(s, origin, fitted), "{s:?} in {bbox:?} at {cap}, {align:?}");
                    }
                }
            }
        }
        // Descenders reach the bottom of the box exactly, and on a box too
        // short for the cap height, brackets reach its top.
        let bbox = Rect::new(0, 0, 100_000, 5_000);
        let b = caption("[gj]", bbox, 10_000, Align::Centre, 0).bounds().unwrap();
        assert_eq!(b.y1, 5_000);
        assert!((0..=3).contains(&b.y0), "{b:?}");
        // Centred: the same room on either side of the advance, to a µm.
        let width = text_width("[gj]", fit_cap_height("[gj]", bbox, 10_000));
        let left = (100_000 - width) / 2;
        assert!((left - (100_000 - left - width)).abs() <= 1);
        // The pen is the caption's.
        assert!(caption("[gj]", bbox, 2_500, Align::Left, 3).iter().all(|p| p.pen == 3));
    }

    #[test]
    fn captions_shrink_when_too_long() {
        // (It ends in a space, which doesn't count.)
        let long: String = "A caption far too long for its box. ".repeat(6);
        let shown = long.trim_end();
        let cap = fit_cap_height(&long, A3_BOX, 3_000);
        assert!((MIN_CAP_HEIGHT_UM..3_000).contains(&cap), "{cap}");
        assert_eq!(cap, fit_cap_height(shown, A3_BOX, 3_000));
        // The largest that fits: units·cap ≤ 21·width < units·(cap + 1).
        let u = units(shown);
        assert!(u * cap as i64 <= 21 * 404_000 && 21 * 404_000 < u * (cap as i64 + 1));
        assert!(text_width(shown, cap) <= 404_000);
        let out = caption(&long, A3_BOX, 3_000, Align::Left, 0);
        assert_eq!(out, set(shown, Point::new(8_000, 295_000 - round_half_up(7.0 * cap as f64 / 21.0) as i32), cap));
        // Too tall a cap height for the box: the font's line fits it.
        assert_eq!(fit_cap_height("Hi", A3_BOX, 10_000), 5_000 * 21 / 32);
        // A short caption keeps the height asked for.
        assert_eq!(fit_cap_height("Hi", A3_BOX, 2_500), 2_500);
        assert_eq!(fit_cap_height("", A3_BOX, 2_500), 0);
    }

    #[test]
    fn captions_are_cut_at_the_floor() {
        let floor = MIN_CAP_HEIGHT_UM;
        let baseline = 295_000 - round_half_up(7.0 * floor as f64 / 21.0) as i32;
        let origin = Point::new(8_000, baseline);
        // Too long for the box even at the floor: the longest prefix of whole
        // characters that fits with "..." after it, at the floor.
        let long: String = "Kármán örvény, seed 42. ".repeat(12);
        assert!(fit_cap_height(&long, A3_BOX, 2_500) < floor);
        let out = caption(&long, A3_BOX, 2_500, Align::Left, 0);
        let fits = |s: &str| fit_cap_height(s, A3_BOX, floor) == floor;
        // Prefixes only grow, so those that fit come first; the next one,
        // a character longer, doesn't.
        let ends: Vec<usize> = long.char_indices().map(|(i, c)| i + c.len_utf8()).collect();
        let fitting = ends.iter().take_while(|&&e| fits(&(long[..e].to_string() + "..."))).count();
        assert!(fitting > 0 && fitting < ends.len());
        let end = ends[fitting - 1];
        let shown = long[..end].trim_end_matches(' ').to_string() + "...";
        assert_eq!(out, set(&shown, origin, floor));
        assert!(out.points().iter().all(|&p| A3_BOX.contains(p)));
        // Aligned like any caption.
        let right = caption(&long, A3_BOX, 2_500, Align::Right, 0);
        let room = 404_000 - text_width(&shown, floor);
        assert_eq!(right, set(&shown, Point::new(8_000 + room, baseline), floor));
        // Spaces before the cut are left out: "Ab..." at the floor in a box
        // that holds "Ab ..." exactly.
        let bbox = Rect::new(0, 0, floor_width("Ab ..."), 5_000);
        let cut = caption("Ab cd", bbox, floor, Align::Left, 0);
        assert_eq!(cut, set("Ab...", Point::new(0, 5_000 - 667), floor));
        // Whole characters: a decomposed accent goes with its letter.
        let bbox = Rect::new(0, 0, floor_width("Ka..."), 5_000);
        assert_eq!(Font::new().cut("Ka\u{301}rman", bbox), Some(4));
        assert_eq!(Font::new().cut("Kármán", bbox), Some(3));
        assert_eq!(
            caption("Ka\u{301}rman", bbox, floor, Align::Left, 0),
            set("Ka...", Point::new(0, 5_000 - 667), floor)
        );
        // Only "..." fits: that is the caption; not even that: nothing.
        let dots = Rect::new(0, 0, floor_width("..."), 5_000);
        assert_eq!(caption("Kármán", dots, floor, Align::Left, 0), set("...", Point::new(0, 5_000 - 667), floor));
        let narrow = Rect::new(0, 0, floor_width("...") - 1, 5_000);
        assert!(caption("Kármán", narrow, floor, Align::Left, 0).is_empty());
        // A box shorter than the floor's line (32/21 of 2 mm, 3,048 µm)
        // holds nothing, however wide.
        assert!(!caption("Hi", Rect::new(0, 0, 100_000, 3_048), 2_500, Align::Left, 0).is_empty());
        assert!(caption("Hi", Rect::new(0, 0, 100_000, 3_047), 2_500, Align::Left, 0).is_empty());
        // A smaller cap height asked for is raised to the floor.
        for cap in [0, 1, 1_000, 1_999] {
            assert_eq!(caption("Hi", A3_BOX, cap, Align::Left, 0), caption("Hi", A3_BOX, floor, Align::Left, 0));
        }
        // Text that draws nothing gives nothing.
        assert!(caption("", A3_BOX, 2_500, Align::Left, 0).is_empty());
        assert!(caption("\u{301}\u{308}", A3_BOX, 2_500, Align::Left, 0).is_empty());
    }

    #[test]
    fn a_box_beyond_the_range_gives_nothing() {
        let m = MAX_COORD;
        for bbox in [
            Rect::new(m + 10, 0, m + 400_000, 5_000),
            Rect::new(i32::MIN, i32::MIN, i32::MAX, i32::MAX),
            Rect::new(0, -m - 1, 400_000, 5_000),
            // Beyond it by one corner's x or y alone.
            Rect::new(0, 0, m + 1, 5_000),
            Rect::new(0, 0, 100_000, m + 1),
        ] {
            assert!(caption("Hg", bbox, 2_500, Align::Left, 0).is_empty(), "{bbox:?}");
        }
        // Up to the range's edge, the caption is set.
        let edge = Rect::new(m - 100_000, m - 5_000, m, m);
        let out = caption("Hg", edge, 2_500, Align::Right, 0);
        assert!(!out.is_empty() && out.points().iter().all(|&p| edge.contains(p)));
    }

    #[test]
    fn trailing_spaces_are_left_out() {
        // "Hi" and 40 spaces, in a box that "Hi" fills at 2.5 mm: set as
        // "Hi" at 2.5 mm, at each alignment (the spaces would make it cut
        // at the floor).
        let spaced = "Hi".to_string() + &" ".repeat(40);
        let bbox = Rect::new(0, 0, width_at("Hi", 2_500), 5_000);
        assert!(fit_cap_height(&("Hi".to_string() + "..."), bbox, MIN_CAP_HEIGHT_UM) < MIN_CAP_HEIGHT_UM);
        // The advance, rounded, leaves a micrometre of room.
        let room = bbox.width() - text_width("Hi", 2_500);
        for (align, x) in [(Align::Left, 0), (Align::Centre, room / 2), (Align::Right, room)] {
            let hi = set("Hi", Point::new(x, 5_000 - 833), 2_500);
            assert_eq!(caption(&spaced, bbox, 2_500, align, 0), hi, "{align:?}");
        }
        assert_eq!(fit_cap_height(&spaced, bbox, 2_500), 2_500);
        // Aligned right in a wide box, it ends where "Hi" does; combining
        // accents among the spaces go too. Those within the text stay.
        let right = |s: &str| caption(s, A3_BOX, 2_500, Align::Right, 0);
        assert_eq!(right(&spaced), right("Hi"));
        assert_eq!(right("Hi \u{301}  \u{308}"), right("Hi"));
        assert_eq!(right("H \u{301} i "), right("H  i"));
        // Other white space at the end goes too; inside, it draws as '?'.
        assert_eq!(right("Hi\n"), right("Hi"));
        assert_eq!(right("Hi\t \u{a0}\r\n"), right("Hi"));
        assert_eq!(right("H\ni"), right("H?i"));
        // Leading spaces stay: they move the text on.
        let left = |s: &str| caption(s, A3_BOX, 2_500, Align::Left, 0);
        assert_ne!(left("  Hi"), left("Hi"));
        // Text that draws no stroke gives nothing: 2,000 spaces, spaces and
        // accents.
        for s in [" ".repeat(2_000), " \u{301} ".to_string(), "\u{301}".to_string(), String::new()] {
            for align in [Align::Left, Align::Centre, Align::Right] {
                assert!(caption(&s, A3_BOX, 2_500, align, 0).is_empty(), "{s:?}");
            }
            assert_eq!(fit_cap_height(&s, A3_BOX, 2_500), 0);
        }
        // At the cut, the spaces and accents just before it go: "ab \u{301}"
        // fits with "..." in a box made for "ab ...", and is set "ab...".
        let floor = MIN_CAP_HEIGHT_UM;
        let bbox = Rect::new(0, 0, floor_width("ab ..."), 5_000);
        assert_eq!(Font::new().cut("ab \u{301}cdef", bbox), Some(5));
        let out = caption("ab \u{301}cdef", bbox, floor, Align::Left, 0);
        assert_eq!(out, set("ab...", Point::new(0, 5_000 - 667), floor));
        let out = caption("ab \u{301} \u{308}cdef", bbox, floor, Align::Left, 0);
        assert_eq!(out, set("ab...", Point::new(0, 5_000 - 667), floor));
    }

    #[test]
    fn text_far_out_stays_in_range() {
        let out = set("Hg", Point::new(MAX_COORD, -MAX_COORD), 3_000);
        assert!(out.points().iter().all(|p| p.in_range()));
    }

    #[test]
    fn no_caption_repeats_a_point() {
        // Random texts, boxes, heights: every point inside the box, no
        // stroke with a point twice in a row.
        let mut r = Mulberry32::new(2026);
        let mut drawn = 0;
        for i in 0..1_500 {
            let s = random_text(&mut r, 60);
            let span = [10, 500, 5_000, 50_000, 400_000, 2_000_000][i % 6];
            let x0 = rnd(&mut r, -(MAX_COORD as i64) / 2, (MAX_COORD as i64) / 2) as i32;
            let y0 = rnd(&mut r, -(MAX_COORD as i64) / 2, (MAX_COORD as i64) / 2) as i32;
            let bbox = Rect::new(x0, y0, x0 + rnd(&mut r, 0, span) as i32, y0 + rnd(&mut r, 0, span / 4 + 3) as i32);
            let cap = rnd(&mut r, 0, 12_000) as u32;
            for align in [Align::Left, Align::Centre, Align::Right] {
                let out = caption(&s, bbox, cap, align, 1);
                for p in out.iter() {
                    assert!(p.points.iter().all(|&q| bbox.contains(q)), "{s:?} {bbox:?} {cap} {align:?}");
                    assert!(p.points.windows(2).all(|w| w[0] != w[1]), "a repeated point: {s:?} {bbox:?} {cap}");
                }
                drawn += out.len();
            }
        }
        assert!(drawn > 5_000, "{drawn}");
        // Text under a 21 µm cap height, where points round together.
        let every: String = (FIRST..=LAST).map(char::from).collect::<String>() + "Kármán örvény";
        for cap in 1..=42 {
            let out = set(&every, Point::new(-7, 3), cap);
            assert!(out.iter().all(|p| p.points.windows(2).all(|w| w[0] != w[1])), "cap height {cap}");
        }
    }

    #[test]
    fn captions_are_deterministic() {
        let s = "Flow field: seed 42, noise 0.35 (2026-12-04)";
        let a = caption(s, A3_BOX, 2_500, Align::Right, 0);
        assert_eq!(a, caption(s, A3_BOX, 2_500, Align::Right, 0));
        // The exact bits, pinned: a caption is part of a picture's paths, so
        // a change here needs a new engine version (README.md). The box is
        // written out, so moving the profile's doesn't move them.
        assert_eq!((a.len(), a.point_count()), (52, 438));
        assert_eq!(fnv1a32(&a.to_bin()), 3_099_315_801);
        // Folded and cut.
        let long: String = "Kármán örvény, Straße 7. ".repeat(10);
        let b = caption(&long, A3_BOX, 2_500, Align::Centre, 1);
        assert_eq!((b.len(), b.point_count(), fnv1a32(&b.to_bin())), (370, 2_395, 2_244_201_165));
    }
}
