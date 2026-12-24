//! Every surface is a homothety: its outer edge at full level, scaled
//! towards one vanishing point. The scale factor t shrinks geometrically
//! with the level, which gives the rings their perspective spacing.
//!
//! Drawn with braille, 2x4 dots per cell. One unit is the width of a cell
//! and half its height, so a dot is half a unit wide and half a unit high.
//!
//! The host stops the plugin for good when one frame takes longer than
//! 50 ms. So the geometry is computed once per panel size, in portions
//! spread over several frames if needed. After that a frame only compares
//! the level of each dot's lane with the threshold of the dot.
//!
//! The frame is UTF-8 text with ANSI 16 colors, so it follows the theme
//! and keeps the default background of the terminal.

use std::cell::RefCell;

const LIT: &str = "96"; // bright cyan
const HOT: &str = "93"; // bright yellow, for the outermost levels
const DIM: &str = "90"; // bright black (grey)

const DOTS_X: usize = 2; // dots per cell
const DOTS_Y: usize = 4;
const DOTS: f64 = 2.0; // dots per unit, in both directions
// Braille bits of one cell, row by row from the upper left dot.
const BRAILLE: [u32; DOTS_X * DOTS_Y] = [1, 8, 2, 16, 4, 32, 64, 128];

const HOT_FROM: f32 = 0.8; // the outer two of ten rings

const BANDS: usize = 10;
const RINGS: usize = 10; // 5 dB each on the 50 dB scale
const MIN_FULL_ROWS: usize = 18;
const MIN_FULL_COLS: usize = 60;

// Full view, in design units relative to the vanishing point.
const FULL_T0: f64 = 0.24; // scale factor at level 0
const HALF_W: f64 = 580.0;
const HALF_H: f64 = 285.0;
const MAX_STRETCH: f64 = 1.35; // widest horizontal stretch
const EMBLEM: (f64, f64) = (0.05, 0.17); // t range of the lit center pieces
const TONE_X: f64 = 400.0;
const TONE_Y: f64 = 95.0;
const TONE_HALF_W: f64 = 165.0;
const TONE_HALF_H: (f64, f64) = (18.0, 80.0); // at the center, at the outside

// Flat view.
const FLAT_T0: f64 = 0.4;

// Automatic gain. Music fills the bass almost to 1 and the treble hardly to
// 0.3, so every slot is measured against its own recent peak.
const RELEASE_FRAMES: f32 = 300.0; // peak decay, 15 s at 20 frames per second
const MIN_PEAK: f32 = 0.2; // keeps noise in quiet passages small
const CONTRAST: i32 = 3; // exponent, spreads the narrow range of the levels
const CONTRAST_TOTAL: i32 = 6; // averages hardly vary, spread them more

// Dots computed per frame while the geometry of a new panel size builds up.
const DOTS_PER_FRAME: usize = 30_000;

// Level slots: one per lane of the flat view, then the totals.
const POWER: u8 = BANDS as u8; // follows the bass
const BASS: u8 = POWER + 1;
const TREBLE: u8 = POWER + 2;
const ALWAYS: u8 = POWER + 3; // level 1, for the center pieces
const WINGS: u8 = ALWAYS + 1; // mids and treble
const SLOTS: usize = WINGS as usize + 1;
const NO_DOT: u8 = u8::MAX;

/// One dot of the finished geometry: it lights up when the level in its
/// slot is above the threshold.
#[derive(Clone, Copy)]
struct Dot {
    slot: u8,
    threshold: f32,
}

const OFF: Dot = Dot { slot: NO_DOT, threshold: 0.0 };

/// Identifies one grid cell of a surface. A dot whose outer or lower
/// neighbor belongs to another cell becomes a grid line.
#[derive(Clone, Copy)]
struct Tile {
    face: usize,
    lane: usize,
    ring: usize,
    lane_gap: bool, // lanes are wide enough here for a grid line
    ring_gap: bool,
    left: bool, // the outer neighbor is the left one
    dot: Dot,
}

impl Tile {
    fn line_to(&self, n: &Option<Tile>) -> bool {
        n.is_some_and(|n| {
            n.face != self.face
                || n.lane != self.lane && self.lane_gap
                || n.ring != self.ring && self.ring_gap
        })
    }
}

/// Surface between the vanishing point and the edge a..b.
struct Face {
    a: (f64, f64),
    b: (f64, f64),
    slots: Vec<u8>, // level slot of each lane, from a to b
}

impl Face {
    /// Scale factor and position along the edge for a point.
    fn locate(&self, x: f64, y: f64) -> Option<(f64, f64)> {
        let (dx, dy) = (self.b.0 - self.a.0, self.b.1 - self.a.1);
        let det = self.a.0 * dy - self.a.1 * dx;
        let t = (x * dy - y * dx) / det;
        if t <= 0.0 || t > 1.0 {
            return None;
        }
        let s = (self.a.0 * y - self.a.1 * x) / det / t;
        (0.0..1.0).contains(&s).then_some((t, s))
    }

    fn tile(&self, face: usize, x: f64, y: f64, t0: f64, rings: usize) -> Option<Tile> {
        let (t, s) = self.locate(x, y)?;
        if t < t0 {
            return None;
        }
        let depth = 1.0 - t.ln() / t0.ln();
        let ring = ((depth * rings as f64) as usize).min(rings - 1);
        let n = self.slots.len();
        let lane = ((s * n as f64) as usize).min(n - 1);
        let (w, h) = ((self.b.0 - self.a.0).abs(), (self.b.1 - self.a.1).abs());
        let ring_step = t * -t0.ln() / rings as f64;
        let lane_step = t / n as f64;
        let (lane_px, ring_px) = if w > h {
            (w * DOTS * lane_step, self.a.1.abs() * DOTS * ring_step)
        } else {
            (h * DOTS * lane_step, self.a.0.abs() * DOTS * ring_step)
        };
        // A shallow lane line breaks into dots. It needs wider lanes, or it
        // turns into a checkerboard.
        let min_lane_px = if w > h { 2.5 * (1.0 + (x / y).abs()) } else { 3.0 };
        Some(Tile {
            face,
            lane,
            ring,
            lane_gap: lane_px >= min_lane_px,
            ring_gap: ring_px >= if w > h { 3.6 } else { 3.0 },
            left: x < 0.0,
            dot: Dot {
                slot: self.slots[lane],
                threshold: ((ring as f64 + 0.5) / rings as f64) as f32,
            },
        })
    }
}

/// Position and surfaces of one view.
struct Full {
    ox: f64,
    oy: f64,
    sx: f64,
    sy: f64,
    faces: Vec<Face>,
}

impl Full {
    fn new(rows: usize, cols: usize) -> Self {
        let fit_y = (rows * 2) as f64 / (2.0 * HALF_H);
        let fit_x = cols as f64 / (2.0 * HALF_W);
        let sy = fit_y.min(fit_x * 1.1);
        let sx = fit_x.min(sy * MAX_STRETCH);
        let p = |x: f64, y: f64| (x * sx, y * sy);

        // Each wing has a narrow outer and a wide upper surface. Both fill
        // as one, with a straight edge.
        let mut faces = Vec::new();
        for m in [-1.0, 1.0] {
            let corner = p(m * 526.0, -280.0);
            faces.push(Face { a: p(m * 520.0, -123.0), b: corner, slots: vec![WINGS; 4] });
            faces.push(Face { a: corner, b: p(m * 174.0, -280.0), slots: vec![WINGS; 6] });
        }
        let (a, b, c, d) =
            (p(-160.0, 185.0), p(-160.0, 280.0), p(160.0, 280.0), p(160.0, 185.0));
        faces.push(Face { a, b, slots: vec![POWER; 2] });
        faces.push(Face { a: b, b: c, slots: vec![POWER; 5] });
        faces.push(Face { a: c, b: d, slots: vec![POWER; 2] });
        Full { ox: (cols / 2) as f64, oy: rows as f64, sx, sy, faces }
    }

    fn tile(&self, x: f64, y: f64) -> Option<Tile> {
        let (x, y) = (x - self.ox, y - self.oy);
        // Wings above the vanishing point, POWER and TONE below it.
        let faces = if y > 0.0 {
            4..7
        } else if x < 0.0 {
            0..2
        } else {
            2..4
        };
        faces
            .into_iter()
            .find_map(|i| {
                let f = &self.faces[i];
                if let Some((t, _)) = f.locate(x, y)
                    && (EMBLEM.0..EMBLEM.1).contains(&t)
                {
                    return Some(Tile {
                        face: 100,
                        lane: 0,
                        ring: 0,
                        lane_gap: false,
                        ring_gap: false,
                        left: x < 0.0,
                        dot: Dot { slot: ALWAYS, threshold: 0.0 },
                    });
                }
                f.tile(i, x, y, FULL_T0, RINGS)
            })
            .or_else(|| self.tone(x - TONE_X * self.sx, y - TONE_Y * self.sy))
    }

    /// TONE: two wedges that open from their middle line.
    fn tone(&self, x: f64, y: f64) -> Option<Tile> {
        let tw = TONE_HALF_W * self.sx;
        let u = x.abs() / tw;
        if u > 1.0 || x.abs() < 1.0 {
            return None;
        }
        let (h0, h1) = (TONE_HALF_H.0 * self.sy, TONE_HALF_H.1 * self.sy);
        let v = (y / (h0 + (h1 - h0) * u)).abs();
        (v <= 1.0).then_some(Tile {
            face: 200 + (x > 0.0) as usize,
            lane: 0,
            ring: (u * 6.0) as usize,
            lane_gap: false,
            ring_gap: tw * 2.0 / 6.0 >= 4.0,
            left: x < 0.0,
            dot: Dot { slot: if x < 0.0 { BASS } else { TREBLE }, threshold: v as f32 },
        })
    }

    fn label(&self, text: &mut Text) {
        // dB scale between the wings.
        let center = self.ox as isize;
        let mut last = isize::MIN;
        for k in 0..=5 {
            let t = FULL_T0.powf(k as f64 / 5.0);
            let row = ((self.oy - 280.0 * t * self.sy) / 2.0).floor() as isize;
            if row <= last {
                continue;
            }
            last = row;
            let half = (174.0 * t * self.sx - 1.5).floor() as isize;
            let label = (k * 10).to_string();
            if half >= 1 {
                text.write(row, center - half, &"─".repeat(half as usize * 2));
                if half >= 3 {
                    text.write(row, center - 2, &format!(" {label} "));
                } else {
                    text.write(row, center - 1, &format!("{label:>2}"));
                }
            }
            if k == 0 {
                text.write(row + 1, center - 1, "-dB");
            }
        }

        let at = |x: f64, y: f64| {
            (
                ((self.oy + y * self.sy) / 2.0).floor() as isize,
                (self.ox + x * self.sx).round() as isize,
            )
        };
        let (r, c) = at(-526.0, -190.0);
        text.write(r, c - 3, "L");
        let (r, c) = at(526.0, -190.0);
        text.write(r, c + 2, "R");
        let (r, c) = at(-80.0, 20.0);
        text.write(r, c - 5, "POWER");
        let (r, c) = at(TONE_X, TONE_Y + TONE_HALF_H.1);
        text.write(r + 1, c - 2, "TONE");
    }
}

/// Flat panels: both wings lie on their side, the level runs outwards and
/// the scale moves to the last line.
struct Flat {
    w: f64,
    h: f64,
    rings: usize,
    lanes: usize,
    faces: [Face; 2],
}

impl Flat {
    fn new(rows: usize, cols: usize) -> Self {
        let wing_rows = rows - 1;
        let (w, h) = ((cols / 2) as f64, (wing_rows * 2) as f64);
        let lanes = wing_rows.min(BANDS);
        let faces = [-1.0, 1.0].map(|m| Face {
            a: (m * w, 0.0),
            b: (m * w, -h),
            slots: (0..lanes as u8).collect(),
        });
        Flat { w, h, rings: ((w / 3.0) as usize).clamp(4, 20), lanes, faces }
    }

    fn tile(&self, x: f64, y: f64) -> Option<Tile> {
        let (x, y) = (x - self.w, y - self.h);
        // The part below level 0 is cut away, so shift both wings inwards.
        let gap = 1.5;
        if x.abs() < gap {
            return None;
        }
        let t = FLAT_T0 + (x.abs() - gap) / (self.w - gap) * (1.0 - FLAT_T0);
        let i = (x > 0.0) as usize;
        // Lanes are too low here for lines between them.
        self.faces[i]
            .tile(i, t * self.w * x.signum(), y, FLAT_T0, self.rings)
            .map(|t| Tile { lane_gap: false, ..t })
    }

    fn label(&self, text: &mut Text) {
        let center = self.w as isize;
        let row = text.rows as isize - 1;
        for k in 0..5 {
            let t = FLAT_T0.powf(k as f64 / 5.0);
            let d = ((t - FLAT_T0) / (1.0 - FLAT_T0) * self.w).round() as isize;
            let label = (k * 10).to_string();
            let n = label.len() as isize;
            // Keep clear of L and R at the outer ends and of the unit.
            let d = d.min(center - 3);
            if d >= 5 {
                text.write(row, center - d, &label);
                text.write(row, center + d - n, &label);
            }
        }
        text.write(row, center - 1, "dB");
        text.write(row, 0, "L");
        text.write(row, center * 2 - 1, "R");
    }
}

enum View {
    Full(Full),
    Flat(Flat),
}

impl View {
    fn tile(&self, x: f64, y: f64) -> Option<Tile> {
        match self {
            View::Full(v) => v.tile(x, y),
            View::Flat(v) => v.tile(x, y),
        }
    }

    /// Levels by slot.
    fn levels(&self, bands: &[f64]) -> [f32; SLOTS] {
        let mut out = [0.0; SLOTS];
        let lanes = if let View::Flat(v) = self { v.lanes } else { BANDS };
        for (o, v) in out.iter_mut().zip(group(bands, lanes)) {
            *o = v as f32;
        }
        out[POWER as usize] = mean(&bands[..3]) as f32;
        out[WINGS as usize] = mean(&bands[3..]) as f32;
        out[BASS as usize] = mean(&bands[..3]) as f32;
        out[TREBLE as usize] = mean(&bands[7..]) as f32;
        out[ALWAYS as usize] = 1.0;
        out
    }
}

/// Recent peak of every slot.
struct Gain {
    peaks: [f32; SLOTS],
    number: u64, // of the last frame
}

impl Gain {
    const NEW: Gain = Gain { peaks: [MIN_PEAK; SLOTS], number: 0 };

    /// Scales the levels so that the recent peak of a slot is 1.
    fn apply(&mut self, levels: &mut [f32; SLOTS], number: u64) {
        let frames = number.saturating_sub(self.number);
        self.number = number;
        let decay = (-(frames as f32) / RELEASE_FRAMES).exp();
        for (slot, (level, peak)) in levels.iter_mut().zip(&mut self.peaks).enumerate() {
            *peak = (*peak * decay).max(*level).max(MIN_PEAK);
            let total = [POWER, BASS, WINGS].contains(&(slot as u8));
            *level = (*level / *peak).powi(if total { CONTRAST_TOTAL } else { CONTRAST });
        }
    }
}

struct Text {
    rows: usize,
    cols: usize,
    cells: Vec<Option<char>>,
}

impl Text {
    fn write(&mut self, row: isize, col: isize, s: &str) {
        for (i, ch) in s.chars().enumerate() {
            let c = col + i as isize;
            if row >= 0 && c >= 0 && (row as usize) < self.rows && (c as usize) < self.cols {
                self.cells[row as usize * self.cols + c as usize] = Some(ch);
            }
        }
    }
}

/// Geometry of one panel size, built from top to bottom.
struct Panel {
    rows: usize,
    cols: usize,
    view: View,
    dots: Vec<Dot>, // finished lines
    line: Vec<Option<Tile>>, // the next line to finish
    text: Text,
    gain: Gain,
}

impl Panel {
    fn new(rows: usize, cols: usize) -> Self {
        let mut text = Text { rows, cols, cells: vec![None; rows * cols] };
        let view = if rows >= MIN_FULL_ROWS && cols >= MIN_FULL_COLS {
            let v = Full::new(rows, cols);
            v.label(&mut text);
            View::Full(v)
        } else {
            let v = Flat::new(rows, cols);
            v.label(&mut text);
            View::Flat(v)
        };
        let dots = Vec::with_capacity(rows * cols * DOTS_X * DOTS_Y);
        let mut panel = Panel { rows, cols, view, dots, line: Vec::new(), text, gain: Gain::NEW };
        panel.line = panel.sample(0);
        panel
    }

    fn sample(&self, y: usize) -> Vec<Option<Tile>> {
        let y = (y as f64 + 0.5) / DOTS;
        (0..self.cols * DOTS_X).map(|x| self.view.tile((x as f64 + 0.5) / DOTS, y)).collect()
    }

    /// Finishes lines until about `budget` dots are done. Returns true when
    /// the geometry is complete.
    fn build(&mut self, budget: usize) -> bool {
        let w = self.cols * DOTS_X;
        let h = self.rows * DOTS_Y;
        let mut done = 0;
        while self.dots.len() < w * h && done < budget {
            let below = self.sample(self.dots.len() / w + 1);
            let line = std::mem::replace(&mut self.line, below);
            for (x, tile) in line.iter().enumerate() {
                self.dots.push(match tile {
                    None => OFF,
                    Some(t) => {
                        // Look outwards, so both sides mirror each other.
                        let outer = if t.left { x.checked_sub(1) } else { Some(x + 1) };
                        let outer = outer.and_then(|i| line.get(i)).unwrap_or(&None);
                        if t.line_to(outer) || t.line_to(&self.line[x]) { OFF } else { t.dot }
                    }
                });
            }
            done += w;
        }
        self.dots.len() == w * h
    }

    /// Glyph and SGR code of one cell. All dots of a cell share one color,
    /// so the majority of its dots decides.
    fn cell(&self, levels: &[f32; SLOTS], row: usize, col: usize) -> (char, &'static str) {
        if let Some(ch) = self.text.cells[row * self.cols + col] {
            return (ch, if ch == ' ' { "0" } else { LIT });
        }
        let w = self.cols * DOTS_X;
        let (mut bits, mut lit, mut hot, mut dim) = (0, 0, 0, 0);
        for (i, bit) in BRAILLE.iter().enumerate() {
            let (dx, dy) = (i % DOTS_X, i / DOTS_X);
            let dot = self.dots[(row * DOTS_Y + dy) * w + col * DOTS_X + dx];
            if dot.slot == NO_DOT {
                continue;
            }
            if levels[dot.slot as usize] > dot.threshold {
                lit += 1;
                hot += (dot.threshold > HOT_FROM) as u32;
            } else {
                dim += 1;
            }
            bits |= bit;
        }
        match char::from_u32(0x2800 + bits) {
            Some(ch) if bits != 0 => {
                let style = if lit < dim {
                    DIM
                } else if hot * 2 > lit {
                    HOT
                } else {
                    LIT
                };
                (ch, style)
            }
            _ => (' ', "0"),
        }
    }

    fn draw(&mut self, bands: &[f32], number: u64) -> String {
        if bands.is_empty() {
            return String::new();
        }
        let raw: Vec<f64> = bands.iter().map(|&b| (b as f64).clamp(0.0, 1.0)).collect();
        let mut levels = self.view.levels(&group(&raw, BANDS));
        self.gain.apply(&mut levels, number);
        let mut out = String::with_capacity(self.rows * self.cols * 3);
        for row in 0..self.rows {
            let mut last = "0";
            for col in 0..self.cols {
                let (ch, style) = self.cell(&levels, row, col);
                if style != last {
                    out.push_str(if style == "0" { "\x1b[0m" } else { "\x1b[0;" });
                    if style != "0" {
                        out.push_str(style);
                        out.push('m');
                    }
                    last = style;
                }
                out.push(ch);
            }
            if last != "0" {
                out.push_str("\x1b[0m");
            }
            if row + 1 < self.rows {
                out.push('\n');
            }
        }
        out
    }
}

fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len().max(1) as f64
}

/// Averages the bands into n groups, low to high.
fn group(bands: &[f64], n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| {
            let a = i * bands.len() / n;
            mean(&bands[a..((i + 1) * bands.len() / n).max(a + 1)])
        })
        .collect()
}

thread_local! {
    static PANEL: RefCell<Option<Panel>> = const { RefCell::new(None) };
}

/// Draws one frame. The first frames of a large panel stay empty while its
/// geometry builds up.
pub fn render(bands: &[f32], rows: usize, cols: usize, number: u64) -> String {
    if rows < 3 || cols < 24 {
        return String::new();
    }
    PANEL.with_borrow_mut(|cache| {
        if cache.as_ref().is_some_and(|p| (p.rows, p.cols) != (rows, cols)) {
            *cache = None;
        }
        let panel = cache.get_or_insert_with(|| Panel::new(rows, cols));
        if panel.build(DOTS_PER_FRAME) { panel.draw(bands, number) } else { String::new() }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const BANDS_IN: [f32; 10] = [0.9, 0.8, 0.7, 0.6, 0.5, 0.6, 0.4, 0.5, 0.3, 0.2];

    /// First complete frame of a panel.
    fn render(bands: &[f32], rows: usize, cols: usize) -> String {
        (0..100)
            .map(|_| super::render(bands, rows, cols, 0))
            .find(|f| !f.is_empty())
            .expect("geometry completes")
    }

    #[test]
    fn large_panel_builds_up_over_several_frames() {
        assert!(super::render(&BANDS_IN, 90, 400, 0).is_empty());
        assert!(!render(&BANDS_IN, 90, 400).is_empty());
        assert!(!super::render(&BANDS_IN, 90, 400, 0).is_empty());
    }

    #[test]
    fn quiet_band_fills_its_lane_and_recovers_after_a_loud_one() {
        let mut gain = Gain::NEW;
        let mut at = |level: f32, number| {
            let mut l = [level; SLOTS];
            gain.apply(&mut l, number);
            l[9]
        };
        assert_eq!(at(0.3, 1), 1.0);
        assert_eq!(at(0.9, 2), 1.0);
        assert!(at(0.3, 3) < 0.1);
        assert_eq!(at(0.3, 2000), 1.0);
        // Below the minimum peak a level stays small.
        assert!(at(0.05, 9000) < 0.05);
        // The frame number may start over.
        assert!(at(0.3, 0).is_finite());
    }

    /// Characters of each line without the SGR codes.
    fn plain(frame: &str) -> Vec<Vec<char>> {
        frame
            .split('\n')
            .map(|l| {
                l.split('\x1b')
                    .enumerate()
                    .flat_map(|(i, p)| {
                        if i == 0 { p } else { p.split_once('m').unwrap().1 }.chars()
                    })
                    .collect()
            })
            .collect()
    }

    #[test]
    fn frame_fills_every_panel_size_exactly() {
        for rows in (3..60).step_by(4) {
            for cols in (24..240).step_by(31) {
                for level in [0.0, 0.5, 1.0, f32::NAN] {
                    let lines = plain(&render(&[level; 10], rows, cols));
                    assert_eq!(lines.len(), rows);
                    assert!(lines.iter().all(|l| l.len() == cols), "{rows}x{cols}");
                }
            }
        }
    }

    #[test]
    fn silence_lights_no_flat_wing_and_full_level_lights_all() {
        let wing = |level: f32| {
            let f = render(&[level; 10], 5, 100);
            f.split('\n').take(4).collect::<Vec<_>>().join("\n")
        };
        assert!(!wing(0.0).contains(LIT));
        assert!(!wing(1.0).contains(DIM));
        assert!(wing(1.0).contains(HOT));
    }

    #[test]
    fn wings_mirror_each_other() {
        let mirror = |c: char| match c as u32 {
            n @ 0x2800..=0x28ff => {
                let b = n - 0x2800;
                let swapped = (b & 0x07) << 3 | (b & 0x38) >> 3 | (b & 0x40) << 1 | (b & 0x80) >> 1;
                char::from_u32(0x2800 + swapped).unwrap()
            }
            _ => c,
        };
        for (rows, cols, wing_rows) in [(5, 100, 4), (44, 180, 5)] {
            for line in &plain(&render(&BANDS_IN, rows, cols))[..wing_rows] {
                for c in 0..cols / 4 {
                    assert_eq!(line[c], mirror(line[cols - 1 - c]), "{rows}x{cols} col {c}");
                }
            }
        }
    }
}
