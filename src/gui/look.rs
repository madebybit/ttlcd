//! Colours, line icons and the small pieces every screen is made of.

use gpui::{prelude::*, *};

pub fn c(rgba: u32) -> Hsla {
    gpui::rgba(rgba).into()
}

/// The window's palette: four colors picked in Settings, and the shades made out of them.
pub mod pal {
    use super::{c, Hsla};
    use crate::store::GuiColors;
    use crate::theme::Color;
    use std::sync::RwLock;

    #[derive(Clone, Copy)]
    struct Shades {
        bg: u32,
        card: u32,
        raised: u32,
        popup: u32,
        canvas: u32,
        text: u32,
        dim: u32,
        faint: u32,
        accent: u32,
        accent_over: u32,
        on_accent: u32,
        ok: u32,
        warn: u32,
        bad: u32,
        /// White on dark panels, black on light ones: lines and fields are this color, faded.
        ink: u32,
    }

    /// Shades of the default colors. The two accents are the ends of the ring in the app icon.
    const DEFAULT: Shades = Shades {
        bg: 0x08090cff,
        card: 0x111217ff,
        raised: 0x1a1c23ff,
        popup: 0x181a21ff,
        canvas: 0x0b0d12ff,
        text: 0xf1f3f8ff,
        dim: 0xa7adbcff,
        faint: 0x747b8cff,
        accent: 0x29d3ffff,
        accent_over: 0x6fe2ffff,
        on_accent: 0x04212bff,
        ok: 0x50dc94ff,
        warn: 0xffc24bff,
        bad: 0xff7a6bff,
        ink: 0xffffff00,
    };
    static NOW: RwLock<Shades> = RwLock::new(DEFAULT);

    fn mix(a: Color, b: Color, k: f32) -> Color {
        let m = |i: usize| (a.0[i] as f32 + (b.0[i] as f32 - a.0[i] as f32) * k).round() as u8;
        Color([m(0), m(1), m(2), 255])
    }
    fn light(x: Color) -> f32 {
        let l = |i: usize| (x.0[i] as f32 / 255.).powf(2.2);
        0.2126 * l(0) + 0.7152 * l(1) + 0.0722 * l(2)
    }
    /// WCAG contrast, from 1 (same color) to 21.
    pub fn contrast(a: Color, b: Color) -> f32 {
        let (a, b) = (light(a), light(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
    fn readable_on(x: Color) -> Color {
        if contrast(Color::WHITE, x) > contrast(Color::BLACK, x) { Color::WHITE } else { Color::BLACK }
    }

    fn shades(g: &GuiColors) -> Shades {
        if *g == GuiColors::default() {
            return DEFAULT;
        }
        let u = |x: Color| u32::from_be_bytes([x.0[0], x.0[1], x.0[2], 255]);
        let ink = readable_on(g.panels);
        let dark = ink == Color::WHITE;
        // text nobody can read would also hide the way back to other colors
        let text = if contrast(g.text, g.panels) < 2.5 || contrast(g.text, g.background) < 1.5 { ink } else { g.text };
        let state = |v: u32| {
            let [r, gr, b, _] = v.to_be_bytes();
            u(mix(Color([r, gr, b, 255]), Color::BLACK, if dark { 0. } else { 0.42 }))
        };
        Shades {
            bg: u(g.background),
            card: u(g.panels),
            raised: u(mix(g.panels, ink, if dark { 0.045 } else { 0.025 })),
            popup: u(mix(g.panels, ink, if dark { 0.035 } else { 0. })),
            canvas: u(mix(g.background, g.panels, 0.35)),
            text: u(text),
            dim: u(mix(g.panels, text, 0.7)),
            faint: u(mix(g.panels, text, 0.52)),
            accent: u(g.accent),
            accent_over: u(mix(g.accent, ink, 0.2)),
            on_accent: u(mix(readable_on(g.accent), g.accent, 0.08)),
            ok: state(DEFAULT.ok),
            warn: state(DEFAULT.warn),
            bad: state(DEFAULT.bad),
            ink: u(ink) & 0xffffff00,
        }
    }

    pub fn set(g: &GuiColors) {
        *NOW.write().unwrap() = shades(g);
    }

    macro_rules! solid { ($($name:ident)*) => { $(pub fn $name() -> Hsla { c(NOW.read().unwrap().$name) })* } }
    solid! { bg card raised popup canvas text dim faint accent accent_over on_accent ok warn bad }

    pub fn accent_rgb() -> [u8; 3] {
        let [r, g, b, _] = NOW.read().unwrap().accent.to_be_bytes();
        [r, g, b]
    }
    /// Lines, fields and everything laid over a panel; `alpha` from 0 to 255.
    pub fn ink(alpha: u8) -> Hsla {
        c(NOW.read().unwrap().ink | alpha as u32)
    }
    pub fn field() -> Hsla {
        ink(0x0d)
    }
    pub fn hover() -> Hsla {
        ink(0x14)
    }
    pub fn press() -> Hsla {
        ink(0x21)
    }
    pub fn line() -> Hsla {
        ink(0x14)
    }

    #[cfg(test)]
    mod tests {
        use super::{contrast, shades, Color, GuiColors};

        fn col(v: u32) -> Color {
            let [r, g, b, a] = v.to_be_bytes();
            Color([r, g, b, a])
        }

        #[test]
        fn ready_made_colors_are_readable() {
            for (name, g) in crate::gui::settings::LOOKS {
                let s = shades(&g);
                assert!(contrast(col(s.text), col(s.card)) > 7., "{name}: text");
                assert!(contrast(col(s.dim), col(s.raised)) > 4., "{name}: dim");
                assert!(contrast(col(s.on_accent), col(s.accent)) > 4., "{name}: accent");
            }
        }

        #[test]
        fn unreadable_text_is_replaced() {
            for c in [0x000000, 0xffffff, 0x808080, 0x2040c0] {
                let s = shades(&GuiColors::new(c, c, c, c));
                assert!(contrast(col(s.text), col(s.card)) > 4., "{c:06x}");
            }
        }
    }
}

/// Line icons on a 24 x 24 grid.
pub mod icon {
    pub const PLUS: &str = "M12 5v14M5 12h14";
    pub const MINUS: &str = "M5 12h14";
    pub const CLOSE: &str = "M6 6l12 12M18 6L6 18";
    pub const CHECK: &str = "M5 12.5l4.5 4.500L19 7.5";
    pub const DOWN: &str = "M6 9.500l6 6 6-6";
    pub const RIGHT: &str = "M9.5 6l6 6-6 6";
    pub const DOTS: &str = "M5.5 12v.01M12 12v.01M18.5 12v.01";
    pub const UNDO: &str = "M8 5L4 9l4 4M4 9h10a5.5 5.5 0 0 1 0 11h-3";
    pub const REDO: &str = "M16 5l4 4-4 4M20 9H10a5.5 5.5 0 0 0 0 11h3";
    pub const GEAR: &str = "M4 7h9M17 7h3M4 17h3M11 17h9M15 4.800v4.400M9 14.800v4.400M15 4.800a2.2 2.2 0 1 1 0 4.4 2.2 2.2 0 0 1 0-4.400M9 14.800a2.2 2.2 0 1 1 0 4.4 2.2 2.2 0 0 1 0-4.4";
    pub const SUN: &str = "M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8M12 2.500v2M12 19.500v2M2.5 12h2M19.5 12h2M5.3 5.300l1.4 1.400M17.3 17.300l1.4 1.400M5.3 18.700l1.4-1.400M17.3 6.700l1.4-1.4";
    pub const MOON: &str = "M20 14.500A8.5 8.5 0 0 1 9.5 4a8.5 8.5 0 1 0 10.5 10.500z";
    pub const EYE: &str = "M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12zM12 9.200a2.8 2.8 0 1 0 0 5.6 2.8 2.8 0 0 0 0-5.6";
    pub const EYE_OFF: &str = "M4 4l16 16M9.5 6A9.5 9.5 0 0 1 12 5.500c6 0 9.5 6.5 9.5 6.500a16 16 0 0 1-3 3.700M6.3 7.700A16 16 0 0 0 2.5 12S6 18.5 12 18.500a9.5 9.5 0 0 0 4-.9";
    pub const LOCK: &str = "M6 11h12v9H6zM8.5 11V7.500a3.5 3.5 0 0 1 7 0V11";
    pub const UNLOCK: &str = "M6 11h12v9H6zM8.5 11V7a3.5 3.5 0 0 1 6.8-1";
    pub const COPY: &str = "M9 9h11v11H9zM15 9V4H4v11h5";
    pub const TRASH: &str = "M4 7h16M9 7V4h6v3M6.5 7l.8 13h9.400l.8-13M10 11v5M14 11v5";
    pub const PENCIL: &str = "M4 20l1-4.500L16.5 4l3.5 3.500L8.5 19zM14 6.500l3.5 3.5";
    pub const UP_ARROW: &str = "M12 19V5M6 11l6-6 6 6";
    pub const DOWN_ARROW: &str = "M12 5v14M6 13l6 6 6-6";
    pub const FRONT: &str = "M5 4h14M12 20V9M7 13.500L12 8.500l5 5";
    pub const BACK: &str = "M5 20h14M12 4v11M7 10.500l5 5 5-5";
    pub const IMPORT: &str = "M12 4v11M7 10.500l5 5 5-5M4 16v4h16v-4";
    pub const EXPORT: &str = "M12 15V4M7 8.500l5-5 5 5M4 16v4h16v-4";
    pub const FOLDER: &str = "M3.5 6h6l2 2.500h9V19h-17z";
    pub const WARN: &str = "M12 9v4.500M12 16.800v.01M12 3.500L2.5 20h19z";
    pub const INFO: &str = "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18M12 11v5.500M12 7.500v.01";
    pub const KEYS: &str = "M3 6h18v12H3zM7 10v.01M11 10v.01M15 10v.01M8 14h8";
    pub const SCREEN: &str = "M4 4h16v16H4zM8 8h8v8H8z";
    pub const PULSE: &str = "M3 12h4l3-7 4 14 3-7h4";
    pub const LAYERS: &str = "M12 4l9 4.5-9 4.5-9-4.500zM3.5 13L12 17.3 20.5 13";
    pub const PALETTE: &str = "M12 3.500a8.5 8.5 0 1 0 0 17c1.5 0 2-1 1.5-2.1-.6-1.5.3-2.7 1.9-2.700h2.200a2.9 2.9 0 0 0 2.9-3.200A8.5 8.5 0 0 0 12 3.500M8 11.500v.01M11 7.800v.01M15.5 9v.01";
    pub const GRID: &str = "M4 4h16v16H4zM4 9.300h16M4 14.700h16M9.3 4v16M14.7 4v16";
    pub const MAGNET: &str = "M6 4v8a6 6 0 0 0 12 0V4h-4v8a2 2 0 0 1-4 0V4zM6 8h4M14 8h4";
    pub const GUIDES: &str = "M12 3v18M3 12h3M9 12h6M18 12h3M7 7h3M14 17h3";
    pub const FIT: &str = "M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5";
    pub const FILM: &str = "M4 5h16v14H4zM8 5v14M16 5v14M4 9.700h4M4 14.300h4M16 9.700h4M16 14.300h4";
    // widget kinds
    pub const TEXT: &str = "M5 7V5h14v2M12 5v14M9 19h6";
    pub const SENSOR: &str = "M5 20V11M12 20V4M19 20v-6";
    pub const CLOCK: &str = "M12 3.500a8.5 8.5 0 1 0 0 17 8.5 8.5 0 0 0 0-17M12 7.500V12l3 2";
    pub const GAUGE: &str = "M5.5 18.500a9 9 0 1 1 13 0M12 13.500l4-4.5";
    pub const BAR: &str = "M3 9h18v6H3zM3 12h10";
    pub const GRAPH: &str = "M4 4v16h16M7.5 15l3.5-5 3 3 5-6.5";
    pub const IMAGE: &str = "M4 5h16v14H4zM4 16l4.5-4.5 4 4 2.5-2.5 5 5M15.5 9v.01";
    pub const RECT: &str = "M4 6.500h16v11H4z";
    pub const ELLIPSE: &str = "M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16";
    pub const LINE: &str = "M5 19L19 5";
    // alignment
    pub const AL_LEFT: &str = "M4 4v16M8 8h11M8 15h7";
    pub const AL_CENTER: &str = "M12 4v16M6 8h12M8 15h8";
    pub const AL_RIGHT: &str = "M20 4v16M5 8h11M9 15h7";
    pub const AL_TOP: &str = "M4 4h16M8 8v11M15 8v7";
    pub const AL_MIDDLE: &str = "M4 12h16M8 6v12M15 8v8";
    pub const AL_BOTTOM: &str = "M4 20h16M8 5v11M15 9v7";
    pub const TX_LEFT: &str = "M4 6h16M4 12h10M4 18h13";
    pub const TX_CENTER: &str = "M4 6h16M7 12h10M5.5 18h13";
    pub const TX_RIGHT: &str = "M4 6h16M10 12h10M7 18h13";
}

pub fn ic(path: &str, side: f32, color: Hsla) -> Svg {
    let s = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="{path}"/></svg>"##);
    svg().data(s.as_bytes()).size(px(side)).flex_none().text_color(color)
}

/// Icon of a widget, by the name of its kind.
pub fn kind_icon(type_name: &str) -> &'static str {
    match type_name {
        "Text" => icon::TEXT,
        "Sensor" => icon::SENSOR,
        "Clock" => icon::CLOCK,
        "Gauge" => icon::GAUGE,
        "Bar" => icon::BAR,
        "Graph" => icon::GRAPH,
        "Image" => icon::IMAGE,
        "GIF/Video" => icon::FILM,
        _ => icon::RECT,
    }
}

static FONT: std::sync::OnceLock<&str> = std::sync::OnceLock::new();

/// Linux has no single interface font: take the first of the usual ones that is installed.
pub fn pick_font(installed: &[String]) {
    const LINUX: [&str; 8] = ["Inter", "Noto Sans", "Open Sans", "Roboto", "Ubuntu", "Cantarell", "Liberation Sans", "DejaVu Sans"];
    let f = if cfg!(windows) { "Segoe UI" } else { LINUX.into_iter().find(|n| installed.iter().any(|i| i == n)).unwrap_or(".SystemUIFont") };
    let _ = FONT.set(f);
}
pub fn font_name() -> &'static str {
    FONT.get().copied().unwrap_or(".SystemUIFont")
}

pub fn shadow() -> Vec<BoxShadow> {
    vec![BoxShadow { color: c(0x00000099), offset: point(px(0.), px(8.)), blur_radius: px(28.), spread_radius: px(0.), inset: false }]
}

struct Tip(SharedString);
impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().pt_4().font_family(font_name()).child(
            div().max_w(px(320.)).px(px(10.)).py(px(6.)).rounded(px(9.)).bg(pal::popup()).border_1().border_color(pal::line()).shadow(shadow()).text_size(px(12.5)).text_color(pal::text()).child(self.0.clone()),
        )
    }
}
pub fn tip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let t = text.into();
    move |_, cx| cx.new(|_| Tip(t.clone())).into()
}

/// A rounded panel of the main window.
pub fn card() -> Div {
    div().flex().flex_col().rounded(px(16.)).bg(pal::card()).border_1().border_color(pal::line()).overflow_hidden()
}

/// Square button with only an icon. `on` paints it as switched on.
pub fn icon_btn(id: impl Into<ElementId>, path: &str, side: f32, on: bool) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(side))
        .rounded(px(side * 0.3))
        .cursor_pointer()
        .when(on, |d| d.bg(pal::accent().opacity(0.16)))
        .hover(move |s| s.bg(if on { pal::accent().opacity(0.24) } else { pal::hover() }))
        .active(|s| s.bg(pal::press()))
        .child(ic(path, side * 0.58, if on { pal::accent() } else { pal::dim() }))
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    Plain,
    Main,
    Danger,
}

pub fn btn(id: impl Into<ElementId>, icon: Option<&str>, text: impl Into<SharedString>, tone: Tone) -> Stateful<Div> {
    let (bg, fg, over) = match tone {
        Tone::Plain => (pal::press(), pal::text(), pal::ink(0x30)),
        Tone::Main => (pal::accent(), pal::on_accent(), pal::accent_over()),
        Tone::Danger => (pal::bad().opacity(0.16), pal::bad(), pal::bad().opacity(0.26)),
    };
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(7.))
        .h(px(32.))
        .px(px(13.))
        .rounded(px(10.))
        .bg(bg)
        .text_color(fg)
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(move |s| s.bg(over))
        .children(icon.map(|i| ic(i, 15., fg)))
        .child(text.into())
}

pub fn switch(on: bool) -> Div {
    div()
        .flex()
        .flex_none()
        .w(px(36.))
        .h(px(21.))
        .p(px(3.))
        .rounded_full()
        .bg(if on { pal::accent() } else { pal::ink(0x2b) })
        .when(on, |d| d.justify_end())
        .child(div().size(px(15.)).rounded_full().bg(if on { pal::on_accent() } else { c(0xffffffff) }))
}

pub fn title(text: impl Into<SharedString>) -> Div {
    div().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).text_color(pal::text()).child(text.into())
}
pub fn note(text: impl Into<SharedString>) -> Div {
    div().text_size(px(12.)).line_height(relative(1.45)).text_color(pal::faint()).child(text.into())
}

/// One line of a menu.
pub fn menu_row(id: impl Into<ElementId>, icon: Option<&str>, text: impl Into<SharedString>, keys: &str, enabled: bool) -> Stateful<Div> {
    let fg = if enabled { pal::text() } else { pal::faint() };
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(10.))
        .h(px(32.))
        .px(px(10.))
        .rounded(px(9.))
        .text_size(px(13.))
        .text_color(fg)
        .whitespace_nowrap()
        .when(enabled, |d| d.cursor_pointer().hover(|s| s.bg(pal::hover())))
        .children(icon.map(|i| ic(i, 16., if enabled { pal::dim() } else { pal::faint() })))
        .child(div().flex_1().min_w_0().truncate().child(text.into()))
        .when(!keys.is_empty(), |d| d.child(div().pl_4().text_size(px(11.5)).text_color(pal::faint()).child(keys.to_string())))
}
pub fn menu_line() -> Div {
    div().h(px(1.)).mx(px(8.)).my(px(5.)).bg(pal::line())
}
