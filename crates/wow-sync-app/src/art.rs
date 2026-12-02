//! Tray art and icon tables (no GPUI types; runs on every platform).

use crate::theme::Tone;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Check,
    Sync,
    Hourglass,
    Alert,
    Error,
    Dashed,
    Pause,
}

impl Icon {
    pub fn path(self) -> &'static str {
        match self {
            Icon::Check => "icons/check.svg",
            Icon::Sync => "icons/sync.svg",
            Icon::Hourglass => "icons/hourglass.svg",
            Icon::Alert => "icons/alert.svg",
            Icon::Error => "icons/error.svg",
            Icon::Dashed => "icons/dashed.svg",
            Icon::Pause => "icons/pause.svg",
        }
    }
}

pub fn tone_icon(t: Tone) -> Icon {
    match t {
        Tone::Ok => Icon::Check,
        Tone::Working => Icon::Sync,
        Tone::Waiting => Icon::Hourglass,
        Tone::Help => Icon::Alert,
        Tone::Error => Icon::Error,
        Tone::Unknown => Icon::Dashed,
        Tone::Paused => Icon::Pause,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayShape {
    SetupDot,
    Check,
    Arrows,
    Hourglass,
    Exclamation,
    Cross,
    Bars,
}

pub fn shape_of(tone: Tone) -> TrayShape {
    match tone {
        Tone::Ok => TrayShape::Check,
        Tone::Working => TrayShape::Arrows,
        Tone::Waiting => TrayShape::Hourglass,
        Tone::Help | Tone::Unknown => TrayShape::Exclamation,
        Tone::Error => TrayShape::Cross,
        Tone::Paused => TrayShape::Bars,
    }
}

/// 32x32 RGBA: the brand art (D-22) plus a status overlay in the lower-right quadrant. The shape (not
/// the colour) carries the meaning, with a contrasting outline for light and dark taskbars.
pub fn tray_rgba(shape: TrayShape) -> Vec<u8> {
    const N: usize = 32;
    let mut px = vec![0u8; N * N * 4];
    let mut put = |x: i32, y: i32, c: [u8; 4]| {
        if (0..N as i32).contains(&x) && (0..N as i32).contains(&y) {
            let i = (y as usize * N + x as usize) * 4;
            px[i..i + 4].copy_from_slice(&c);
        }
    };
    let white = [0xff, 0xff, 0xff, 0xff];
    let dark = [0x10, 0x14, 0x1c, 0xff];
    let base = crate::brand::tray_base();
    for (i, p) in base.as_chunks::<4>().0.iter().enumerate() {
        let (x, y) = ((i % N) as i32, (i / N) as i32);
        put(x, y, *p);
    }
    let (cx, cy, r) = (23.0f32, 23.0f32, 8.5f32);
    for y in 0..N as i32 {
        for x in 0..N as i32 {
            let d = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt();
            if d <= r + 1.0 {
                put(x, y, dark);
            }
            if d <= r {
                put(x, y, white);
            }
        }
    }
    let ink = match shape {
        TrayShape::SetupDot => [0x2b, 0x7f, 0xff, 0xff],
        _ => [0x10, 0x14, 0x1c, 0xff],
    };
    macro_rules! line {
        ($x0:expr, $y0:expr, $x1:expr, $y1:expr) => {{
            let (x0, y0, x1, y1): (i32, i32, i32, i32) = ($x0, $y0, $x1, $y1);
            for t in 0..=30 {
                let (x, y) = (x0 + (x1 - x0) * t / 30, y0 + (y1 - y0) * t / 30);
                for (ox, oy) in [(0, 0), (1, 0), (0, 1)] {
                    put(x + ox, y + oy, ink);
                }
            }
        }};
    }
    match shape {
        TrayShape::SetupDot => {
            for y in 21..=26 {
                for x in 21..=26 {
                    put(x, y, ink);
                }
            }
        }
        TrayShape::Check => {
            line!(19, 23, 22, 26);
            line!(22, 26, 28, 19);
        }
        TrayShape::Arrows => {
            for y in 0..N as i32 {
                for x in 0..N as i32 {
                    let d = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt();
                    let on_ring = (4.0..=6.0).contains(&d);
                    let gap = x > 24 && y < 22;
                    if on_ring && !gap {
                        put(x, y, ink);
                    }
                }
            }
            line!(25, 15, 28, 20);
            line!(28, 20, 22, 20);
        }
        TrayShape::Hourglass => {
            line!(19, 18, 28, 18);
            line!(19, 29, 28, 29);
            line!(20, 18, 24, 23);
            line!(27, 18, 23, 23);
            line!(20, 29, 24, 24);
            line!(27, 29, 23, 24);
        }
        TrayShape::Exclamation => {
            for y in 17..=24 {
                for x in 22..=24 {
                    put(x, y, ink);
                }
            }
            for y in 26..=28 {
                for x in 22..=24 {
                    put(x, y, ink);
                }
            }
        }
        TrayShape::Cross => {
            line!(19, 19, 28, 28);
            line!(28, 19, 19, 28);
        }
        TrayShape::Bars => {
            for y in 18..=28 {
                for x in [20, 21, 26, 27] {
                    put(x, y, ink);
                }
            }
        }
    }
    px
}
