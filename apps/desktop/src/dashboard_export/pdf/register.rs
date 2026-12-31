//! The architecture register as a PDF (OrdinDesktop.md DSK-RG-5): texts, tables and drawings made of
//! boxes, lines and words. A drawing stays with the title and texts before it, and what follows goes on under
//! it: on portrait A4 when it can be read there, else on landscape A4. One too large to be read on A4 has a
//! larger page, and only one too large for A0 is cut over several.

use ordin_service_api::commands::register::{
    BoxForm, DocPart, DocShape, LineStyle, RegisterDocument, Tone,
};

use super::{
    assemble_sized, literal, Font, BODY_SIZE, CELL_SIZE, HEADING_SIZE, MARGIN, PAGE_H, PAGE_W,
    SUBTITLE_SIZE, TITLE_SIZE,
};

/// The smallest text a page shows, in points.
const TEXT_MIN: f32 = 6.0;
/// The smallest text at which a drawing is read with ease: it keeps its place on the page down to this size.
const TEXT_EASY: f32 = 7.5;
/// The size of a box's lines and of a line's label, in the drawing's own units.
const BOX_TEXT: f32 = 12.0;
const LABEL_TEXT: f32 = 10.0;
/// The room a drawing's words may take under it; longer words go on to the next page.
const SAYS_MAX_H: f32 = 160.0;
const PART_H: f32 = 14.0;
/// The sheets a drawing may take, counted from A4: A4, A3, A2, A1 and A0.
const SHEETS: i32 = 5;

/// Helvetica's character widths from space to `~`, in thousandths of the size.
const WIDTHS: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667,
    611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500,
    222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];

fn char_width(c: char, size: f32, bold: bool) -> f32 {
    let thousandths = (c as usize)
        .checked_sub(32)
        .and_then(|n| WIDTHS.get(n))
        .map_or(600.0, |w| f32::from(*w));
    // Helvetica-Bold is about a fourteenth wider.
    thousandths / 1000.0 * size * if bold { 1.07 } else { 1.0 }
}

fn width_of(text: &str, size: f32, bold: bool) -> f32 {
    text.chars().map(|c| char_width(c, size, bold)).sum()
}

/// `text` on lines of at most `width` points; a word wider than a line goes on to the next.
fn wrapped(text: &str, size: f32, bold: bool, width: f32) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.lines() {
        let mut line = String::new();
        let mut used = 0.0;
        for word in paragraph.split_whitespace() {
            let long = width_of(word, size, bold);
            let gap = if line.is_empty() {
                0.0
            } else {
                char_width(' ', size, bold)
            };
            if !line.is_empty() && used + gap + long > width {
                lines.push(std::mem::take(&mut line));
                used = 0.0;
            } else if !line.is_empty() {
                line.push(' ');
                used += gap;
            }
            for c in word.chars() {
                let w = char_width(c, size, bold);
                if !line.is_empty() && used + w > width {
                    lines.push(std::mem::take(&mut line));
                    used = 0.0;
                }
                line.push(c);
                used += w;
            }
        }
        lines.push(line);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

/// `text` cut to `width` points, ending with `...` when cut.
fn cut(text: &str, size: f32, bold: bool, width: f32) -> String {
    if width_of(text, size, bold) <= width {
        return text.to_owned();
    }
    let room = width - width_of("...", size, bold);
    let mut used = 0.0;
    let kept: String = text
        .chars()
        .take_while(|c| {
            used += char_width(*c, size, bold);
            used <= room
        })
        .collect();
    format!("{}...", kept.trim_end())
}

struct Sheet {
    content: String,
    width: f32,
    height: f32,
}

struct Book {
    done: Vec<Sheet>,
    page: Sheet,
    y: f32,
}

/// A page with nothing on it, `larger` sheets above A4: each is the one before with its sides times √2.
fn blank(landscape: bool, larger: i32) -> Sheet {
    let times = std::f32::consts::SQRT_2.powi(larger);
    let (width, height) = if landscape {
        (PAGE_H * times, PAGE_W * times)
    } else {
        (PAGE_W * times, PAGE_H * times)
    };
    Sheet {
        content: String::new(),
        width,
        height,
    }
}

impl Book {
    /// An A4 page of the wanted form with nothing on it.
    fn fresh(&mut self, landscape: bool) {
        self.fresh_sheet(landscape, 0);
    }

    fn fresh_sheet(&mut self, landscape: bool, larger: i32) {
        let page = std::mem::replace(&mut self.page, blank(landscape, larger));
        if !page.content.is_empty() {
            self.done.push(page);
        }
        self.y = self.page.height - MARGIN;
    }

    /// Whether the page is larger than A4.
    fn large(&self) -> bool {
        self.page.width.max(self.page.height) > PAGE_H + 1.0
    }

    fn landscape(&self) -> bool {
        self.page.width > self.page.height
    }

    fn inner_width(&self) -> f32 {
        self.page.width - 2.0 * MARGIN
    }

    fn room(&self) -> f32 {
        self.y - MARGIN
    }

    fn need(&mut self, height: f32) {
        if self.room() < height {
            self.fresh(self.landscape());
        }
    }

    fn put(&mut self, x: f32, y: f32, size: f32, bold: bool, text: &str) {
        let font = if bold { Font::Bold } else { Font::Regular }.name();
        self.page.content.push_str(&format!(
            "BT /{font} {size:.2} Tf {x:.2} {y:.2} Td ({}) Tj ET\n",
            literal(text)
        ));
    }

    /// Lines of text down the page, on to the next one when this is full.
    fn write(&mut self, text: &str, size: f32, bold: bool) {
        for line in wrapped(text, size, bold, self.inner_width()) {
            self.need(size * 1.4);
            let y = self.y - size;
            self.put(MARGIN, y, size, bold, &line);
            self.y -= size * 1.4;
        }
    }

    fn row(&mut self, cells: &[Vec<String>], widths: &[f32], bold: bool) {
        let mut x = MARGIN;
        for (cell, width) in cells.iter().zip(widths) {
            for (n, line) in cell.iter().enumerate() {
                let y = self.y - CELL_SIZE - n as f32 * CELL_LINE;
                self.put(x, y, CELL_SIZE, bold, line);
            }
            x += width;
        }
        self.y -= row_height(cells);
        let (y, right) = (self.y + 3.0, self.page.width - MARGIN);
        self.page.content.push_str(&format!(
            "0.75 G 0.5 w {MARGIN:.2} {y:.2} m {right:.2} {y:.2} l S 0 G\n"
        ));
    }

    /// A table whose column names repeat on each page it goes on to.
    fn table(&mut self, columns: &[String], rows: &[Vec<String>]) {
        let widths = column_widths(columns, rows, self.inner_width());
        let laid = |cells: &[String], bold: bool| -> Vec<Vec<String>> {
            cells
                .iter()
                .zip(&widths)
                .map(|(cell, width)| wrapped(cell, CELL_SIZE, bold, width - 6.0))
                .collect()
        };
        let names = laid(columns, true);
        let first = rows.first().map_or(0.0, |r| row_height(&laid(r, false)));
        self.need(row_height(&names) + first);
        self.row(&names, &widths, true);
        for row in rows {
            let cells = laid(row, false);
            if self.room() < row_height(&cells) {
                self.fresh(self.landscape());
                self.row(&names, &widths, true);
            }
            self.row(&cells, &widths, false);
        }
        self.y -= 8.0;
    }
}

const CELL_LINE: f32 = CELL_SIZE * 1.25;

fn row_height(cells: &[Vec<String>]) -> f32 {
    let lines = cells.iter().map(Vec::len).max().unwrap_or(1);
    lines as f32 * CELL_LINE + 5.0
}

/// Half of the width shared equally, the other half by what the columns hold.
fn column_widths(columns: &[String], rows: &[Vec<String>], width: f32) -> Vec<f32> {
    let longest: Vec<f32> = (0..columns.len())
        .map(|c| {
            let cells = rows.iter().filter_map(|row| row.get(c));
            cells
                .chain([&columns[c]])
                .map(|text| width_of(text, CELL_SIZE, false))
                .fold(0.0, f32::max)
                .clamp(40.0, 260.0)
        })
        .collect();
    let total: f32 = longest.iter().sum();
    let equal = width / columns.len() as f32;
    longest
        .iter()
        .map(|w| 0.5 * equal + 0.5 * width * w / total)
        .collect()
}

/// The fill and the outline of a tone, readable when printed in grey.
fn colours(tone: Tone) -> ([f32; 3], [f32; 3]) {
    match tone {
        Tone::Plain => ([1.0, 1.0, 1.0], [0.35, 0.35, 0.35]),
        Tone::Main => ([0.88, 0.92, 0.99], [0.16, 0.31, 0.62]),
        Tone::Good => ([0.87, 0.95, 0.88], [0.13, 0.42, 0.18]),
        Tone::Waiting => ([1.0, 0.95, 0.82], [0.52, 0.34, 0.04]),
        Tone::Danger => ([0.99, 0.89, 0.87], [0.62, 0.14, 0.11]),
        Tone::Quiet => ([0.95, 0.95, 0.95], [0.5, 0.5, 0.5]),
    }
}

/// Where a part of a drawing lies on a page: the page's point of the part's top left corner, the part's
/// own corner in the drawing, and the scale.
struct Canvas {
    left: f32,
    top: f32,
    from: (f32, f32),
    scale: f32,
}

impl Canvas {
    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        (
            self.left + (x - self.from.0) * self.scale,
            self.top - (y - self.from.1) * self.scale,
        )
    }

    fn path(&self, start: (f32, f32), steps: &[Step]) -> String {
        let point = |(x, y): (f32, f32)| {
            let (x, y) = self.at(x, y);
            format!("{x:.2} {y:.2}")
        };
        let mut out = format!("{} m ", point(start));
        for step in steps {
            match step {
                Step::To(p) => out.push_str(&format!("{} l ", point(*p))),
                Step::Bend(a, b, p) => {
                    out.push_str(&format!("{} {} {} c ", point(*a), point(*b), point(*p)));
                }
            }
        }
        out
    }
}

enum Step {
    To((f32, f32)),
    Bend((f32, f32), (f32, f32), (f32, f32)),
}

/// The outline of a box, and the strokes drawn over it.
fn outline(canvas: &Canvas, form: BoxForm, x: f32, y: f32, w: f32, h: f32) -> (String, String) {
    use Step::{Bend, To};
    let (r, b) = (x + w, y + h);
    let closed = |start, steps: &[Step]| format!("{}h ", canvas.path(start, steps));
    let none = String::new();
    match form {
        BoxForm::Square => (closed((x, y), &[To((r, y)), To((r, b)), To((x, b))]), none),
        BoxForm::Rounded => {
            let c = (w.min(h) * 0.2).min(12.0);
            let steps = [
                To((r - c, y)),
                Bend((r, y), (r, y), (r, y + c)),
                To((r, b - c)),
                Bend((r, b), (r, b), (r - c, b)),
                To((x + c, b)),
                Bend((x, b), (x, b), (x, b - c)),
                To((x, y + c)),
                Bend((x, y), (x, y), (x + c, y)),
            ];
            (closed((x + c, y), &steps), none)
        }
        BoxForm::Drum => {
            let d = (h * 0.12).min(10.0);
            let steps = [
                Bend((x, y - d * 0.33), (r, y - d * 0.33), (r, y + d)),
                To((r, b - d)),
                Bend((r, b + d * 0.33), (x, b + d * 0.33), (x, b - d)),
            ];
            let lid = [Bend((x, y + d * 2.33), (r, y + d * 2.33), (r, y + d))];
            (closed((x, y + d), &steps), canvas.path((x, y + d), &lid))
        }
        BoxForm::Pipe => {
            let d = (w * 0.08).min(10.0);
            let steps = [
                To((r - d, y)),
                Bend((r + d * 0.33, y), (r + d * 0.33, b), (r - d, b)),
                To((x + d, b)),
                Bend((x - d * 0.33, b), (x - d * 0.33, y), (x + d, y)),
            ];
            let end = [Bend((r - d * 2.33, y), (r - d * 2.33, b), (r - d, b))];
            (closed((x + d, y), &steps), canvas.path((r - d, y), &end))
        }
        BoxForm::Hexagon => {
            let d = (w * 0.12).min(h * 0.5);
            let m = y + h / 2.0;
            let steps = [
                To((r - d, y)),
                To((r, m)),
                To((r - d, b)),
                To((x + d, b)),
                To((x, m)),
            ];
            (closed((x + d, y), &steps), none)
        }
        BoxForm::Shield => {
            let (m, low) = (x + w / 2.0, y + h * 0.65);
            let steps = [
                To((r, y)),
                To((r, low)),
                Bend((r, b - h * 0.1), (m + w * 0.2, b), (m, b)),
                Bend((m - w * 0.2, b), (x, b - h * 0.1), (x, low)),
            ];
            (closed((x, y), &steps), none)
        }
        BoxForm::Cloud => {
            let p = |fx: f32, fy: f32| (x + w * fx, y + h * fy);
            let steps = [
                Bend(p(-0.03, 0.95), p(-0.03, 0.4), p(0.14, 0.4)),
                Bend(p(0.14, 0.05), p(0.4, -0.05), p(0.48, 0.18)),
                Bend(p(0.6, -0.08), p(0.86, 0.05), p(0.84, 0.36)),
                Bend(p(1.03, 0.38), p(1.03, 0.95), p(0.86, 1.0)),
            ];
            (closed(p(0.14, 1.0), &steps), none)
        }
    }
}

fn paint(tone: Tone) -> String {
    let (fill, edge) = colours(tone);
    let of = |c: [f32; 3]| format!("{:.2} {:.2} {:.2}", c[0], c[1], c[2]);
    format!("{} rg {} RG ", of(fill), of(edge))
}

/// Text centred on `x`, with its foot at `y`, in points of the page.
fn centred(x: f32, y: f32, size: f32, bold: bool, text: &str) -> String {
    let font = if bold { Font::Bold } else { Font::Regular }.name();
    let x = x - width_of(text, size, bold) / 2.0;
    format!(
        "BT 0.1 g /{font} {size:.2} Tf {x:.2} {y:.2} Td ({}) Tj ET\n",
        literal(text)
    )
}

fn draw(canvas: &Canvas, shape: &DocShape) -> String {
    let scale = canvas.scale;
    match shape {
        DocShape::Box {
            x,
            y,
            width,
            height,
            form,
            tone,
            dashed,
            lines,
        } => {
            let (outline, over) = outline(canvas, *form, *x, *y, *width, *height);
            let dash = if *dashed { "[4 3] 0 d " } else { "" };
            let mut out = format!("q {}1 w {dash}{outline}B ", paint(*tone));
            if !over.is_empty() {
                out.push_str(&format!("{over}S "));
            }
            out.push_str("Q\n");
            let size = BOX_TEXT * scale;
            let step = size * 1.25;
            let (middle, centre) = canvas.at(x + width / 2.0, y + height / 2.0);
            let mut foot = centre + step * lines.len() as f32 / 2.0 - size * 0.95;
            for (n, line) in lines.iter().enumerate() {
                let bold = n == 0;
                let line = cut(line, size, bold, (width - 8.0).max(1.0) * scale);
                out.push_str(&centred(middle, foot, size, bold, &line));
                foot -= step;
            }
            out
        }
        DocShape::Line {
            points,
            style,
            arrow,
            tone,
            label,
        } => {
            let steps: Vec<Step> = points[1..].iter().map(|p| Step::To(*p)).collect();
            let path = canvas.path(points[0], &steps);
            let edge = colours(*tone).1;
            let edge = format!("{:.2} {:.2} {:.2}", edge[0], edge[1], edge[2]);
            let mut out = match style {
                LineStyle::Solid => format!("q {edge} RG 1.2 w {path}S Q\n"),
                LineStyle::Dashed => format!("q {edge} RG 1.2 w [6 4] 0 d {path}S Q\n"),
                LineStyle::Dotted => format!("q {edge} RG 1.4 w 1 J [0.1 3.5] 0 d {path}S Q\n"),
                // A wide line with a narrow white one on it.
                LineStyle::Double => {
                    format!("q {edge} RG 3.4 w {path}S 1 G 1.4 w {path}S Q\n")
                }
            };
            let page: Vec<(f32, f32)> = points.iter().map(|(x, y)| canvas.at(*x, *y)).collect();
            let last = page[page.len() - 1];
            let before = page.iter().rev().find(|p| **p != last);
            if let (true, Some(before)) = (*arrow, before) {
                let (dx, dy) = (last.0 - before.0, last.1 - before.1);
                let long = dx.hypot(dy);
                let (dx, dy) = (dx / long * 7.0, dy / long * 7.0);
                let (bx, by) = (last.0 - dx, last.1 - dy);
                out.push_str(&format!(
                    "q {edge} rg {:.2} {:.2} m {:.2} {:.2} l {:.2} {:.2} l h f Q\n",
                    last.0,
                    last.1,
                    bx - dy * 0.45,
                    by + dx * 0.45,
                    bx + dy * 0.45,
                    by - dx * 0.45,
                ));
            }
            if let Some(label) = label {
                // On white, over the middle of the line's middle stretch.
                let (a, b) = (page[(page.len() - 1) / 2], page[(page.len() - 1) / 2 + 1]);
                let (x, y) = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
                let size = LABEL_TEXT * scale;
                let wide = width_of(label, size, false) + 4.0;
                out.push_str(&format!(
                    "q 1 g {:.2} {:.2} {wide:.2} {:.2} re f Q\n",
                    x - wide / 2.0,
                    y - size * 0.6,
                    size * 1.2
                ));
                out.push_str(&centred(x, y - size * 0.35, size, false, label));
            }
            out
        }
        DocShape::Words {
            x,
            y,
            size,
            bold,
            text,
        } => {
            let (x, y) = canvas.at(*x, *y);
            let font = if *bold { Font::Bold } else { Font::Regular }.name();
            format!(
                "BT 0.1 g /{font} {:.2} Tf {x:.2} {y:.2} Td ({}) Tj ET\n",
                size * scale,
                literal(text)
            )
        }
    }
}

/// The size of the smallest text of a drawing, in its own units.
fn smallest(shapes: &[DocShape]) -> Option<f32> {
    let sizes = shapes.iter().filter_map(|shape| match shape {
        DocShape::Box { lines, .. } => (!lines.is_empty()).then_some(BOX_TEXT),
        DocShape::Line { label, .. } => label.as_ref().map(|_| LABEL_TEXT),
        DocShape::Words { size, .. } => Some(*size),
    });
    sizes.reduce(f32::min)
}

/// The corners of what a shape covers, its text included.
fn reach(shape: &DocShape) -> [f32; 4] {
    match shape {
        DocShape::Box {
            x,
            y,
            width,
            height,
            ..
        } => [*x, *y, x + width, y + height],
        DocShape::Line { points, label, .. } => {
            let around = label
                .as_ref()
                .map_or(8.0, |l| width_of(l, LABEL_TEXT, false) / 2.0 + 8.0);
            let mut all = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
            for (x, y) in points {
                all = [
                    all[0].min(x - around),
                    all[1].min(y - around),
                    all[2].max(x + around),
                    all[3].max(y + around),
                ];
            }
            all
        }
        DocShape::Words {
            x,
            y,
            size,
            bold,
            text,
        } => [*x, y - size, x + width_of(text, *size, *bold), y + size],
    }
}

struct Drawing<'a> {
    width: f32,
    height: f32,
    shapes: &'a [DocShape],
    says: &'a str,
}

/// A text that stands before a drawing on the same page: its size, whether it is bold and the room after it.
struct Lead<'a>(&'a str, f32, bool, f32);

/// The page a drawing asks for: its form, how many sheets above A4, the scale there, and whether even the
/// largest leaves its text too small.
#[derive(Clone, Copy)]
struct Place {
    landscape: bool,
    larger: i32,
    scale: f32,
    cut: bool,
}

/// The height of `text` with `more` room after it, on lines of `width` points.
fn tall(text: &str, size: f32, bold: bool, more: f32, width: f32) -> f32 {
    wrapped(text, size, bold, width).len() as f32 * size * 1.4 + more
}

impl Drawing<'_> {
    fn text(&self) -> f32 {
        smallest(self.shapes).unwrap_or(TEXT_MIN)
    }

    /// The room its words take under it; none when they are so long that they go on to the next page.
    fn under(&self, width: f32) -> f32 {
        Some(tall(self.says, BODY_SIZE, false, 8.0, width))
            .filter(|h| *h <= SAYS_MAX_H)
            .unwrap_or(0.0)
    }

    /// The scale at which it fits `width` by `height` points with its words under it; never enlarged.
    fn fit(&self, width: f32, height: f32) -> f32 {
        ((width / self.width).min((height - self.under(width)) / self.height)).min(1.0)
    }

    /// The smallest page on which it can be read under what stands before it. Portrait, unless its text
    /// would be small there and landscape shows it larger.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-11
    // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-13
    fn place(&self, lead: &[Lead]) -> Place {
        let text = self.text();
        let on = |landscape: bool, larger: i32| {
            let sheet = blank(landscape, larger);
            let inner = sheet.width - 2.0 * MARGIN;
            let before: f32 = lead.iter().map(|l| tall(l.0, l.1, l.2, l.3, inner)).sum();
            self.fit(inner, sheet.height - 2.0 * MARGIN - before)
        };
        let best = |larger: i32| {
            let (portrait, landscape) = (on(false, larger), on(true, larger));
            if text * portrait >= TEXT_EASY || portrait >= landscape {
                (false, portrait)
            } else {
                (true, landscape)
            }
        };
        let readable = (0..SHEETS).find(|larger| text * best(*larger).1 >= TEXT_MIN);
        let larger = readable.unwrap_or(SHEETS - 1);
        let (landscape, scale) = best(larger);
        Place {
            landscape,
            larger,
            scale,
            cut: readable.is_none(),
        }
    }
}

impl Book {
    /// A drawing, scaled to its page and never enlarged. It stays on the page in hand when it can be read
    /// there, else it takes the page of its `place` and is cut over several when A0 is not enough.
    /// `expected` says that the page in hand was opened for it.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-11
    // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-13
    fn drawing(&mut self, of: &Drawing, expected: bool, part_of: &dyn Fn(usize, usize) -> String) {
        let text = of.text();
        let here = of.fit(self.inner_width(), self.room());
        let least = if expected { TEXT_MIN - 0.01 } else { TEXT_EASY };
        let stays = text * here >= least || here >= 0.95;
        let Place {
            landscape,
            larger,
            scale,
            cut,
        } = if stays {
            Place {
                landscape: self.landscape(),
                larger: 0,
                scale: here,
                cut: false,
            }
        } else {
            of.place(&[])
        };
        if !stays {
            self.fresh_sheet(landscape, larger);
        }
        let scale = if cut { TEXT_MIN / text } else { scale };
        let under = of.under(self.inner_width());
        let whole = self.room() - under;

        let part_w = self.inner_width() / scale;
        let part_h = if cut {
            (whole - PART_H) / scale
        } else {
            of.height
        };
        let across = if cut {
            (of.width / part_w).ceil() as usize
        } else {
            1
        };
        let down = if cut {
            (of.height / part_h).ceil() as usize
        } else {
            1
        };
        let parts = across * down;
        for n in 0..parts {
            if n > 0 {
                self.fresh_sheet(landscape, larger);
            }
            if parts > 1 {
                let y = self.y - CELL_SIZE;
                self.put(MARGIN, y, CELL_SIZE, false, &part_of(n + 1, parts));
                self.y -= PART_H;
            }
            let from = ((n % across) as f32 * part_w, (n / across) as f32 * part_h);
            let shown = (
                part_w.min(of.width - from.0),
                part_h.min(of.height - from.1),
            );
            let canvas = Canvas {
                left: MARGIN,
                top: self.y,
                from,
                scale,
            };
            if parts > 1 {
                let foot = self.y - shown.1 * scale;
                self.page.content.push_str(&format!(
                    "q {MARGIN:.2} {foot:.2} {:.2} {:.2} re W n\n",
                    shown.0 * scale,
                    shown.1 * scale
                ));
            }
            for shape in of.shapes {
                let [left, top, right, bottom] = reach(shape);
                let here = right >= from.0
                    && left <= from.0 + shown.0
                    && bottom >= from.1
                    && top <= from.1 + shown.1;
                if parts == 1 || here {
                    self.page.content.push_str(&draw(&canvas, shape));
                }
            }
            if parts > 1 {
                self.page.content.push_str("Q\n");
            }
            self.y -= shown.1 * scale;
        }
        self.y -= 8.0;
        let large = self.large();
        if under == 0.0 {
            self.fresh(!large && self.landscape());
        }
        self.write(of.says, BODY_SIZE, false);
        self.y -= BODY_SIZE;
        // What follows a drawing on a larger sheet goes on to A4.
        if self.large() {
            self.fresh(false);
        }
    }

    fn heading(&mut self, text: &str) {
        self.need(HEADING_SIZE * 1.4 + 4.0 * BODY_SIZE * 1.4);
        self.write(text, HEADING_SIZE, true);
        self.y -= 6.0;
    }

    /// Every page with its number at the foot.
    fn finish(mut self) -> Vec<u8> {
        self.fresh(false);
        for (n, page) in self.done.iter_mut().enumerate() {
            let number = centred(
                page.width / 2.0,
                MARGIN / 2.0,
                CELL_SIZE,
                false,
                &format!("{}", n + 1),
            );
            page.content.push_str(&number);
        }
        let pages: Vec<_> = self
            .done
            .iter()
            .map(|page| (page.content.as_str(), page.width, page.height))
            .collect();
        assemble_sized(&pages)
    }
}

fn drawing_of(part: &DocPart) -> Option<Drawing<'_>> {
    match part {
        DocPart::Drawing {
            width,
            height,
            shapes,
            says,
        } => Some(Drawing {
            width: *width,
            height: *height,
            shapes,
            says,
        }),
        _ => None,
    }
}

pub(in crate::dashboard_export) fn write(
    document: &RegisterDocument,
    part_of: &dyn Fn(usize, usize) -> String,
) -> Vec<u8> {
    let mut book = Book {
        done: Vec::new(),
        page: blank(false, 0),
        y: PAGE_H - MARGIN,
    };
    for (n, section) in document.sections.iter().enumerate() {
        // The title, the heading and the texts before the section's first drawing stay with it.
        let first = section
            .parts
            .iter()
            .position(|part| !matches!(part, DocPart::Text { .. }));
        let drawn = first.and_then(|at| Some((at, drawing_of(section.parts.get(at)?)?)));
        let mut lead = Vec::new();
        if n == 0 {
            lead.push(Lead(&document.title, TITLE_SIZE, true, 0.0));
            lead.push(Lead(&document.as_of, SUBTITLE_SIZE, false, 0.0));
        }
        lead.push(Lead(
            &section.heading,
            HEADING_SIZE,
            true,
            HEADING_SIZE + 6.0,
        ));
        for part in &section.parts[..first.unwrap_or(0)] {
            if let DocPart::Text { text } = part {
                lead.push(Lead(text, BODY_SIZE, false, BODY_SIZE * 0.6));
            }
        }
        let place = drawn.as_ref().map(|(_, of)| of.place(&lead));
        // A drawing that must be cut has its pages to itself.
        let place = place.filter(|place| !place.cut);
        let (landscape, larger) = place.map_or((false, 0), |p| (p.landscape, p.larger));
        if larger > 0 || book.large() || landscape != book.landscape() {
            book.fresh_sheet(landscape, larger);
        } else if let (Some(place), Some((_, of))) = (place, &drawn) {
            let inner = book.inner_width();
            let before: f32 = lead.iter().map(|l| tall(l.0, l.1, l.2, l.3, inner)).sum();
            book.need(before + of.height * place.scale + of.under(inner));
        }
        if n == 0 {
            book.write(&document.title, TITLE_SIZE, true);
            book.write(&document.as_of, SUBTITLE_SIZE, false);
        }
        book.y -= HEADING_SIZE;
        book.heading(&section.heading);
        for (at, part) in section.parts.iter().enumerate() {
            match part {
                DocPart::Text { text } => {
                    book.write(text, BODY_SIZE, false);
                    book.y -= BODY_SIZE * 0.6;
                }
                DocPart::Table { columns, rows } => book.table(columns, rows),
                DocPart::Drawing { .. } => {
                    if let Some(of) = drawing_of(part) {
                        let expected = place.is_some() && first == Some(at);
                        book.drawing(&of, expected, part_of);
                    }
                }
            }
        }
    }
    book.finish()
}

#[cfg(test)]
mod tests {
    use lopdf::{Document, Object};
    use serde_json::{json, Value};

    use super::*;

    fn render(sections: Value) -> Vec<(bool, String)> {
        let document = json!({ "title": "Architecture register", "as_of": "26 December 2026", "sections": sections });
        let document: RegisterDocument = serde_json::from_value(document).unwrap();
        read(&write(&document, &|n, all| format!("{n} of {all}")))
    }

    /// Each page: whether it is landscape, and what is written on it.
    fn read(bytes: &[u8]) -> Vec<(bool, String)> {
        let pdf = Document::load_mem(bytes).expect("a PDF");
        pdf.get_pages()
            .values()
            .map(|id| {
                let page = pdf.get_dictionary(*id).unwrap();
                let size: Vec<f32> = page
                    .get(b"MediaBox")
                    .and_then(Object::as_array)
                    .unwrap()
                    .iter()
                    .map(|n| n.as_float().unwrap())
                    .collect();
                let content = pdf.get_page_content(*id);
                (size[2] > size[3], String::from_utf8(content).unwrap())
            })
            .collect()
    }

    /// The sizes of the text on a page.
    fn sizes(page: &str) -> Vec<f32> {
        let words: Vec<&str> = page.split_whitespace().collect();
        words
            .windows(2)
            .filter(|w| w[1] == "Tf")
            .map(|w| w[0].parse().unwrap())
            .collect()
    }

    fn drawing(width: f32, height: f32, shapes: Value) -> Value {
        json!({ "part": "drawing", "width": width, "height": height, "shapes": shapes, "says": "A calls B." })
    }

    fn square(x: f32, y: f32, name: &str, form: &str) -> Value {
        json!({ "shape": "box", "x": x, "y": y, "width": 120.0, "height": 60.0, "form": form, "tone": "main",
            "dashed": true, "lines": [name, "Application"] })
    }

    // Scenario: Happy path — a PDF opens
    // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-5
    #[test]
    fn a_text_a_long_table_and_a_wide_drawing() {
        let rows: Vec<Value> = (0..200)
            .map(|n| {
                json!([
                    format!("App {n}"),
                    "A name that is far too long for one line of its column".repeat(2)
                ])
            })
            .collect();
        let forms = [
            "square", "rounded", "drum", "pipe", "hexagon", "shield", "cloud",
        ];
        let mut shapes: Vec<Value> = forms
            .iter()
            .enumerate()
            .map(|(n, form)| square(n as f32 * 130.0, 20.0, form, form))
            .collect();
        for style in ["solid", "dashed", "dotted", "double"] {
            shapes.push(json!({ "shape": "line", "points": [[0.0, 100.0], [50.0, 100.0], [50.0, 100.0]], "style": style,
                "arrow": true, "tone": "good", "label": "calls" }));
        }
        shapes.push(json!({ "shape": "words", "x": 0.0, "y": 10.0, "size": 12.0, "bold": true, "text": "Today" }));
        let pages = render(json!([
            { "heading": "Applications", "parts": [{ "part": "text", "text": "One.\nTwo (three)." },
                { "part": "table", "columns": ["Name", "Description"], "rows": rows }] },
            { "heading": "Picture", "parts": [drawing(920.0, 120.0, json!(shapes))] },
            { "heading": "Last", "parts": [{ "part": "text", "text": "The end." }] }
        ]));
        assert!(pages[0].1.contains("(Architecture register) Tj"));
        assert!(
            pages[0].1.contains("(26 December 2026) Tj")
                && pages[0].1.contains("(Two \\(three\\).) Tj")
        );
        let of_table: Vec<_> = pages.iter().filter(|p| p.1.contains("(App ")).collect();
        assert!(of_table.len() > 3);
        assert!(of_table
            .iter()
            .all(|p| !p.0 && p.1.contains("(Description) Tj")));
        // Nothing of a cell is lost: its lines hold every word.
        assert_eq!(
            pages
                .iter()
                .map(|p| p.1.matches("(App ").count())
                .sum::<usize>(),
            200
        );
        let wide: Vec<_> = pages.iter().filter(|p| p.0).collect();
        assert_eq!(wide.len(), 1);
        for text in [
            "(Picture) Tj",
            "(cloud) Tj",
            "(calls) Tj",
            "(Today) Tj",
            "(A calls B.) Tj",
        ] {
            assert!(wide[0].1.contains(text), "{text}");
        }
        let last = pages.last().unwrap();
        assert!(!last.0 && last.1.contains("(Last) Tj"));
        for (n, page) in pages.iter().enumerate() {
            assert!(page.1.contains(&format!("({}) Tj", n + 1)), "page {n}");
            assert!(!page.1.contains("NaN") && !page.1.contains("inf"));
        }
    }

    // spec: ordin-desktop/components/ScreensModule#SM-RG-53
    #[test]
    fn the_title_names_the_view_and_the_register() {
        let document = json!({ "title": "Landscape map · Payments programme", "as_of": "26 December 2026",
            "sections": [{ "heading": "Landscape map", "parts": [{ "part": "text", "text": "One" }] }] });
        let document: RegisterDocument = serde_json::from_value(document).unwrap();
        let pages = read(&write(&document, &|n, all| format!("{n} of {all}")));
        // The dot is one byte of the font's own alphabet, so it is written as an escape or as itself.
        assert!(pages[0].1.contains("(Landscape map "), "{}", pages[0].1);
        assert!(pages[0].1.contains(" Payments programme) Tj"));
    }

    // spec: ordin-desktop/components/ScreensModule#SM-RG-43
    #[test]
    fn the_principles_of_the_report_read_back_by_area() {
        let columns = json!(["Name", "Statement", "Strength", "State of the principle"]);
        let pages = render(json!([{ "heading": "Architecture principles", "parts": [
            { "part": "text", "text": "Application" },
            { "part": "table", "columns": columns, "rows": [["APP-1 Buy", "We buy.", "Must", "Draft"]] },
            { "part": "text", "text": "Security" },
            { "part": "table", "columns": columns, "rows": [["Keep safe", "Data is safe.", "Should", "Draft"]] }] }]));
        let at = |text: &str| {
            let found = pages[0].1.find(&format!("({text}) Tj"));
            found.unwrap_or_else(|| panic!("{text} is not in the PDF"))
        };
        let order = [
            "Architecture principles",
            "Application",
            "APP-1 Buy",
            "Security",
            "Keep safe",
        ];
        assert!(order.map(at).is_sorted());
        assert!(at("Must") < at("Should"));
    }

    // Scenario: Edge case — a very wide drawing
    // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-5
    #[test]
    fn a_drawing_too_wide_for_the_largest_sheet_is_cut_into_parts() {
        let shapes: Vec<Value> = (0..130)
            .map(|n| square(n as f32 * 150.0, 0.0, &format!("Box {n}."), "square"))
            .collect();
        let section =
            json!([{ "heading": "Picture", "parts": [drawing(19_500.0, 60.0, json!(shapes))] }]);
        let pages = render(section);
        let parts: Vec<_> = pages.iter().filter(|p| p.0).collect();
        // 19,500 units at half their size, 3,268 points to a page.
        assert_eq!(parts.len(), 3);
        for (n, page) in parts.iter().enumerate() {
            assert!(page.1.contains(&format!("({} of 3) Tj", n + 1)));
            assert!(sizes(&page.1).iter().all(|size| *size >= 6.0));
        }
        for n in 0..130 {
            assert!(parts
                .iter()
                .any(|p| p.1.contains(&format!("(Box {n}.) Tj"))));
        }
        assert!(parts[2].1.contains("(A calls B.) Tj"));
    }

    // Three columns of eleven items, as a target architecture is drawn.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-11
    #[test]
    fn a_drawing_too_large_for_a4_is_whole_on_a_larger_page() {
        let mut shapes: Vec<Value> = (0..33)
            .map(|n| {
                let (x, y) = ((n % 3) as f32 * 350.0, (n / 3) as f32 * 78.0);
                square(x, y, &format!("Item {n}."), "square")
            })
            .collect();
        shapes.push(
            json!({ "shape": "line", "points": [[210.0, 30.0], [350.0, 30.0]], "style": "solid",
            "arrow": true, "tone": "plain", "label": "Uses" }),
        );
        let sections = json!([
            { "heading": "Target", "parts": [{ "part": "text", "text": "Draft" }, drawing(960.0, 1_000.0, json!(shapes)),
                { "part": "text", "text": "After it." }] }]);
        let document = json!({ "title": "T", "as_of": "", "sections": sections });
        let document: RegisterDocument = serde_json::from_value(document).unwrap();
        let bytes = write(&document, &|_, _| unreachable!("nothing is cut"));
        let pages = read(&bytes);
        let pdf = Document::load_mem(&bytes).unwrap();
        let sides: Vec<(i64, i64)> = pdf
            .get_pages()
            .values()
            .map(|id| {
                let page = pdf.get_dictionary(*id).unwrap();
                let size = page.get(b"MediaBox").and_then(Object::as_array).unwrap();
                let side = |n: usize| size[n].as_float().unwrap().round() as i64;
                (side(2), side(3))
            })
            .collect();
        // The picture is on an A3 page with the title; what is after it stays on A4.
        assert_eq!(sides, [(841, 1191), (595, 842)]);
        for n in 0..33 {
            assert!(pages[0].1.contains(&format!("(Item {n}.) Tj")));
        }
        assert!(pages[0].1.contains("(Target) Tj") && pages[0].1.contains("(Draft) Tj"));
        assert!(sizes(&pages[0].1).iter().all(|size| *size >= 6.0));
        assert!(pages[1].1.contains("(After it.) Tj"));
    }

    // The application portfolio and the overlap heat map are a little wider than tall, a roadmap is much wider.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-11
    #[test]
    fn a_drawing_shares_its_page_with_the_title_and_the_table() {
        let view = |width: f32, height: f32| {
            let shapes = json!([
                square(0.0, 0.0, "First", "square"),
                square(width - 120.0, height - 60.0, "Last", "square")
            ]);
            json!([{ "heading": "View", "parts": [{ "part": "text", "text": "As of today" }, drawing(width, height, shapes),
                { "part": "table", "columns": ["Name"], "rows": [["Row"]] }] }])
        };
        for (width, height, landscape) in [
            (510.0, 480.0, false),
            (700.0, 300.0, false),
            (1_050.0, 200.0, true),
        ] {
            let pages = render(view(width, height));
            assert_eq!(pages.len(), 1, "{width} by {height}");
            assert_eq!(pages[0].0, landscape, "{width} by {height}");
            for text in [
                "Architecture register",
                "View",
                "As of today",
                "First",
                "Last",
                "Row",
            ] {
                assert!(pages[0].1.contains(&format!("({text}) Tj")), "{text}");
            }
        }
    }

    // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-11
    #[test]
    fn a_section_does_not_leave_its_heading_behind() {
        let tall = |name: &str| drawing(120.0, 420.0, json!([square(0.0, 0.0, name, "square")]));
        let pages = render(json!([
            { "heading": "One", "parts": [tall("A")] }, { "heading": "Two", "parts": [tall("B")] }
        ]));
        assert_eq!(pages.len(), 2);
        assert!(!pages[0].1.contains("(Two) Tj"));
        assert!(pages[1].1.contains("(Two) Tj") && pages[1].1.contains("(B) Tj"));
    }

    // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-5
    #[test]
    fn a_small_drawing_stays_on_its_page_at_its_size() {
        let shapes = json!([
            square(0.0, 0.0, "A", "rounded"),
            square(0.0, 100.0, "B", "drum")
        ]);
        let pages =
            render(json!([{ "heading": "Picture", "parts": [drawing(120.0, 160.0, shapes)] }]));
        assert_eq!(pages.len(), 1);
        assert!(!pages[0].0 && pages[0].1.contains("/F2 12.00 Tf"));
        // A character no standard font has.
        let pages =
            render(json!([{ "heading": "図", "parts": [{ "part": "text", "text": "x" }] }]));
        assert!(pages[0].1.contains("(?) Tj"));
    }

    /// 100 tables and 50 drawings within 5 s.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-5
    #[test]
    fn a_large_document_is_written_in_time() {
        let rows = vec![vec!["A cell of a table"; 6]; 200];
        let table = json!({ "part": "table", "columns": vec!["Column"; 6], "rows": rows });
        let shapes: Vec<Value> = (0..150)
            .map(|n| {
                square(
                    (n % 10) as f32 * 150.0,
                    (n / 10) as f32 * 80.0,
                    "Box",
                    "cloud",
                )
            })
            .collect();
        let picture = drawing(1_600.0, 1_300.0, json!(shapes));
        let mut sections = vec![json!({ "heading": "T", "parts": vec![table; 10] }); 10];
        sections.extend(vec![
            json!({ "heading": "P", "parts": vec![picture; 10] });
            5
        ]);
        let started = std::time::Instant::now();
        let pages = render(json!(sections));
        let took = started.elapsed();
        assert!(pages.len() > 150);
        assert!(took.as_secs() < 5, "{took:?}");
    }
}
