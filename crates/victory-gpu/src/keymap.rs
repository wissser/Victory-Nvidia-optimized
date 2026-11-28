//! Keyboard and mouse as a pad, by a layout the player edits (the F5 overlay,
//! `host/keys.rs`) and keeps in files.
//!
//! The title reads no mouse and only walks by the keyboard (it registers for
//! pads and keys, and drives with neither), so the input module feeds its one
//! stand-in pad from this layout: each key or mouse button stands for a pad
//! control, on foot or in a vehicle (two layers; F, getting in or out, and Caps
//! Lock switch them), and the mouse's motion is the right stick.
//!
//! Layouts are text files in `Saves` beside the game (as shared saves are; else
//! `%LOCALAPPDATA%\victory\keyboard`): `keyboard <name>.txt`, one binding a line
//! (`foot W = LUP`, `drive W = RT`), and `keyboard active.txt` naming the one in use.
//! Without a file the default layout holds: GTA V's PC keys on GTA VI's pad
//! controls.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{OnceLock, RwLock};

/// The F5 keyboard overlay is shown: the title gets no keys meanwhile.
pub static OVERLAY_OPEN: AtomicBool = AtomicBool::new(false);
/// The vehicle layer is in use (set by the input module, shown by the overlay).
pub static DRIVING: AtomicBool = AtomicBool::new(false);

/// When the layer last switched (milliseconds since the first call to [`now_ms`]; 0: never),
/// for the notice the overlay shows for a while after.
pub static SWITCHED_AT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Milliseconds since the first call (at least 1).
pub fn now_ms() -> u64 {
    static START: OnceLock<std::time::Instant> = OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64 + 1
}

/// The input module switched the layer (`driving`: to the vehicle one).
pub fn switched(driving: bool) {
    DRIVING.store(driving, Ordering::Relaxed);
    SWITCHED_AT.store(now_ms(), Ordering::Relaxed);
}

/// A pad control a key stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Out {
    None,
    A,
    B,
    X,
    Y,
    Lb,
    Rb,
    Lt,
    Rt,
    /// Clicks of the sticks.
    Ls,
    Rs,
    View,
    Menu,
    DUp,
    DDown,
    DLeft,
    DRight,
    /// The left stick pushed one way.
    LUp,
    LDown,
    LLeft,
    LRight,
    /// The right stick pushed one way.
    RUp,
    RDown,
    RLeft,
    RRight,
    /// Switches between the on-foot and the vehicle layer.
    Switch,
}

/// Every control, in the order the overlay cycles through them.
pub const OUTS: [Out; 26] = [
    Out::None,
    Out::A,
    Out::B,
    Out::X,
    Out::Y,
    Out::Lb,
    Out::Rb,
    Out::Lt,
    Out::Rt,
    Out::Ls,
    Out::Rs,
    Out::View,
    Out::Menu,
    Out::DUp,
    Out::DDown,
    Out::DLeft,
    Out::DRight,
    Out::LUp,
    Out::LDown,
    Out::LLeft,
    Out::LRight,
    Out::RUp,
    Out::RDown,
    Out::RLeft,
    Out::RRight,
    Out::Switch,
];

impl Out {
    /// Its name in layout files and on keys (at most 4 letters).
    pub fn code(self) -> &'static str {
        match self {
            Out::None => "-",
            Out::A => "A",
            Out::B => "B",
            Out::X => "X",
            Out::Y => "Y",
            Out::Lb => "LB",
            Out::Rb => "RB",
            Out::Lt => "LT",
            Out::Rt => "RT",
            Out::Ls => "LS",
            Out::Rs => "RS",
            Out::View => "VIEW",
            Out::Menu => "MENU",
            Out::DUp => "DUP",
            Out::DDown => "DDN",
            Out::DLeft => "DLT",
            Out::DRight => "DRT",
            Out::LUp => "LUP",
            Out::LDown => "LDN",
            Out::LLeft => "LLT",
            Out::LRight => "LRT",
            Out::RUp => "RUP",
            Out::RDown => "RDN",
            Out::RLeft => "RLT",
            Out::RRight => "RRT",
            Out::Switch => "SW",
        }
    }

    pub fn from_code(s: &str) -> Option<Out> {
        OUTS.iter().copied().find(|o| o.code().eq_ignore_ascii_case(s.trim()))
    }

    /// What it does in a word of 4 letters at most, for a key's cap (on foot or in a vehicle).
    pub fn short(self, drive: bool) -> &'static str {
        match (self, drive) {
            (Out::None, _) => "",
            (Out::A, false) => "JUMP",
            (Out::A, true) => "HBRK",
            (Out::B, false) => "REST",
            (Out::B, true) => "LITE",
            (Out::X, _) => "HIT",
            (Out::Y, false) => "USE",
            (Out::Y, true) => "EXIT",
            (Out::Lb, false) => "GUNS",
            (Out::Lb, true) => "HOLS",
            (Out::Rb, false) => "COVR",
            (Out::Rb, true) => "FIRE",
            (Out::Lt, false) => "AIM",
            (Out::Lt, true) => "BRAK",
            (Out::Rt, false) => "FIRE",
            (Out::Rt, true) => "GAS",
            (Out::Ls, false) => "RUN",
            (Out::Ls, true) => "HORN",
            (Out::Rs, _) => "BHND",
            (Out::View, _) => "MAP",
            (Out::Menu, _) => "MENU",
            (Out::DUp, false) => "APP",
            (Out::DUp, true) => "PHON",
            (Out::DDown, false) => "NAV",
            (Out::DDown, true) => "MINI",
            (Out::DLeft, false) => "RADI",
            (Out::DLeft, true) => "<IND",
            (Out::DRight, false) => "PART",
            (Out::DRight, true) => "IND>",
            (Out::LUp, false) => "FWD",
            (Out::LUp, true) => "L UP",
            (Out::LDown, false) => "BACK",
            (Out::LDown, true) => "L DN",
            (Out::LLeft, false) => "LEFT",
            (Out::LLeft, true) => "<STR",
            (Out::LRight, false) => "RGHT",
            (Out::LRight, true) => "STR>",
            (Out::RUp, _) => "LKUP",
            (Out::RDown, _) => "LKDN",
            (Out::RLeft, _) => "LK<",
            (Out::RRight, _) => "LK>",
            (Out::Switch, _) => "SWAP",
        }
    }

    /// What GTA VI does with it, on foot and in a vehicle (its pad layouts).
    pub fn meaning(self, drive: bool) -> &'static str {
        match (self, drive) {
            (Out::None, _) => "NOTHING",
            (Out::A, false) => "JUMP / CLIMB, BLOCK, SURFACE",
            (Out::A, true) => "HANDBRAKE (BICYCLE: SPRINT)",
            (Out::B, false) => "REST, CROUCH WHILE AIMING",
            (Out::B, true) => "HEADLIGHTS (BICYCLE: BUNNYHOP)",
            (Out::X, false) => "MELEE, PUNCH / KICK",
            (Out::X, true) => "MELEE (AIRCRAFT: YAW LEFT)",
            (Out::Y, false) => "INTERACT, ENTER VEHICLE",
            (Out::Y, true) => "EXIT VEHICLE, DISMOUNT",
            (Out::Lb, false) => "LOADOUT",
            (Out::Lb, true) => "HOLSTER",
            (Out::Rb, false) => "COVER, QUICK THROW, DIVE",
            (Out::Rb, true) => "SHOOT",
            (Out::Lt, false) => "AIM / INTERACT, LOCK-ON",
            (Out::Lt, true) => "BRAKE / REVERSE, THROTTLE DOWN",
            (Out::Rt, false) => "SHOOT, GRAPPLE",
            (Out::Rt, true) => "ACCELERATE, PEDAL, THROTTLE UP",
            (Out::Ls, false) => "RUN, SWIM FASTER",
            (Out::Ls, true) => "HORN / NITROUS, UNDERCARRIAGE",
            (Out::Rs, _) => "LOOK BEHIND, ZOOM / THROW PATH",
            (Out::View, _) => "MAP",
            (Out::Menu, _) => "PAUSE",
            (Out::DUp, false) => "D-PAD UP: WAINK APP, ZOOM IN",
            (Out::DUp, true) => "D-PAD UP: CELLPHONE",
            (Out::DDown, false) => "D-PAD DOWN: QUICK NAVIGATION",
            (Out::DDown, true) => "D-PAD DOWN: OBJECTIVE / MINIMAP",
            (Out::DLeft, false) => "D-PAD LEFT: RADIO MENU",
            (Out::DLeft, true) => "D-PAD LEFT: INDICATE LEFT",
            (Out::DRight, false) => "D-PAD RIGHT: PARTNER MENU",
            (Out::DRight, true) => "D-PAD RIGHT: INDICATE RIGHT",
            (Out::LUp, false) => "MOVE FORWARD",
            (Out::LUp, true) => "LEFT STICK UP (PITCH DOWN)",
            (Out::LDown, false) => "MOVE BACK",
            (Out::LDown, true) => "LEFT STICK DOWN (PITCH UP)",
            (Out::LLeft, false) => "MOVE LEFT",
            (Out::LLeft, true) => "STEER LEFT, ROLL LEFT",
            (Out::LRight, false) => "MOVE RIGHT",
            (Out::LRight, true) => "STEER RIGHT, ROLL RIGHT",
            (Out::RUp, _) => "LOOK UP",
            (Out::RDown, _) => "LOOK DOWN",
            (Out::RLeft, _) => "LOOK LEFT",
            (Out::RRight, _) => "LOOK RIGHT",
            (Out::Switch, _) => "SWAP FOOT / VEHICLE",
        }
    }
}

/// Mouse buttons as keys (their virtual keys).
pub const MOUSE_LEFT: u8 = 0x01;
pub const MOUSE_RIGHT: u8 = 0x02;
pub const MOUSE_MIDDLE: u8 = 0x04;
pub const MOUSE_BACK: u8 = 0x05;
pub const MOUSE_FORWARD: u8 = 0x06;

/// A key's name in layout files and on the overlay (`None`: not a key the layout knows).
pub fn key_name(vk: u8) -> Option<&'static str> {
    KEYS.iter().find(|k| k.0 == vk).map(|k| k.1)
}

pub fn key_from_name(s: &str) -> Option<u8> {
    KEYS.iter().find(|k| k.1.eq_ignore_ascii_case(s.trim())).map(|k| k.0)
}

/// The keys a layout binds, by virtual key, as the overlay names them.
pub const KEYS: &[(u8, &str)] = &[
    (0x1B, "ESC"),
    (0xC0, "TILDE"),
    (b'1', "1"),
    (b'2', "2"),
    (b'3', "3"),
    (b'4', "4"),
    (b'5', "5"),
    (b'6', "6"),
    (b'7', "7"),
    (b'8', "8"),
    (b'9', "9"),
    (b'0', "0"),
    (0xBD, "MINUS"),
    (0xBB, "EQUALS"),
    (0x08, "BACK"),
    (0x09, "TAB"),
    (b'Q', "Q"),
    (b'W', "W"),
    (b'E', "E"),
    (b'R', "R"),
    (b'T', "T"),
    (b'Y', "Y"),
    (b'U', "U"),
    (b'I', "I"),
    (b'O', "O"),
    (b'P', "P"),
    (0xDB, "LBRACK"),
    (0xDD, "RBRACK"),
    (0xDC, "BSLASH"),
    (0x14, "CAPS"),
    (b'A', "A"),
    (b'S', "S"),
    (b'D', "D"),
    (b'F', "F"),
    (b'G', "G"),
    (b'H', "H"),
    (b'J', "J"),
    (b'K', "K"),
    (b'L', "L"),
    (0xBA, "SEMI"),
    (0xDE, "QUOTE"),
    (0x0D, "ENTER"),
    (0xA0, "LSHIFT"),
    (b'Z', "Z"),
    (b'X', "X"),
    (b'C', "C"),
    (b'V', "V"),
    (b'B', "B"),
    (b'N', "N"),
    (b'M', "M"),
    (0xBC, "COMMA"),
    (0xBE, "PERIOD"),
    (0xBF, "SLASH"),
    (0xA1, "RSHIFT"),
    (0xA2, "LCTRL"),
    (0xA4, "LALT"),
    (0x20, "SPACE"),
    (0xA5, "RALT"),
    (0xA3, "RCTRL"),
    (0x26, "UP"),
    (0x28, "DOWN"),
    (0x25, "LEFT"),
    (0x27, "RIGHT"),
    (MOUSE_LEFT, "MOUSE1"),
    (MOUSE_RIGHT, "MOUSE2"),
    (MOUSE_MIDDLE, "MOUSE3"),
    (MOUSE_BACK, "MOUSE4"),
    (MOUSE_FORWARD, "MOUSE5"),
];

/// A layout: what each key does on foot and in a vehicle.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub name: String,
    pub foot: Vec<Out>,
    pub drive: Vec<Out>,
    /// The key that gets in or out of a vehicle: also switches the layer, at most
    /// once in 1.5 s (`None`: only `Out::Switch` keys switch).
    pub vehicle_key: Option<u8>,
}

impl Layout {
    fn empty(name: &str) -> Layout {
        Layout { name: name.to_owned(), foot: vec![Out::None; 256], drive: vec![Out::None; 256], vehicle_key: Some(b'F') }
    }

    /// What `vk` does in a layer.
    pub fn get(&self, drive: bool, vk: u8) -> Out {
        if drive { self.drive[usize::from(vk)] } else { self.foot[usize::from(vk)] }
    }

    pub fn set(&mut self, drive: bool, vk: u8, out: Out) {
        if drive {
            self.drive[usize::from(vk)] = out;
        } else {
            self.foot[usize::from(vk)] = out;
        }
    }

    /// GTA V's PC keys on GTA VI's pad controls.
    pub fn default_layout() -> Layout {
        let mut l = Layout::empty("default");
        // both layers
        for drive in [false, true] {
            for (k, o) in [
                (b'A', Out::LLeft),
                (b'D', Out::LRight),
                (0x20, Out::A),     // space: jump / handbrake
                (0xA0, Out::Ls),    // left shift: sprint / horn
                (b'F', Out::Y),     // enter / exit vehicle
                (b'E', Out::Y),     // context action, talk
                (b'C', Out::Rs),    // look behind
                (b'R', Out::X),     // melee
                (b'H', Out::B),     // flashlight / headlights
                (0x09, Out::Lb),    // tab: weapon wheel / holster
                (b'V', Out::View),  // camera, map
                (b'M', Out::View),  // interaction menu, map
                (0x1B, Out::Menu),  // esc: pause
                (b'P', Out::Menu),
                (b'Z', Out::DDown), // radar, minimap
                (0xA4, Out::DRight), // left alt: character / partner
                (0x26, Out::DUp),
                (0x28, Out::DDown),
                (0x25, Out::DLeft),
                (0x27, Out::DRight),
                (0x0D, Out::A),     // menus: accept
                (0x08, Out::B),     // menus: back
                (0x14, Out::Switch), // caps lock
                (MOUSE_MIDDLE, Out::Rs),
                (MOUSE_BACK, Out::Lb),
                (MOUSE_FORWARD, Out::Rb),
            ] {
                l.set(drive, k, o);
            }
        }
        // on foot
        for (k, o) in [
            (b'W', Out::LUp),
            (b'S', Out::LDown),
            (0xA2, Out::B), // left ctrl: crouch / rest
            (b'Q', Out::Rb), // cover
            (b'G', Out::Rb), // grenade: quick throw
            (MOUSE_LEFT, Out::Rt),
            (MOUSE_RIGHT, Out::Lt),
        ] {
            l.set(false, k, o);
        }
        // in a vehicle
        for (k, o) in [
            (b'W', Out::Rt),  // accelerate
            (b'S', Out::Lt),  // brake / reverse
            (0xA2, Out::LDown), // left ctrl: aircraft pitch up
            (b'Q', Out::X),   // aircraft: yaw left
            (b'G', Out::Rb),
            (MOUSE_LEFT, Out::Rb), // shoot
            (MOUSE_RIGHT, Out::Lt),
        ] {
            l.set(true, k, o);
        }
        l
    }

    /// The file's text: a line a binding (none for `Out::None`).
    pub fn to_text(&self) -> String {
        let mut t = format!("# Keyboard layout \"{}\": <foot|drive> <key> = <control>. F5 in the game edits it.\r\n", self.name);
        if let Some(k) = self.vehicle_key.and_then(key_name) {
            t.push_str(&format!("vehicle_key = {k}\r\n"));
        } else {
            t.push_str("vehicle_key = -\r\n");
        }
        for (drive, layer) in [(false, "foot"), (true, "drive")] {
            for &(vk, name) in KEYS {
                let o = self.get(drive, vk);
                if o != Out::None {
                    t.push_str(&format!("{layer} {name} = {}\r\n", o.code()));
                }
            }
        }
        t
    }

    /// A layout from a file's text: lines it does not understand are passed over.
    pub fn from_text(name: &str, text: &str) -> Layout {
        let mut l = Layout::empty(name);
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('#') || line.is_empty() {
                continue;
            }
            let Some((left, right)) = line.split_once('=') else { continue };
            let left = left.trim();
            if left.eq_ignore_ascii_case("vehicle_key") {
                l.vehicle_key = key_from_name(right);
                continue;
            }
            let Some((layer, key)) = left.split_once(char::is_whitespace) else { continue };
            let drive = match layer.to_ascii_lowercase().as_str() {
                "foot" => false,
                "drive" => true,
                _ => continue,
            };
            if let (Some(vk), Some(o)) = (key_from_name(key), Out::from_code(right)) {
                l.set(drive, vk, o);
            }
        }
        l
    }
}

/// Where layouts are kept: `Saves` beside the game's executable, as the F1
/// menu's shared saves are (`VICTORY_SAVE_SHARE`, which the launcher sets), as
/// `keyboard <name>.txt` with `keyboard active.txt` naming the one in use; else
/// `%LOCALAPPDATA%\victory\keyboard` (or under `VICTORY_HOME`).
pub fn folder() -> Option<std::path::PathBuf> {
    if let Some(share) = std::env::var_os("VICTORY_SAVE_SHARE").filter(|v| !v.is_empty()) {
        return Some(std::path::PathBuf::from(share));
    }
    let home = std::env::var_os("VICTORY_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(|l| std::path::PathBuf::from(l).join("victory")))?;
    Some(home.join("keyboard"))
}

/// The file names layouts take in [`folder`] (beside other files there).
const PREFIX: &str = "keyboard ";
const ACTIVE: &str = "keyboard active.txt";

/// A layout's file.
pub fn file(name: &str) -> Option<std::path::PathBuf> {
    Some(folder()?.join(format!("{PREFIX}{name}.txt")))
}

/// The layouts saved, by name (sorted).
pub fn saved() -> Vec<String> {
    let Some(dir) = folder() else { return Vec::new() };
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map(|d| {
            d.filter_map(Result::ok)
                .filter_map(|e| {
                    let n = e.file_name().to_str()?.to_owned();
                    (n != ACTIVE).then(|| n.strip_prefix(PREFIX)?.strip_suffix(".txt").map(str::to_owned)).flatten()
                })
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

/// Reads the layout `name` from its file.
pub fn read(name: &str) -> Option<Layout> {
    let text = std::fs::read_to_string(file(name)?).ok()?;
    Some(Layout::from_text(name, &text))
}

/// Writes `layout` to its file and makes it the one used at the next start.
pub fn write(layout: &Layout) -> std::io::Result<()> {
    let dir = folder().ok_or_else(|| std::io::Error::other("no folder for keyboard layouts"))?;
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join(format!("{PREFIX}{}.txt", layout.name)), layout.to_text())?;
    std::fs::write(dir.join(ACTIVE), &layout.name)
}

/// Removes the layout `name`'s file.
pub fn remove(name: &str) -> std::io::Result<()> {
    std::fs::remove_file(file(name).ok_or_else(|| std::io::Error::other("no folder for keyboard layouts"))?)
}

fn current_lock() -> &'static RwLock<Layout> {
    static CURRENT: OnceLock<RwLock<Layout>> = OnceLock::new();
    CURRENT.get_or_init(|| {
        let active = folder().and_then(|d| std::fs::read_to_string(d.join(ACTIVE)).ok()).map(|s| s.trim().to_owned());
        let layout = active.as_deref().and_then(read).unwrap_or_else(Layout::default_layout);
        tracing::info!(name = layout.name, "keyboard layout");
        RwLock::new(layout)
    })
}

/// The layout in use.
pub fn current() -> std::sync::RwLockReadGuard<'static, Layout> {
    current_lock().read().unwrap_or_else(|e| e.into_inner())
}

/// Puts `layout` in use (from now on; [`write`] keeps it).
pub fn set_current(layout: Layout) {
    *current_lock().write().unwrap_or_else(|e| e.into_inner()) = layout;
}

/// Whether the overlay is shown.
pub fn overlay_open() -> bool {
    OVERLAY_OPEN.load(Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_layout_reads_back_as_written() {
        let mut l = Layout::default_layout();
        l.name = "mine".into();
        l.set(true, b'J', Out::DLeft);
        l.vehicle_key = Some(b'E');
        let back = Layout::from_text("mine", &l.to_text());
        assert_eq!(back, l);
        // No vehicle key.
        l.vehicle_key = None;
        assert_eq!(Layout::from_text("mine", &l.to_text()).vehicle_key, None);
    }

    #[test]
    fn the_default_is_gta_v_on_gta_vi() {
        let l = Layout::default_layout();
        assert_eq!((l.get(false, b'W'), l.get(true, b'W')), (Out::LUp, Out::Rt));
        assert_eq!((l.get(false, b'S'), l.get(true, b'S')), (Out::LDown, Out::Lt));
        assert_eq!((l.get(false, 0x20), l.get(true, 0x20)), (Out::A, Out::A));
        assert_eq!((l.get(false, MOUSE_LEFT), l.get(true, MOUSE_LEFT)), (Out::Rt, Out::Rb));
        assert_eq!(l.get(false, 0xA0), Out::Ls);
        assert_eq!(l.get(false, 0x14), Out::Switch);
    }

    #[test]
    fn every_name_is_short_and_known() {
        for o in OUTS {
            assert!(o.code().len() <= 4);
            assert_eq!(Out::from_code(o.code()), Some(o));
            for d in [false, true] {
                assert!(o.meaning(d).len() <= 40, "{}", o.meaning(d));
                assert!(o.short(d).len() <= 4, "{}", o.short(d));
            }
        }
        for &(vk, name) in KEYS {
            assert_eq!(key_from_name(name), Some(vk));
            assert!(name.len() <= 6);
        }
    }

    #[test]
    fn unknown_lines_are_passed_over() {
        let l = Layout::from_text("x", "garbage\nfoot W = LUP\nfoot NOPE = A\ndrive W = WHAT\nvehicle_key = G\n");
        assert_eq!(l.get(false, b'W'), Out::LUp);
        assert_eq!(l.get(true, b'W'), Out::None);
        assert_eq!(l.vehicle_key, Some(b'G'));
    }
}
