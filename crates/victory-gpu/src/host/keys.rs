//! The F5 keyboard overlay: a picture of the keyboard (its keys in their real
//! widths, the arrows on the right) and of the mouse, with what each key and
//! button does (`crate::keymap`), on foot or in a vehicle, edited in place.
//! F5 shows and hides it while our window has the focus; the arrows pick a key
//! (up and down go to the nearest key of the next row), Enter / + / - step what
//! it does, Delete clears it, Tab shows the other layer, K makes the key picked
//! the vehicle key (getting in or out also switches the layer), N copies the
//! layout under a new name, L loads the next one saved, R puts the defaults
//! back, X deletes the layout's file, F5 or Esc closes. Each change is in use
//! at once and saved at once (`Saves` beside the game). While it is shown the
//! title gets no keys and no mouse buttons (`crate::keymap::OVERLAY_OPEN`, read
//! by the input module).
//!
//! Drawn on black with the colours of the game's control screens (white
//! letters, pink controls), into a buffer copied onto the swap chain's,
//! in the middle of the picture.

use std::sync::atomic::Ordering;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

use super::font::glyph;
use super::{Host, HostList, transition};
use crate::keymap::{self, Layout, OUTS, Out};

const GLYPH: (i32, i32) = (5, 7);
/// A letter's advance.
const ADVANCE: i32 = 6;
/// The box in its own pixels (drawn `scale` times larger).
const WIDTH: u32 = 704;
const HEIGHT: u32 = 464;
const UPLOADS: usize = 4;
/// A key unit and the gap between keys, in pixels.
const UNIT: f32 = 30.0;
const GAP: i32 = 2;
/// Where the keyboard starts, and its rows' tops.
const LEFT_EDGE: f32 = 10.0;
const ROW_TOP: [i32; 6] = [52, 90, 122, 154, 186, 218];
const KEY_HEIGHT: i32 = 30;
/// Where the lines under the keyboard start, and their spacing.
const INFO_TOP: i32 = 262;
const INFO_STEP: i32 = 11;
/// The list of every key bound: columns, rows, letters a column takes, and line spacing.
const LIST_COLUMNS: usize = 3;
const LIST_ROWS: usize = 9;
const LIST_WIDTH: usize = 38;
const LIST_STEP: i32 = 12;

/// A key of the picture: its virtual key (0: a blank, not a key), its label (4
/// letters at most), and its width in units.
type K = (u8, &'static str, f32);

/// The keyboard's rows, left to right; the arrows and the inverted T follow
/// their rows after a gap.
const ROWS: [&[K]; 6] = [
    &[(0x1B, "ESC", 1.0)],
    &[
        (0xC0, "TLD", 1.0),
        (b'1', "1", 1.0),
        (b'2', "2", 1.0),
        (b'3', "3", 1.0),
        (b'4', "4", 1.0),
        (b'5', "5", 1.0),
        (b'6', "6", 1.0),
        (b'7', "7", 1.0),
        (b'8', "8", 1.0),
        (b'9', "9", 1.0),
        (b'0', "0", 1.0),
        (0xBD, "-", 1.0),
        (0xBB, "=", 1.0),
        (0x08, "BACK", 2.0),
    ],
    &[
        (0x09, "TAB", 1.5),
        (b'Q', "Q", 1.0),
        (b'W', "W", 1.0),
        (b'E', "E", 1.0),
        (b'R', "R", 1.0),
        (b'T', "T", 1.0),
        (b'Y', "Y", 1.0),
        (b'U', "U", 1.0),
        (b'I', "I", 1.0),
        (b'O', "O", 1.0),
        (b'P', "P", 1.0),
        (0xDB, "(", 1.0),
        (0xDD, ")", 1.0),
        (0xDC, "BSL", 1.5),
    ],
    &[
        (0x14, "CAPS", 1.75),
        (b'A', "A", 1.0),
        (b'S', "S", 1.0),
        (b'D', "D", 1.0),
        (b'F', "F", 1.0),
        (b'G', "G", 1.0),
        (b'H', "H", 1.0),
        (b'J', "J", 1.0),
        (b'K', "K", 1.0),
        (b'L', "L", 1.0),
        (0xBA, "SEMI", 1.0),
        (0xDE, "QUOT", 1.0),
        (0x0D, "ENTR", 2.25),
    ],
    &[
        (0xA0, "SHFT", 2.25),
        (b'Z', "Z", 1.0),
        (b'X', "X", 1.0),
        (b'C', "C", 1.0),
        (b'V', "V", 1.0),
        (b'B', "B", 1.0),
        (b'N', "N", 1.0),
        (b'M', "M", 1.0),
        (0xBC, ",", 1.0),
        (0xBE, ".", 1.0),
        (0xBF, "/", 1.0),
        (0xA1, "SHFT", 2.75),
        (0, "", 1.5),
        (0x26, "UP", 1.0),
    ],
    &[
        (0xA2, "CTRL", 1.25),
        (0, "", 1.25),
        (0xA4, "ALT", 1.25),
        (0x20, "SPACE", 6.25),
        (0xA5, "ALT", 1.25),
        (0, "", 2.5),
        (0xA3, "CTRL", 1.25),
        (0, "", 0.5),
        (0x25, "LEFT", 1.0),
        (0x28, "DOWN", 1.0),
        (0x27, "RGHT", 1.0),
    ],
];

/// The mouse, drawn as one: its body (a capsule), where its two top buttons end,
/// and its buttons as the picture lays them out (virtual key, label, box): the
/// left and right halves of the top, the wheel between them, and the two thumb
/// buttons on the left side.
const MOUSE_BODY: (i32, i32, i32, i32) = (600, 84, 88, 178);
const MOUSE_SPLIT: i32 = 136;
const MOUSE: [(u8, &str, i32, i32, i32, i32); 5] = [
    (keymap::MOUSE_LEFT, "M1", 603, 88, 33, 46),
    (keymap::MOUSE_RIGHT, "M2", 652, 88, 33, 46),
    (keymap::MOUSE_MIDDLE, "M3", 637, 94, 14, 36),
    // the thumb buttons on the body's left outline (x 600), centred on it, the pair
    // centred on the body's middle (y 173), each centred on its line
    (keymap::MOUSE_BACK, "M4", 595, 153, 11, 18),
    (keymap::MOUSE_FORWARD, "M5", 595, 175, 11, 18),
];
/// Where the lines naming the wheel's and the thumb buttons' actions are, in the body:
/// the wheel's click under the buttons (its name, then what it does), each thumb
/// button's level with its middle.
/// (M3's above the mouse, outside it, over the wheel; the thumb buttons' beside them)
const MOUSE_LINES: [i32; 3] = [72, 159, 181];
/// Where those lines' letters start: just right of the thumb buttons.
const MOUSE_TEXT: i32 = 612;

/// Every key of the picture: virtual key, label, and its box (x, y, width, height),
/// with the row it is in (the mouse is a row of its own, the last).
fn keys() -> Vec<(u8, &'static str, (i32, i32, i32, i32), usize)> {
    let mut out = Vec::new();
    for (r, row) in ROWS.iter().enumerate() {
        let mut x = LEFT_EDGE;
        for &(vk, label, w) in *row {
            if vk != 0 {
                out.push((vk, label, (x as i32, ROW_TOP[r], (w * UNIT) as i32 - GAP, KEY_HEIGHT), r));
            }
            x += w * UNIT;
        }
    }
    for (vk, label, x, y, w, h) in MOUSE {
        out.push((vk, label, (x, y, w, h), ROWS.len()));
    }
    out
}

// Keys the overlay reads (virtual keys).
const F5: u16 = 0x74;
const ESC: u16 = 0x1B;
const LEFT: u16 = 0x25;
const UP: u16 = 0x26;
const RIGHT: u16 = 0x27;
const DOWN: u16 = 0x28;
const ENTER: u16 = 0x0D;
const TAB: u16 = 0x09;
const DELETE: u16 = 0x2E;
const PLUS: u16 = 0xBB;
const MINUS: u16 = 0xBD;
const ADD: u16 = 0x6B;
const SUBTRACT: u16 = 0x6D;
const WATCHED: [u16; 18] =
    [F5, ESC, LEFT, UP, RIGHT, DOWN, ENTER, TAB, DELETE, PLUS, MINUS, ADD, SUBTRACT, b'N' as u16, b'L' as u16, b'R' as u16, b'X' as u16, b'K' as u16];

/// Keys pressed, gathered on a thread of their own every 10 ms (a frame lasts
/// 50 ms and more, and a short press would fall between two frames).
fn pressed() -> &'static Mutex<Vec<u16>> {
    static KEYS: OnceLock<Mutex<Vec<u16>>> = OnceLock::new();
    KEYS.get_or_init(|| {
        let _ = std::thread::Builder::new().name("keyboard overlay keys".into()).spawn(|| {
            let mut was = [false; WATCHED.len()];
            loop {
                std::thread::sleep(Duration::from_millis(10));
                let mut process = 0;
                // SAFETY: plain queries; room for the answer.
                unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut process) };
                let ours = process == std::process::id();
                for (i, &vk) in WATCHED.iter().enumerate() {
                    // SAFETY: a plain query.
                    let down = ours && unsafe { GetAsyncKeyState(i32::from(vk)) } < 0;
                    // F5 is all that counts while the overlay is closed.
                    if down && !was[i] && (vk == F5 || keymap::overlay_open()) {
                        pressed().lock().unwrap_or_else(|e| e.into_inner()).push(vk);
                    }
                    was[i] = down;
                }
            }
        });
        Mutex::new(Vec::new())
    })
}

/// The box's size in pixels.
const fn size(scale: u32) -> (u32, u32) {
    (WIDTH * scale, HEIGHT * scale)
}

/// Colours (sRGB, 0 to 1): the black backdrop (top and bottom, nearly the same),
/// white lettering, the pink accent of the game.s control screens, a soft
/// lilac for notes and key rims, the dark purple of letters on a white key,
/// and the dark grey keys and the mouse are filled with.
const TOP: [f32; 3] = [0.05, 0.05, 0.06];
const BOTTOM: [f32; 3] = [0.0, 0.0, 0.0];
const WHITE: [f32; 3] = [1.0, 1.0, 1.0];
const PINK: [f32; 3] = [1.0, 0.47, 0.72];
const LILAC: [f32; 3] = [0.86, 0.76, 0.92];
const INK: [f32; 3] = [0.0, 0.0, 0.0];
const KEY_FILL: [f32; 3] = [0.13, 0.12, 0.14];
/// The mouse's body below its buttons.
const BODY_FILL: [f32; 3] = [0.07, 0.065, 0.075];

/// Which colour letters take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tint {
    White,
    Pink,
    Lilac,
    Ink,
}

/// Letters at a place of the box.
#[derive(Clone, Debug, PartialEq)]
struct Text {
    x: i32,
    y: i32,
    text: String,
    tint: Tint,
    /// Pixels to each of the font's (1, or 2 for the title).
    size: i32,
}

impl Text {
    fn new(x: i32, y: i32, text: impl Into<String>, tint: Tint) -> Text {
        Text { x, y, text: text.into(), tint, size: 1 }
    }
}

/// A key or button drawn as a rounded cap: its box, whether it is the one picked
/// (filled white), and whether it does something (filled; else only its rim).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Cap {
    rect: (i32, i32, i32, i32),
    picked: bool,
    bound: bool,
}

/// How a part of the picture is filled: only a rim, bound (filled), or picked (white).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fill {
    Empty,
    Bound,
    Picked,
}

impl Fill {
    fn of(picked: bool, bound: bool) -> Fill {
        if picked {
            Fill::Picked
        } else if bound {
            Fill::Bound
        } else {
            Fill::Empty
        }
    }

    fn colour(self) -> [f32; 3] {
        match self {
            Fill::Empty => BODY_FILL,
            Fill::Bound => KEY_FILL,
            Fill::Picked => WHITE,
        }
    }
}

/// The mouse's body and its two top buttons' fills.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MouseShape {
    body: (i32, i32, i32, i32),
    split: i32,
    left: Fill,
    right: Fill,
    wheel: Fill,
}

/// What the overlay shows.
#[derive(Clone, Debug, Default, PartialEq)]
struct Picture {
    texts: Vec<Text>,
    caps: Vec<Cap>,
    /// The mouse's outline, and the pink rule's height.
    mouse: Option<MouseShape>,
    rule: i32,
    /// Thinner lilac rules (above the list).
    rules: Vec<i32>,
}

/// The bytes of one pixel of colour `c` in the swap chain's `format`.
fn pixel(format: DXGI_FORMAT, c: [f32; 3]) -> Option<Vec<u8>> {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    Some(match format {
        DXGI_FORMAT_R8G8B8A8_UNORM => vec![byte(c[0]), byte(c[1]), byte(c[2]), 0xFF],
        DXGI_FORMAT_B8G8R8A8_UNORM => vec![byte(c[2]), byte(c[1]), byte(c[0]), 0xFF],
        DXGI_FORMAT_R10G10B10A2_UNORM => {
            let ten = |v: f32| (v.clamp(0.0, 1.0) * 1023.0 + 0.5) as u32;
            (ten(c[0]) | ten(c[1]) << 10 | ten(c[2]) << 20 | 3 << 30).to_le_bytes().to_vec()
        }
        // scRGB: linear light, 1.0 the SDR white.
        DXGI_FORMAT_R16G16B16A16_FLOAT => {
            let linear = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
            [linear(c[0]), linear(c[1]), linear(c[2]), 1.0].iter().flat_map(|&v| half(v).to_le_bytes()).collect()
        }
        _ => return None,
    })
}

/// `v` (0 to a few) as a half float.
fn half(v: f32) -> u16 {
    if v <= 0.0 {
        return 0;
    }
    let b = v.to_bits();
    let e = ((b >> 23) & 0xFF) as i32 - 127 + 15;
    if e <= 0 {
        return 0;
    }
    ((e.min(30) as u16) << 10) | ((b >> 13) & 0x3FF) as u16
}

/// A canvas of the box's own pixels.
struct Canvas {
    rgb: Vec<[f32; 3]>,
}

impl Canvas {
    fn new() -> Canvas {
        let mut rgb = vec![[0.0f32; 3]; (WIDTH * HEIGHT) as usize];
        // The backdrop: top to bottom.
        for y in 0..HEIGHT {
            let t = y as f32 / (HEIGHT - 1) as f32;
            let c = [0, 1, 2].map(|i| TOP[i] + (BOTTOM[i] - TOP[i]) * t);
            rgb[(y * WIDTH) as usize..((y + 1) * WIDTH) as usize].fill(c);
        }
        Canvas { rgb }
    }

    fn set(&mut self, x: i32, y: i32, c: [f32; 3]) {
        if (0..WIDTH as i32).contains(&x) && (0..HEIGHT as i32).contains(&y) {
            self.rgb[(y as u32 * WIDTH + x as u32) as usize] = c;
        }
    }

    /// A rounded box: its rim in `rim`, inside filled with `fill` (if any).
    fn cap(&mut self, (x0, y0, w, h): (i32, i32, i32, i32), rim: [f32; 3], fill: Option<[f32; 3]>, round: i32) {
        let (x1, y1) = (x0 + w - 1, y0 + h - 1);
        for y in y0..=y1 {
            for x in x0..=x1 {
                // distance into the corner's square
                let dx = (x0 + round - x).max(x - (x1 - round)).max(0);
                let dy = (y0 + round - y).max(y - (y1 - round)).max(0);
                let d2 = dx * dx + dy * dy;
                if d2 > round * round {
                    continue;
                }
                let edge = x == x0 || x == x1 || y == y0 || y == y1 || d2 > (round - 1) * (round - 1) && dx > 0 && dy > 0;
                if edge {
                    self.set(x, y, rim);
                } else if let Some(f) = fill {
                    self.set(x, y, f);
                }
            }
        }
    }

    /// The mouse: a capsule (its rim lilac), the top split into two buttons by a line
    /// down the middle and one across at `split`, each filled as it is bound or picked,
    /// and the ridged wheel between them.
    fn mouse(&mut self, m: &MouseShape) {
        let (x0, y0, w, h) = m.body;
        let r = w / 2;
        let cx = x0 + r;
        let inside = |x: i32, y: i32| {
            if x < x0 || x >= x0 + w || y < y0 || y >= y0 + h {
                return false;
            }
            let cy = if y < y0 + r { y0 + r } else if y >= y0 + h - r { y0 + h - 1 - r } else { y };
            let (dx, dy) = (x - cx, y - cy);
            dx * dx + dy * dy <= r * r
        };
        for y in y0..y0 + h {
            for x in x0..x0 + w {
                if !inside(x, y) {
                    continue;
                }
                let rim = !inside(x - 1, y) || !inside(x + 1, y) || !inside(x, y - 1) || !inside(x, y + 1);
                let top = y < m.split;
                let line = (top && (x == cx || x == cx - 1)) || y == m.split;
                let colour = if rim || line {
                    LILAC
                } else if top {
                    if x < cx { m.left.colour() } else { m.right.colour() }
                } else {
                    BODY_FILL
                };
                self.set(x, y, colour);
            }
        }
        // The wheel: a pill across the middle line, with ridges.
        let (wx, wy, ww, wh) = (MOUSE[2].2, MOUSE[2].3, MOUSE[2].4, MOUSE[2].5);
        let fill = if m.wheel == Fill::Picked { WHITE } else { BODY_FILL };
        self.cap((wx, wy, ww, wh), if m.wheel == Fill::Picked { WHITE } else { LILAC }, Some(fill), 5);
        let ridge = if m.wheel == Fill::Picked { INK } else if m.wheel == Fill::Bound { PINK } else { LILAC };
        for ry in (wy + 6..wy + wh - 5).step_by(4) {
            for rx in wx + 3..wx + ww - 3 {
                self.set(rx, ry, ridge);
            }
        }
    }

    fn text(&mut self, t: &Text) {
        let colour = match t.tint {
            Tint::White => WHITE,
            Tint::Pink => PINK,
            Tint::Lilac => LILAC,
            Tint::Ink => INK,
        };
        for (i, c) in t.text.bytes().enumerate() {
            for (gy, bits) in glyph(c.to_ascii_uppercase()).iter().enumerate() {
                for gx in 0..GLYPH.0 {
                    if (bits >> (GLYPH.0 - 1 - gx)) & 1 != 0 {
                        let (x, y) = (t.x + (i as i32 * ADVANCE + gx) * t.size, t.y + gy as i32 * t.size);
                        for dy in 0..t.size {
                            for dx in 0..t.size {
                                self.set(x + dx, y + dy, colour);
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The picture in the swap chain's `format`, `scale` pixels to each of its own, rows `pitch` bytes apart.
fn paint(picture: &Picture, scale: u32, format: DXGI_FORMAT, pitch: usize) -> Option<Vec<u8>> {
    let mut canvas = Canvas::new();
    for x in 8..(WIDTH as i32 - 8) {
        canvas.set(x, picture.rule, PINK);
        for &y in &picture.rules {
            canvas.set(x, y, LILAC);
        }
    }
    if let Some(m) = &picture.mouse {
        canvas.mouse(m);
    }
    for cap in &picture.caps {
        let (rim, fill) = if cap.picked {
            (WHITE, Some(WHITE))
        } else if cap.bound {
            (LILAC, Some(KEY_FILL))
        } else {
            (LILAC, None)
        };
        canvas.cap(cap.rect, rim, fill, 3);
    }
    for t in &picture.texts {
        canvas.text(t);
    }
    // In the swap chain's format, each pixel `scale` times both ways.
    let bytes = pixel(format, WHITE)?.len();
    let mut out = vec![0u8; pitch * (HEIGHT * scale) as usize];
    let mut cache: Vec<([f32; 3], Vec<u8>)> = Vec::new();
    for y in 0..HEIGHT {
        let top = pitch * (y * scale) as usize;
        for x in 0..WIDTH {
            let c = canvas.rgb[(y * WIDTH + x) as usize];
            let px = match cache.iter().find(|(k, _)| *k == c) {
                Some((_, p)) => p.clone(),
                None => {
                    let p = pixel(format, c)?;
                    if cache.len() < 1024 {
                        cache.push((c, p.clone()));
                    }
                    p
                }
            };
            for i in 0..scale {
                let at = top + (x * scale + i) as usize * bytes;
                out[at..at + bytes].copy_from_slice(&px);
            }
        }
        for i in 1..scale as usize {
            out.copy_within(top..top + pitch, top + i * pitch);
        }
    }
    Some(out)
}

struct Buffers {
    format: DXGI_FORMAT,
    scale: u32,
    pitch: u32,
    uploads: Vec<(ID3D12Resource, *mut u8)>,
    card: ID3D12Resource,
    turn: usize,
    fresh: bool,
    used: bool,
}

// SAFETY: free-threaded resources, and memory only written under the presenter's lock.
unsafe impl Send for Buffers {}

impl Buffers {
    fn new(host: &Host, format: DXGI_FORMAT, scale: u32) -> Option<Buffers> {
        let (width, height) = size(scale);
        let pitch = (width * pixel(format, WHITE)?.len() as u32).next_multiple_of(256);
        let bytes = u64::from(pitch) * u64::from(height);
        let uploads = (0..UPLOADS).map(|_| host.upload_buffer(bytes)).collect::<Option<Vec<_>>>()?;
        let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Width: bytes,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            ..Default::default()
        };
        let mut card: Option<ID3D12Resource> = None;
        // SAFETY: plain creation of a buffer.
        unsafe {
            host.device
                .CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COMMON, None, &mut card)
                .ok()?;
        }
        Some(Buffers { format, scale, pitch, uploads, card: card?, turn: 0, fresh: false, used: false })
    }

    fn write(&mut self, picture: &Picture) {
        let Some(picture) = paint(picture, self.scale, self.format, self.pitch as usize) else { return };
        self.turn = (self.turn + 1) % UPLOADS;
        // SAFETY: a mapped upload buffer of the picture's size, which the card read frames ago.
        unsafe { std::ptr::copy_nonoverlapping(picture.as_ptr(), self.uploads[self.turn].1, picture.len()) };
        self.fresh = true;
    }
}

/// Letters a line of the box has room for.
const COLUMNS: usize = (WIDTH as usize - 16) / ADVANCE as usize;

/// Letters of the "SHOWING ..." part of the title line (set to its right edge).
const SHOWING: usize = 35;

/// The two help lines under the title.
const HELP: [&str; 2] = [
    "ARROWS: PICK A KEY   ENTER + -: CHANGE IT   DELETE: CLEAR IT   TAB: FOOT / VEHICLE",
    "N: NEW COPY   L: LOAD NEXT   R: DEFAULTS   X: DELETE LAYOUT   K: KEY GETS IN / OUT",
];

/// `text` in at most `n` characters (cut with `..`).
fn shorten(text: &str, n: usize) -> String {
    if text.len() <= n { text.to_owned() } else { format!("{}..", &text[..n - 2]) }
}

/// Each control the layer gives a key, once, with the keys that give it (in the
/// order of [`keymap::KEYS`]).
fn actions(layout: &Layout, drive: bool) -> Vec<(Out, Vec<&'static str>)> {
    let mut out: Vec<(Out, Vec<&'static str>)> = Vec::new();
    for &(vk, name) in keymap::KEYS {
        let o = layout.get(drive, vk);
        if o == Out::None {
            continue;
        }
        match out.iter_mut().find(|g| g.0 == o) {
            Some(g) => g.1.push(name),
            None => out.push((o, vec![name])),
        }
    }
    out
}

/// What a control does, short: its first phrase, without the d-pad's
/// "D-PAD UP: " ("QUICK NAVIGATION" of "D-PAD DOWN: QUICK NAVIGATION").
fn action(o: Out, drive: bool) -> String {
    let first = o.meaning(drive).split(',').next().unwrap_or("").trim();
    first.split_once(": ").map_or(first, |(_, rest)| rest).to_owned()
}

/// A key's name in the list, short (`M1` for `MOUSE1`).
fn list_name(name: &str) -> &str {
    match name {
        "MOUSE1" => "M1",
        "MOUSE2" => "M2",
        "MOUSE3" => "M3",
        "MOUSE4" => "M4",
        "MOUSE5" => "M5",
        n => n,
    }
}

/// `text` with letters the font lacks as `?`, and at most `n` of them.
fn shown(text: &str, n: usize) -> String {
    text.chars().map(|c| if c != ' ' && glyph(c.to_ascii_uppercase() as u8) == glyph(b'#') { '?' } else { c }).take(n).collect()
}

/// What the overlay shows and edits (no GPU part: tested on its own).
pub(super) struct Editor {
    /// The key picked (its place in [`keys`]).
    at: usize,
    /// The layer shown: the vehicle one, or on foot.
    drive: bool,
    note: String,
}

impl Editor {
    fn new() -> Editor {
        let at = keys().iter().position(|k| k.0 == b'W').unwrap_or(0);
        Editor { at, drive: false, note: String::new() }
    }

    fn picked(&self) -> u8 {
        keys()[self.at].0
    }

    /// The lines of letters shown (for tests: what fits).
    #[cfg(test)]
    fn lines(&self, layout: &Layout, in_use: bool) -> Vec<String> {
        self.picture(layout, in_use).texts.into_iter().map(|t| t.text).collect()
    }

    /// What the box shows for `layout`, `in_use` the layer the input module uses now.
    fn picture(&self, layout: &Layout, in_use: bool) -> Picture {
        let layer = if self.drive { "VEHICLE" } else { "ON FOOT" };
        let mut texts = vec![
            Text { x: 8, y: 4, text: "KEYBOARD AND MOUSE".to_owned(), tint: Tint::White, size: 2 },
            Text::new(236, 9, shorten(&layout.name.to_ascii_uppercase(), 24), Tint::Pink),
            Text::new(WIDTH as i32 - 8 - SHOWING as i32 * ADVANCE, 9, format!("SHOWING: {layer:<8} KEYS    F5 CLOSES"), Tint::White),
            Text::new(8, 26, HELP[0], Tint::Lilac),
            Text::new(8, 37, HELP[1], Tint::Lilac),
        ];
        let mut caps = Vec::new();
        let mut mouse = MouseShape { body: MOUSE_BODY, split: MOUSE_SPLIT, left: Fill::Empty, right: Fill::Empty, wheel: Fill::Empty };
        let mut line_at = 0;
        for (i, (vk, label, rect, row)) in keys().into_iter().enumerate() {
            let picked = i == self.at;
            let o = layout.get(self.drive, vk);
            let ink = |t: Tint| if picked { Tint::Ink } else { t };
            let (x, y, _, h) = rect;
            if row < ROWS.len() {
                caps.push(Cap { rect, picked, bound: o != Out::None });
                texts.push(Text::new(x + 3, y + 4, label, ink(Tint::White)));
                if o != Out::None {
                    texts.push(Text::new(x + 3, y + h - 11, o.short(self.drive), ink(Tint::Pink)));
                }
                continue;
            }
            // The mouse: the top buttons are halves of its body, named inside them; the
            // wheel and the thumb buttons are small, named in lines below the buttons.
            match vk {
                keymap::MOUSE_LEFT | keymap::MOUSE_RIGHT => {
                    let fill = Fill::of(picked, o != Out::None);
                    if vk == keymap::MOUSE_LEFT { mouse.left = fill } else { mouse.right = fill }
                    // centred in its half, under the curve of the top
                    let (bx, _, bw, _) = MOUSE_BODY;
                    let half = bw / 2;
                    // (a little out from the wheel between them)
                    let middle = if vk == keymap::MOUSE_LEFT { bx + half / 2 - 1 } else { bx + half + half / 2 + 1 };
                    let at = |t: &str| middle - t.len() as i32 * ADVANCE / 2;
                    let does = o.short(self.drive);
                    texts.push(Text::new(at(label), MOUSE_SPLIT - 36, label, ink(Tint::White)));
                    texts.push(Text::new(at(does), MOUSE_SPLIT - 20, does, ink(Tint::Pink)));
                }
                _ => {
                    if vk == keymap::MOUSE_MIDDLE {
                        mouse.wheel = Fill::of(picked, o != Out::None);
                    } else {
                        caps.push(Cap { rect, picked, bound: o != Out::None });
                    }
                    let ly = MOUSE_LINES[line_at];
                    line_at += 1;
                    let name = if picked { Tint::Pink } else { Tint::White };
                    // "M3 BHND" centred above the mouse, over its wheel; the thumb buttons' beside them
                    let does = o.short(self.drive);
                    let tx = if vk == keymap::MOUSE_MIDDLE {
                        let (bx, _, bw, _) = MOUSE_BODY;
                        bx + bw / 2 - (3 + does.len() as i32) * ADVANCE / 2
                    } else {
                        MOUSE_TEXT
                    };
                    texts.push(Text::new(tx, ly, label, name));
                    texts.push(Text::new(tx + 3 * ADVANCE, ly, does, Tint::Pink));
                }
            }
        }
        let vk = self.picked();
        let name = keymap::key_name(vk).unwrap_or("?");
        let mut y = INFO_TOP;
        let mut line = |texts: &mut Vec<Text>, text: String, tint: Tint| {
            texts.push(Text::new(8, y, shown(&text, COLUMNS), tint));
            y += INFO_STEP;
        };
        for (drive, what) in [(false, "ON FOOT"), (true, "VEHICLE")] {
            let o = layout.get(drive, vk);
            line(&mut texts, format!("{:<8} {what:<8} {:<5} {}", if drive { "" } else { name }, o.code(), o.meaning(drive)), Tint::Pink);
        }
        let vehicle = layout.vehicle_key.and_then(keymap::key_name).unwrap_or("NONE");
        line(
            &mut texts,
            format!("GET IN / OUT KEY: {vehicle:<7} (ALSO SWITCHES TO THE VEHICLE KEYS)   IN USE NOW: {}", if in_use { "VEHICLE" } else { "ON FOOT" }),
            Tint::White,
        );
        line(&mut texts, "THE MOUSE MOVES THE CAMERA (RIGHT STICK). SENSITIVITY AND INVERT Y: F1 MENU".to_owned(), Tint::Lilac);
        let saved = keymap::saved();
        let list = if saved.is_empty() { "NONE YET (EVERY CHANGE SAVES THIS ONE)".to_owned() } else { saved.join("  ").to_ascii_uppercase() };
        line(&mut texts, format!("SAVED IN SAVES BESIDE THE GAME: {list}"), Tint::Lilac);
        line(&mut texts, self.note.clone(), Tint::Pink);
        // Every action of the layer shown, once, with the keys that do it, in columns.
        let groups = actions(layout, self.drive);
        let keys_bound: usize = groups.iter().map(|g| g.1.len()).sum();
        let rule = y + 3;
        texts.push(Text::new(8, y + 7, format!("ALL {layer} ACTIONS: {}   FROM {keys_bound} KEYS", groups.len()), Tint::White));
        let top = y + 7 + LIST_STEP + 3;
        let shown_n = groups.len().min(LIST_COLUMNS * LIST_ROWS);
        let rows = shown_n.div_ceil(LIST_COLUMNS).max(1);
        for (i, (o, names)) in groups.iter().take(shown_n).enumerate() {
            let (col, row) = (i / rows, i % rows);
            let x = 8 + (col * LIST_WIDTH) as i32 * ADVANCE;
            let ly = top + row as i32 * LIST_STEP;
            let picked = names.iter().any(|n| *n == name);
            if picked {
                caps.push(Cap { rect: (x - 4, ly - 3, (LIST_WIDTH as i32 - 1) * ADVANCE, LIST_STEP + 1), picked: true, bound: true });
            }
            let tint = |t: Tint| if picked { Tint::Ink } else { t };
            let keys: Vec<&str> = names.iter().map(|n| list_name(n)).collect();
            texts.push(Text::new(x, ly, shown(&action(*o, self.drive), 19), tint(Tint::White)));
            texts.push(Text::new(x + 20 * ADVANCE, ly, o.code(), tint(Tint::Pink)));
            texts.push(Text::new(x + 25 * ADVANCE, ly, shown(&keys.join(" "), LIST_WIDTH - 26), tint(Tint::Lilac)));
        }
        if groups.len() > shown_n {
            texts.push(Text::new(8, top + rows as i32 * LIST_STEP, format!("AND {} MORE", groups.len() - shown_n), Tint::Lilac));
        }
        for t in &mut texts {
            t.text = shown(&t.text, COLUMNS);
        }
        Picture { texts, caps, mouse: Some(mouse), rule: 22, rules: vec![rule] }
    }

    /// The key of row `row` nearest to the middle of the key picked, left to right;
    /// `bias` pixels to the right (going down) or left (going up), as a keyboard's rows
    /// lie half a key further right each row down.
    fn nearest_in(&self, row: usize, bias: i32) -> usize {
        let all = keys();
        let (x, _, w, _) = all[self.at].2;
        let middle = x + w / 2 + bias;
        all.iter()
            .enumerate()
            .filter(|(_, k)| k.3 == row)
            .min_by_key(|(_, k)| (k.2.0 + k.2.2 / 2 - middle).abs())
            .map_or(self.at, |(i, _)| i)
    }

    /// One key pressed while the overlay is shown: the layout changed (to put in use
    /// and save), if it was.
    fn key(&mut self, vk: u16, layout: &mut Layout) -> bool {
        let all = keys();
        let row = all[self.at].3;
        let rows = ROWS.len() + 1;
        match vk {
            LEFT | RIGHT => {
                let mine: Vec<usize> = (0..all.len()).filter(|&i| all[i].3 == row).collect();
                let p = mine.iter().position(|&i| i == self.at).unwrap_or(0);
                let n = mine.len();
                self.at = mine[if vk == LEFT { (p + n - 1) % n } else { (p + 1) % n }];
            }
            UP | DOWN => {
                let to = if vk == UP { (row + rows - 1) % rows } else { (row + 1) % rows };
                self.at = self.nearest_in(to, if vk == DOWN { 4 } else { -4 });
            }
            TAB => self.drive = !self.drive,
            ENTER | PLUS | ADD | MINUS | SUBTRACT => {
                let now = layout.get(self.drive, self.picked());
                let at = OUTS.iter().position(|o| *o == now).unwrap_or(0);
                let step = if matches!(vk, MINUS | SUBTRACT) { OUTS.len() - 1 } else { 1 };
                layout.set(self.drive, self.picked(), OUTS[(at + step) % OUTS.len()]);
                return true;
            }
            DELETE => {
                layout.set(self.drive, self.picked(), Out::None);
                return true;
            }
            k if k == u16::from(b'K') => {
                let vk = self.picked();
                layout.vehicle_key = if layout.vehicle_key == Some(vk) { None } else { Some(vk) };
                return true;
            }
            k if k == u16::from(b'R') => {
                let name = layout.name.clone();
                *layout = Layout::default_layout();
                layout.name = name;
                self.note = "DEFAULTS PUT BACK (GTA V PC KEYS)".to_owned();
                return true;
            }
            k if k == u16::from(b'N') => {
                let saved = keymap::saved();
                let name = (1..).map(|i| format!("layout {i}")).find(|n| !saved.contains(n)).unwrap_or_default();
                layout.name = name.clone();
                self.note = format!("NEW COPY: {}", name.to_ascii_uppercase());
                return true;
            }
            k if k == u16::from(b'L') => {
                let saved = keymap::saved();
                if saved.is_empty() {
                    self.note = "NO LAYOUT SAVED YET".to_owned();
                    return false;
                }
                let at = saved.iter().position(|n| *n == layout.name).map_or(0, |i| (i + 1) % saved.len());
                if let Some(l) = keymap::read(&saved[at]) {
                    *layout = l;
                    self.note = format!("LOADED: {}", saved[at].to_ascii_uppercase());
                    return true;
                }
                self.note = "COULD NOT READ THAT LAYOUT".to_owned();
            }
            k if k == u16::from(b'X') => {
                let _ = keymap::remove(&layout.name);
                let gone = layout.name.to_ascii_uppercase();
                *layout = keymap::saved().first().and_then(|n| keymap::read(n)).unwrap_or_else(Layout::default_layout);
                self.note = format!("DELETED {gone}: NOW {}", layout.name.to_ascii_uppercase());
                return true;
            }
            _ => {}
        }
        false
    }
}

/// How long the notice of a layer switch is shown, and its size (in the box's pixels,
/// drawn in the box's top left corner and copied from there).
const NOTICE_MS: u64 = 2500;
const NOTICE: (u32, u32) = (360, 24);

/// The notice of a layer switch: which keys are in use now.
fn notice_picture(driving: bool) -> Picture {
    let text = if driving { "VEHICLE KEYS:  W GAS   S BRAKE   CAPS LOCK SWITCHES" } else { "ON FOOT KEYS:  W S MOVE   CAPS LOCK SWITCHES" };
    let x = (NOTICE.0 as i32 - text.len() as i32 * ADVANCE) / 2;
    Picture {
        texts: vec![Text::new(x, 8, text, if driving { Tint::Pink } else { Tint::White })],
        caps: vec![Cap { rect: (1, 1, NOTICE.0 as i32 - 2, NOTICE.1 as i32 - 2), picked: false, bound: true }],
        mouse: None,
        rule: -10,
        rules: Vec::new(),
    }
}

/// The overlay of a presenter.
pub(super) struct Overlay {
    editor: Editor,
    /// The picture the buffer holds (none: to be drawn).
    shown: Picture,
    buffers: Option<Buffers>,
    failed: bool,
}

impl Overlay {
    pub(super) fn new() -> Overlay {
        // Start the key thread now: F5 must be seen while the overlay is closed.
        let _ = pressed();
        Overlay { editor: Editor::new(), shown: Picture::default(), buffers: None, failed: false }
    }

    /// A frame was presented: the keys pressed since the last one.
    pub(super) fn frame(&mut self) {
        let keys = std::mem::take(&mut *pressed().lock().unwrap_or_else(|e| e.into_inner()));
        for vk in keys {
            let open = keymap::overlay_open();
            if vk == F5 || (open && vk == ESC) {
                keymap::OVERLAY_OPEN.store(!open && vk == F5, Ordering::Relaxed);
                self.editor.note.clear();
                continue;
            }
            if !open {
                continue;
            }
            // (a note stays until the next key)
            self.editor.note.clear();
            let mut layout = keymap::current().clone();
            if self.editor.key(vk, &mut layout) {
                match keymap::write(&layout) {
                    Ok(()) => {
                        if self.editor.note.is_empty() {
                            self.editor.note = "SAVED. IN USE NOW".to_owned();
                        }
                    }
                    Err(e) => {
                        tracing::warn!(error = %e, "keyboard layout not saved");
                        self.editor.note = "IN USE NOW, BUT IT COULD NOT BE SAVED".to_owned();
                    }
                }
                tracing::info!(name = layout.name, "keyboard layout changed");
                keymap::set_current(layout);
            }
        }
    }

    /// Records the copy of the box onto `back` (in the copy-destination state).
    pub(super) fn draw(&mut self, host: &Host, list: &HostList, back: &ID3D12Resource, (width, height): (u32, u32), format: DXGI_FORMAT) {
        // Closed: for a while after the layer switched, a notice of which keys are in use.
        let open = keymap::overlay_open();
        let since = keymap::now_ms().saturating_sub(keymap::SWITCHED_AT.load(Ordering::Relaxed));
        let notice = !open && keymap::SWITCHED_AT.load(Ordering::Relaxed) != 0 && since < NOTICE_MS;
        if self.failed || !open && !notice {
            return;
        }
        #[cfg(feature = "diagnostics")]
        let _ours = crate::replay::record::unrecorded();
        // As large as fits, twice its own size on 1080p and up.
        let scale = (width / WIDTH).min(height / HEIGHT).clamp(1, 3);
        if self.buffers.as_ref().is_none_or(|b| (b.format, b.scale) != (format, scale)) {
            std::mem::forget(self.buffers.take());
            self.buffers = Buffers::new(host, format, scale);
            self.failed = self.buffers.is_none();
            self.shown = Picture::default();
        }
        // Drawn again when the picture changes (the layer in use changes outside the overlay too).
        let in_use = keymap::DRIVING.load(Ordering::Relaxed);
        let picture = if open { self.editor.picture(&keymap::current(), in_use) } else { notice_picture(in_use) };
        let Some(buffers) = &mut self.buffers else { return };
        if self.shown != picture {
            buffers.write(&picture);
            self.shown = picture;
        }
        // The whole box in the middle, or of it the notice's corner at the top.
        let (w, h) = if open { size(scale) } else { (NOTICE.0 * scale, NOTICE.1 * scale) };
        let (w, h) = (w.min(width), h.min(height));
        let (x, y) = if open { ((width - w) / 2, (height - h) / 2) } else { ((width - w) / 2, height / 12) };
        let list = &list.list;
        // SAFETY: an open list and live resources; the box lies within both.
        unsafe {
            if std::mem::take(&mut buffers.fresh) {
                if std::mem::replace(&mut buffers.used, true) {
                    list.ResourceBarrier(&[transition(&buffers.card, D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_COPY_DEST)]);
                }
                list.CopyResource(&buffers.card, &buffers.uploads[buffers.turn].0);
                list.ResourceBarrier(&[transition(&buffers.card, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
            }
            let from = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::transmute_copy(&buffers.card),
                Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                    PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                        Offset: 0,
                        Footprint: D3D12_SUBRESOURCE_FOOTPRINT { Format: format, Width: size(scale).0, Height: size(scale).1, Depth: 1, RowPitch: buffers.pitch },
                    },
                },
            };
            let to = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::transmute_copy(back),
                Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
            };
            let part = D3D12_BOX { left: 0, top: 0, front: 0, right: w, bottom: h, back: 1 };
            list.CopyTextureRegion(&to, x, y, 0, &from, Some(&part));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_fits_and_every_character_has_a_picture() {
        let mut e = Editor::new();
        let mut layout = Layout::default_layout();
        for at in 0..keys().len() {
            e.at = at;
            for drive in [false, true] {
                e.drive = drive;
                for line in e.lines(&layout, drive) {
                    assert!(line.len() <= COLUMNS, "{line}");
                    assert!(line.bytes().all(|c| glyph(c.to_ascii_uppercase()) != glyph(b'#')), "{line}");
                }
            }
        }
        layout.name = "a name much longer than the line has room for, really very long".into();
        assert!(e.lines(&layout, false).iter().all(|l| l.len() <= COLUMNS));
        // The fixed lines fit whole (a cut would hide their end).
        for line in HELP {
            assert!(line.len() <= COLUMNS, "{} > {COLUMNS}: {line}", line.len());
        }
        // The title (twice as large), the layout's name and what is shown do not run into each other.
        let lines = e.lines(&layout, false);
        assert_eq!(lines[0], "KEYBOARD AND MOUSE");
        assert!(8 + 18 * 2 * ADVANCE <= 236 && 236 + 24 * ADVANCE <= WIDTH as i32 - 8 - SHOWING as i32 * ADVANCE);
        assert!(lines[2].ends_with("F5 CLOSES") && lines[2].len() == SHOWING, "{}", lines[2]);
    }

    #[test]
    fn the_list_has_each_action_once_with_all_its_keys() {
        let l = Layout::default_layout();
        let groups = actions(&l, false);
        // PAUSE: Esc and P; INTERACT: E and F; COVER: Q, G and the mouse's fifth button.
        let keys_of = |o: Out| groups.iter().find(|g| g.0 == o).map(|g| g.1.clone()).unwrap_or_default();
        assert_eq!(keys_of(Out::Menu), ["ESC", "P"]);
        assert_eq!(keys_of(Out::Y), ["E", "F"]);
        assert_eq!(keys_of(Out::Rb), ["Q", "G", "MOUSE5"]);
        let mut seen = std::collections::HashSet::new();
        assert!(groups.iter().all(|g| seen.insert(g.0)), "an action twice");
        assert_eq!(action(Out::DDown, false), "QUICK NAVIGATION");
        assert_eq!(action(Out::A, false), "JUMP / CLIMB");
        // Every key the layer binds is in the list, once.
        // Every action a layer can have fits the list (no "AND N MORE").
        assert!(OUTS.len() - 1 <= LIST_COLUMNS * LIST_ROWS);
        let n: usize = groups.iter().map(|g| g.1.len()).sum();
        assert_eq!(n, keymap::KEYS.iter().filter(|k| l.get(false, k.0) != Out::None).count());
    }

    #[test]
    fn every_key_lies_in_the_box_and_none_overlap() {
        let all = keys();
        for (i, a) in all.iter().enumerate() {
            let (x, y, w, h) = a.2;
            assert!(x >= 0 && y >= 0 && x + w <= WIDTH as i32 && y + h <= INFO_TOP, "{} {:?}", a.1, a.2);
            // its label and control fit inside
            if a.3 < ROWS.len() {
                assert!(a.1.len() as i32 * ADVANCE + 3 <= w, "{}", a.1);
            }
            assert!(keymap::key_name(a.0).is_some(), "{}", a.1);
            for b in &all[i + 1..] {
                let (bx, by, bw, bh) = b.2;
                let apart = x + w <= bx || bx + bw <= x || y + h <= by || by + bh <= y;
                assert!(apart, "{} and {} overlap", a.1, b.1);
            }
        }
        // The mouse lies in the box, apart from the keyboard; its lines inside its body.
        let (mx, my, mw, mh) = MOUSE_BODY;
        assert!(mx + mw <= WIDTH as i32 && my + mh <= INFO_TOP);
        assert!(all.iter().filter(|k| k.3 < ROWS.len()).all(|k| k.2.0 + k.2.2 < mx - 4));
        assert!(MOUSE_LINES[1..].iter().all(|&y| y > MOUSE_SPLIT && y + 7 < my + mh - 10));
        // M3's line above the mouse, clear of it and of the help lines
        assert!(MOUSE_LINES[0] + 7 < my - 4 && MOUSE_LINES[0] > 37 + 7 + 4);
        // the thumb buttons' letters clear of them; their lines level with their middles
        for (i, b) in MOUSE[3..].iter().enumerate() {
            assert!(b.2 + b.4 + 4 <= MOUSE_TEXT);
            let middle = b.3 + b.5 / 2;
            assert!((MOUSE_LINES[1 + i] + 3 - middle).abs() <= 2, "{}", b.1);
        }
        // the thumb buttons on the straight part of the side, one over the other
        let straight = (my + mw / 2, my + mh - mw / 2);
        for b in &MOUSE[3..] {
            assert!(b.3 >= straight.0 && b.3 + b.5 <= straight.1 + 10 && b.2 == MOUSE[3].2, "{}", b.1);
            // centred on the body's left outline
            assert!((b.2 + b.4 / 2 - mx).abs() <= 1, "{}", b.1);
        }
        // the thumb buttons' pair centred on the body's middle; M3's line above them, under the split
        let pair = (MOUSE[3].3 + MOUSE[4].3 + MOUSE[4].5) / 2;
        assert!((pair - (my + mh / 2)).abs() <= 1, "{pair}");
        assert!(MOUSE_LINES[1] > MOUSE_SPLIT);
        assert!(MOUSE[2].3 + MOUSE[2].5 < MOUSE_SPLIT, "the wheel above the split");
        // The keyboard's main rows are as wide as each other (15 units).
        for r in 1..5 {
            let w: f32 = ROWS[r].iter().take_while(|k| k.0 != 0).map(|k| k.2).sum();
            assert_eq!(w, 15.0, "row {r}");
        }
    }

    /// `VICTORY_KEYS_PREVIEW=<file>`: the overlay painted as raw RGBA (its size in the
    /// file's first 8 bytes), to look at without the game.
    #[test]
    fn painted_in_every_swap_chain_format() {
        let e = Editor::new();
        let picture = e.picture(&Layout::default_layout(), false);
        let (w, h) = size(2);
        for format in [DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R10G10B10A2_UNORM, DXGI_FORMAT_R16G16B16A16_FLOAT] {
            let bytes = pixel(format, WHITE).expect("a format the overlay paints").len() as u32;
            let pitch = (w * bytes).next_multiple_of(256) as usize;
            let out = paint(&picture, 2, format, pitch).expect("painted");
            assert_eq!(out.len(), pitch * h as usize);
        }
        // The key picked, and its action's line in the list.
        assert_eq!(picture.caps.iter().filter(|c| c.picked).count(), 2);
        assert_eq!(half(1.0), 0x3C00);
        if let Some(path) = std::env::var_os("VICTORY_KEYS_PREVIEW") {
            let pitch = (w * 4) as usize;
            let mut file = w.to_le_bytes().to_vec();
            file.extend(h.to_le_bytes());
            file.extend(paint(&picture, 2, DXGI_FORMAT_R8G8B8A8_UNORM, pitch).expect("painted"));
            std::fs::write(path, file).expect("written");
        }
    }

    #[test]
    fn the_switch_notice_fits_its_corner() {
        for driving in [false, true] {
            let p = notice_picture(driving);
            let t = &p.texts[0];
            assert!(t.x >= 4 && t.x + t.text.len() as i32 * ADVANCE <= NOTICE.0 as i32 - 4, "{}", t.text);
            assert!(t.text.bytes().all(|c| glyph(c) != glyph(b'#')));
        }
        assert!(NOTICE.0 <= WIDTH && NOTICE.1 <= HEIGHT);
    }

    #[test]
    fn keys_move_the_pick_and_change_the_layout() {
        let mut e = Editor::new();
        let mut l = Layout::default_layout();
        assert_eq!(e.picked(), b'W');
        e.key(RIGHT, &mut l);
        assert_eq!(e.picked(), b'E');
        e.key(LEFT, &mut l);
        // Up and down go to the nearest key, as a keyboard's rows are staggered:
        // W up to 2 and back down to W, then S, X and the left Alt.
        e.key(UP, &mut l);
        assert_eq!(e.picked(), b'2');
        e.key(DOWN, &mut l);
        assert_eq!(e.picked(), b'W');
        e.key(DOWN, &mut l);
        assert_eq!(e.picked(), b'S');
        e.key(DOWN, &mut l);
        assert_eq!(e.picked(), b'X');
        e.key(DOWN, &mut l);
        assert_eq!(e.picked(), 0xA4);
        // Enter steps on from LDN (S); minus steps back.
        e.at = keys().iter().position(|k| k.0 == b'S').expect("S");
        assert!(e.key(ENTER, &mut l));
        assert_eq!(l.get(false, b'S'), Out::LLeft);
        assert!(e.key(MINUS, &mut l));
        assert_eq!(l.get(false, b'S'), Out::LDown);
        // The vehicle layer, and clearing a key there.
        e.key(TAB, &mut l);
        assert!(e.key(DELETE, &mut l));
        assert_eq!((l.get(true, b'S'), l.get(false, b'S')), (Out::None, Out::LDown));
        // K: S gets in and out; again: none.
        e.key(u16::from(b'K'), &mut l);
        assert_eq!(l.vehicle_key, Some(b'S'));
        e.key(u16::from(b'K'), &mut l);
        assert_eq!(l.vehicle_key, None);
        // R: the defaults back, under the same name.
        l.name = "mine".into();
        e.key(u16::from(b'R'), &mut l);
        let mut d = Layout::default_layout();
        d.name = "mine".into();
        assert_eq!(l, d);
        // Left off the start of a row wraps to its end; down from the bottom row reaches the mouse.
        e.at = keys().iter().position(|k| k.0 == 0xA2).expect("left ctrl");
        e.key(LEFT, &mut l);
        assert_eq!(e.picked(), 0x27);
        e.key(DOWN, &mut l);
        assert_eq!(keys()[e.at].3, ROWS.len());
        e.key(DOWN, &mut l);
        assert_eq!(e.picked(), 0x1B);
    }
}
