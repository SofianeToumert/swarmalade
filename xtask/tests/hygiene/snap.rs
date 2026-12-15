//! The ratatui `Buffer` exemption for `.snap` files (HYG-2).

use crate::lex::{is_word_byte, line_end, skip_blanks, skip_ws};
use unicode_segmentation::UnicodeSegmentation;

/// The index past `lit` after whitespace at `p`.
fn lit(b: &[u8], p: usize, lit: &[u8]) -> Option<usize> {
    let p = skip_ws(b, p);
    b[p..].starts_with(lit).then_some(p + lit.len())
}

/// The `Rect` field `name: N` after whitespace at `p`: `N` and the index past it.
fn rect_field(b: &[u8], p: usize, name: &[u8]) -> Option<(usize, usize)> {
    let p = skip_ws(b, lit(b, p, name)?);
    let n = b[p..].iter().take_while(|c| c.is_ascii_digit()).count();
    let v = std::str::from_utf8(&b[p..p + n])
        .ok()?
        .parse::<u16>()
        .ok()?;
    Some((usize::from(v), p + n))
}

/// Whether the `content` key at `i` is the field of a ratatui `Buffer` as
/// `Buffer`'s `Debug` prints it, and nothing else: `Buffer {`, then
/// `area: Rect { x: N, y: N, width: W, height: H },`, then `content: [` holding
/// exactly `H` single-line quoted rows, each followed by `,`, then `],` and
/// `styles: [`. A row holds `W` characters, or fewer when ratatui's
/// `// hidden by multi-width symbols` comment follows it (wide glyphs). Its
/// rows are rendered cells, exempt in `.snap` files (HYG-2).
pub(crate) fn ratatui_buffer_content(b: &[u8], i: usize) -> bool {
    let Some(open) = b[..i].windows(8).rposition(|w| w == b"Buffer {") else {
        return false;
    };
    if open > 0 && is_word_byte(b[open - 1]) {
        return false;
    }
    let shape = || -> Option<()> {
        let p = lit(b, lit(b, open, b"Buffer {")?, b"area: Rect {")?;
        let (_, p) = rect_field(b, p, b"x:")?;
        let (_, p) = rect_field(b, lit(b, p, b",")?, b"y:")?;
        let (width, p) = rect_field(b, lit(b, p, b",")?, b"width:")?;
        let (height, p) = rect_field(b, lit(b, p, b",")?, b"height:")?;
        let p = lit(b, lit(b, p, b"}")?, b",")?;
        if skip_ws(b, p) != i || width == 0 || height == 0 {
            return None;
        }
        let mut p = lit(b, lit(b, i, b"content:")?, b"[")?;
        for _ in 0..height {
            let q = skip_ws(b, p);
            if b.get(q) != Some(&b'"') {
                return None;
            }
            let close = q + 1 + b[q + 1..].iter().position(|&c| c == b'"' || c == b'\n')?;
            if b[close] != b'"' {
                return None;
            }
            let row = std::str::from_utf8(&b[q + 1..close]).ok()?;
            let cells = row.chars().count();
            (row.graphemes(true).count() == cells).then_some(())?;
            p = lit(b, close + 1, b",")?;
            let c = skip_blanks(b, p);
            if b[c..].starts_with(b"// hidden by multi-width symbols: ") {
                p = line_end(b, c);
                (cells < width).then_some(())?;
            } else {
                (cells == width).then_some(())?;
            }
        }
        lit(b, lit(b, lit(b, p, b"],")?, b"styles:")?, b"[").map(|_| ())
    };
    shape().is_some()
}
