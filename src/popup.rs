//! A non-activating, per-thread candidate window. The host retains focus.
#![allow(unsafe_op_in_unsafe_fn)]
#[path = "refresh.rs"]
mod refresh;
use crate::engine::{Action, View};
use crate::settings::Preferences;
use std::{
    cell::{Cell, RefCell},
    mem::size_of,
    ptr::{null, null_mut},
    rc::Rc,
    time::{Duration, Instant},
};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::{LibraryLoader::*, Registry::*},
        UI::{Accessibility::*, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::w,
};

pub fn module() -> HINSTANCE {
    unsafe {
        let mut h = null_mut();
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            module as *const () as *const u16,
            &mut h,
        );
        h
    }
}

pub fn caret() -> RECT {
    unsafe {
        let mut p = POINT::default();
        let focus = GetFocus();
        if focus.is_null() || GetCaretPos(&mut p) == 0 || ClientToScreen(focus, &mut p) == 0 {
            GetCursorPos(&mut p);
        }
        rect(p.x, p.y, p.x + 1, p.y + 20)
    }
}

fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
    RECT {
        left,
        top,
        right,
        bottom,
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Placement {
    Input,
    Language,
}

fn popup_origin(
    area: RECT,
    anchor: RECT,
    w: i32,
    h: i32,
    gap: i32,
    placement: Placement,
) -> (i32, i32) {
    let above = anchor.top - h - gap;
    let below = anchor.bottom + gap;
    let mut x = anchor.left - 2 * gap;
    let y = match placement {
        Placement::Language if above >= area.top => above,
        // At the top of the work area, keep the notice beside the caret
        // so it still cannot be confused with a suggestion beneath it.
        Placement::Language => {
            x = if anchor.right + gap + w <= area.right {
                anchor.right + gap
            } else {
                anchor.left - gap - w
            };
            anchor.top + (anchor.bottom - anchor.top - h) / 2
        }
        Placement::Input if below + h <= area.bottom => below,
        Placement::Input => above,
    };
    (
        x.clamp(area.left, (area.right - w).max(area.left)),
        y.clamp(area.top, (area.bottom - h).max(area.top)),
    )
}

fn rgb(hex: u32) -> u32 {
    (hex & 255) << 16 | (hex & 0xff00) | ((hex >> 16) & 255)
}
fn mix(a: u32, b: u32, p: u32) -> u32 {
    let channel = |i: u32| (((a >> i) & 255) * (100 - p) + ((b >> i) & 255) * p) / 100;
    channel(0) | channel(8) << 8 | channel(16) << 16
}

#[derive(Clone, Copy)]
struct Palette {
    bg: u32,
    fg: u32,
    sub: u32,
    line: u32,
    active: u32,
    on_active: u32,
    hover: u32,
    accent: u32,
}

unsafe fn dark_mode() -> bool {
    let mut light = 1u32;
    let _ = RegGetValueW(
        HKEY_CURRENT_USER,
        w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
        w!("AppsUseLightTheme"),
        RRF_RT_REG_DWORD,
        null_mut(),
        (&mut light as *mut u32).cast(),
        &mut 4,
    );
    light == 0
}
impl Palette {
    unsafe fn system(dark: bool, custom: Option<u32>) -> Self {
        let mut high = HIGHCONTRASTW {
            cbSize: size_of::<HIGHCONTRASTW>() as u32,
            ..Default::default()
        };
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            high.cbSize,
            (&mut high as *mut HIGHCONTRASTW).cast(),
            0,
        );
        if high.dwFlags & HCF_HIGHCONTRASTON != 0 {
            let fg = GetSysColor(COLOR_WINDOWTEXT);
            let bg = GetSysColor(COLOR_WINDOW);
            return Self {
                bg,
                fg,
                sub: fg,
                line: fg,
                active: GetSysColor(COLOR_HIGHLIGHT),
                on_active: GetSysColor(COLOR_HIGHLIGHTTEXT),
                hover: bg,
                accent: fg,
            };
        }
        let mut color = 0x0067c0;
        DwmGetColorizationColor(&mut color, &mut 0);
        let (bg, fg) = if dark {
            (rgb(0x292929), rgb(0xf6f6f6))
        } else {
            (rgb(0xfafafa), rgb(0x191919))
        };
        let accent = mix(
            rgb(custom.unwrap_or(color)),
            if dark { 0xffffff } else { 0 },
            if dark { 48 } else { 23 },
        );
        Self {
            bg,
            fg,
            sub: mix(bg, fg, 69),
            line: mix(bg, fg, 12),
            active: mix(bg, accent, if dark { 24 } else { 14 }),
            on_active: fg,
            hover: mix(bg, fg, 8),
            accent,
        }
    }
}

struct Frame {
    translation: Option<Vec<String>>,
    sense: usize,
    view: View,
    font: Rc<Font>,
    w: i32,
    h: i32,
    unit: i32,
    mid: i32,
    buttons: Vec<(RECT, Action)>,
    icon: Option<(usize, Rc<Surface>)>,
}
struct Font {
    resources: crate::resources::Resources,
    face: HFONT,
    dpi: u32,
    height: i32,
    digit: i32,
    hanzi: i32,
    spacing: i32,
    icons: RefCell<Vec<(usize, Rc<Surface>)>>,
}
impl Drop for Font {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.face);
        }
    }
}

unsafe fn measure(dc: HDC, s: &str) -> i32 {
    let w: Vec<_> = s.encode_utf16().collect();
    let mut size = SIZE::default();
    GetTextExtentPoint32W(dc, w.as_ptr(), w.len() as i32, &mut size);
    size.cx
}

unsafe fn label(dc: HDC, s: &str, mut r: RECT, align: u32, color: u32) {
    let w: Vec<_> = s.encode_utf16().collect();
    SetTextColor(dc, color);
    DrawTextW(
        dc,
        w.as_ptr(),
        w.len() as i32,
        &mut r,
        DT_VCENTER | DT_NOPREFIX | DT_SINGLELINE | DT_END_ELLIPSIS | align,
    );
}
unsafe fn fill(dc: HDC, r: RECT, color: u32, radius: i32) {
    let brush = CreateSolidBrush(color);
    if radius > 0 {
        let prev = SelectObject(dc, brush);
        RoundRect(dc, r.left, r.top, r.right, r.bottom, radius * 2, radius * 2);
        SelectObject(dc, prev);
    } else {
        FillRect(dc, &r, brush);
    }
    DeleteObject(brush);
}

impl Font {
    unsafe fn new(dc: HDC, dpi: u32, prefs: Preferences) -> Rc<Self> {
        // Explorer uses the icon-title font for file names. Keep the system's
        // face, point size, font linking and settings for Simplified Chinese.
        let mut lf = LOGFONTW::default();
        if SystemParametersInfoForDpi(
            SPI_GETICONTITLELOGFONT,
            size_of::<LOGFONTW>() as u32,
            (&mut lf as *mut LOGFONTW).cast(),
            0,
            dpi,
        ) == 0
        {
            SystemParametersInfoW(
                SPI_GETICONTITLELOGFONT,
                size_of::<LOGFONTW>() as u32,
                (&mut lf as *mut LOGFONTW).cast(),
                0,
            );
        }
        lf.lfHeight = (lf.lfHeight as f64 * prefs.scale as f64 / 100.).round() as i32;
        let font = CreateFontIndirectW(&lf);
        let before = SelectObject(dc, font);
        let mut tm = TEXTMETRICW::default();
        GetTextMetricsW(dc, &mut tm);
        let digit = measure(dc, "1");
        let hanzi = measure(dc, "你").max(1);
        SelectObject(dc, before);
        Rc::new(Self {
            resources: Default::default(),
            face: font,
            dpi,
            height: tm.tmHeight,
            digit,
            hanzi,
            spacing: match prefs.spacing {
                0 => 0,
                2 => ((hanzi + 3) / 5).max(2),
                _ => ((hanzi + 5) / 10).max(1),
            },
            icons: RefCell::default(),
        })
    }
    fn hanzi_width(&self, word: &str) -> Option<i32> {
        if word.len() < 6
            || self.spacing == 0
            || !word
                .chars()
                .all(|c| matches!(c, '㐀'..='鿿' | '\u{20000}'..='\u{323af}'))
        {
            return None;
        }
        let count = word.chars().count() as i32;
        Some(count * self.hanzi + (count - 1) * self.spacing)
    }
    unsafe fn candidate(&self, dc: HDC, word: &str, r: RECT, color: u32) {
        // Keep display spacing out of the candidate, reading and learned text.
        // Never split a surrogate pair or apply tracking to emoji or Latin text.
        if let Some(width) = self.hanzi_width(word)
            && width <= r.right - r.left
        {
            let mut x = r.left + (r.right - r.left - width) / 2;
            SetTextColor(dc, color);
            for ch in word.chars() {
                let mut buf = [0u16; 2];
                let glyph = ch.encode_utf16(&mut buf);
                let mut cell = rect(x, r.top, x + self.hanzi, r.bottom);
                DrawTextW(
                    dc,
                    glyph.as_ptr(),
                    glyph.len() as i32,
                    &mut cell,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );
                x += self.hanzi + self.spacing;
            }
        } else {
            label(dc, word, r, DT_CENTER, color);
        }
    }
    unsafe fn icon(&self, dc: HDC, png: &[u8]) -> Option<Rc<Surface>> {
        let id = png.as_ptr() as usize;
        let mut cache = self.icons.borrow_mut();
        if let Some((_, image)) = cache.iter().find(|(key, _)| *key == id) {
            return Some(image.clone());
        }
        let size = self.height;
        let pixels = crate::emoji::downsample(png, size as usize)?;
        // Cached icons never change size. Allocate exactly their pixels.
        let image = Rc::new(Surface::exact(dc, size, size)?);
        for (y, row) in pixels.chunks_exact(size as usize).enumerate() {
            std::ptr::copy_nonoverlapping(
                row.as_ptr(),
                image.pixels.add(y * image.width as usize),
                row.len(),
            );
        }
        if cache.len() == 8 {
            cache.remove(0);
        }
        cache.push((id, image.clone()));
        Some(image)
    }
}

impl Frame {
    unsafe fn layout(
        dc: HDC,
        view: View,
        font: Rc<Font>,
        max_width: i32,
        previous_width: i32,
    ) -> Self {
        let before = SelectObject(dc, font.face);
        let u = ((font.height + 3) / 4).max(3);
        let gap = (u + 1) / 2;
        let mid = font.height + 3 * u;
        if view.items.is_empty() {
            let title = &view.reading;
            let w = (measure(dc, title) + 6 * u).min(max_width);
            SelectObject(dc, before);
            return Self {
                translation: None,
                sense: 0,
                view,
                font,
                w,
                h: mid,
                unit: u,
                mid,
                buttons: Vec::new(),
                icon: None,
            };
        }
        let h = 2 * mid + 2 * gap;
        let mut buttons = Vec::with_capacity(7);
        let mut x = u;
        let count = view.items.len().max(1) as i32;
        // Reserve the same five slots for a single Hanzi or a pair. The
        // panel and the digits then stay still as the suggestions change.
        let padding = font.digit + 3 * u / 2 + 2 * u;
        let cell =
            (2 * font.hanzi + font.spacing.max((font.hanzi + 3) / 5) + padding + 1).max(10 * u - 1);
        let base = 5 * cell + 2 * u;
        let slot = if view.english {
            (base - 2 * u) / 3
        } else {
            cell
        };
        let mut widths = [0; crate::engine::PAGE];
        let mut overflow = 0;
        let mut icon = None;
        for (i, (min, word)) in widths.iter_mut().zip(&view.items).enumerate() {
            let width = if let Some(png) = crate::emoji::image(&font.resources, word)
                && let Some(bitmap) = font.icon(dc, png)
            {
                icon = Some((i, bitmap));
                font.height
            } else {
                font.hanzi_width(word).unwrap_or_else(|| measure(dc, word))
            };
            *min = width + if view.english { 2 * u } else { padding };
            overflow += (*min - slot).max(0);
        }
        // A wider word can borrow spare space from another slot without
        // resizing the entire window. Favor steady left-hand positions.
        for min in widths[..view.items.len()].iter_mut().rev() {
            let spare = (slot - *min).max(0);
            let used = spare.min(overflow);
            *min += spare - used;
            overflow -= used;
        }
        for (i, &width) in widths[..view.items.len()].iter().enumerate() {
            let width = width.min((max_width - 2 * u) / count);
            buttons.push((rect(x, mid + gap, x + width, h - gap), Action::Choose(i)));
            x += width;
        }
        // Grow for longer phrases, never shrink in the middle of a word.
        let w = (x + u)
            .max(base)
            .max(previous_width)
            .max(
                measure(dc, &view.reading)
                    + measure(dc, &view.hint)
                    + if view.pages > 1 { 27 * u } else { 12 * u },
            )
            .min(max_width);
        if view.pages > 1 {
            buttons.push((
                rect(w - 23 * u, gap, w - 17 * u, mid - gap),
                Action::Previous,
            ));
            buttons.push((rect(w - 7 * u, gap, w - u, mid - gap), Action::Next));
        }
        SelectObject(dc, before);
        Self {
            translation: None,
            sense: 0,
            view,
            font,
            w,
            h,
            unit: u,
            mid,
            buttons,
            icon,
        }
    }

    fn multi(&self) -> bool {
        self.translation
            .as_ref()
            .is_some_and(|pages| pages.len() > 1)
    }
    fn meaning_control(&self, x: i32, y: i32) -> Option<bool> {
        if !self.multi() || y < 0 || y >= self.mid {
            return None;
        }
        let edge = self.w - x;
        if (self.unit..6 * self.unit).contains(&edge) {
            Some(true)
        } else if (12 * self.unit..17 * self.unit).contains(&edge) {
            Some(false)
        } else {
            None
        }
    }
    fn page_meaning(&mut self, forward: bool) {
        if let Some(pages) = &self.translation
            && pages.len() > 1
        {
            self.sense = (self.sense + if forward { 1 } else { pages.len() - 1 }) % pages.len();
        }
    }
    unsafe fn draw_meaning(&self, dc: HDC, p: Palette) {
        let Some(pages) = &self.translation else {
            return;
        };
        let (w, u, m) = (self.w, self.unit, self.mid);
        let right = if pages.len() > 1 {
            w - 17 * u
        } else {
            w - 2 * u
        };
        let text = &pages[self.sense];
        let align = if self.view.items.is_empty() {
            DT_CENTER
        } else {
            DT_LEFT
        };
        if measure(dc, text) > right - 2 * u {
            label(
                dc,
                &text.replace("   ·   ", " · "),
                rect(2 * u, 0, right, m),
                align,
                p.fg,
            );
        } else {
            label(dc, text, rect(2 * u, 0, right, m), align, p.fg);
        }
        if pages.len() > 1 {
            label(
                dc,
                &format!("{}/{}", self.sense + 1, pages.len()),
                rect(w - 12 * u, 0, w - 6 * u, m),
                DT_CENTER,
                p.sub,
            );
            for (center, d) in [(w - 14 * u - u / 2, -1), (w - 3 * u - u / 2, 1)] {
                let pen = CreatePen(PS_SOLID, (u / 2).max(1), p.accent);
                let old = SelectObject(dc, pen);
                MoveToEx(dc, center - d * u / 2, m / 2 - u, null_mut());
                LineTo(dc, center + d * u / 2, m / 2);
                LineTo(dc, center - d * u / 2, m / 2 + u);
                SelectObject(dc, old);
                DeleteObject(pen);
            }
        }
    }
    unsafe fn draw(&self, dc: HDC, hover: Option<Action>, p: Palette) {
        let (w, h, u, m) = (self.w, self.h, self.unit, self.mid);
        let v = &self.view;
        let prev = SelectObject(dc, self.font.face);
        let oldpen = SelectObject(dc, GetStockObject(NULL_PEN));
        SetBkMode(dc, TRANSPARENT as i32);
        if v.items.is_empty() {
            // Read-only language notices and definitions share a single line.
            // The compositor clips the whole surface once, including its edge.
            fill(dc, rect(0, 0, w, h), p.active, 0);
            if self.translation.is_some() {
                self.draw_meaning(dc, p);
            } else {
                label(dc, &v.reading, rect(0, 0, w, h), DT_CENTER, p.on_active);
            }
            SelectObject(dc, oldpen);
            SelectObject(dc, prev);
            return;
        }
        fill(dc, rect(0, 0, w, h), p.bg, 0);
        fill(dc, rect(2 * u, m, w - 2 * u, m + 1), p.line, 0);
        let hide_paging = self.translation.is_some();
        if hide_paging {
            self.draw_meaning(dc, p);
        } else {
            let bound = if v.english {
                w - 9 * u
            } else if v.pages > 1 {
                w - 24 * u
            } else {
                w - 2 * u
            };
            label(dc, &v.reading, rect(2 * u, 0, bound, m), DT_LEFT, p.fg);
            let caret = (2 * u + measure(dc, &v.reading) + u / 2).min(bound);
            fill(
                dc,
                rect(caret, 3 * u / 2, caret + (u / 3).max(1), m - 3 * u / 2),
                p.accent,
                0,
            );
            if v.english {
                label(dc, "Tab", rect(bound, 0, w - 2 * u, m), DT_RIGHT, p.sub);
            }
            if !v.hint.is_empty() && caret + u < bound {
                label(
                    dc,
                    &v.hint,
                    rect(caret + u / 2, 0, bound, m),
                    DT_LEFT,
                    p.sub,
                )
            }
        }
        if v.pages > 1 && !hide_paging && !v.english {
            label(
                dc,
                &format!("{} / {}", v.page + 1, v.pages),
                rect(w - 17 * u, 0, w - 7 * u, m),
                DT_CENTER,
                p.sub,
            );
        }
        for &(r, action) in &self.buttons {
            if hide_paging && matches!(action, Action::Next | Action::Previous) {
                continue;
            }
            let selected = action == Action::Choose(v.selected);
            let disabled = action == Action::Next && v.page + 1 == v.pages
                || action == Action::Previous && v.page == 0;
            if selected {
                fill(dc, r, p.active, u + 1)
            } else if hover == Some(action) && !disabled {
                fill(dc, r, p.hover, u + 1)
            }
            match action {
                Action::Choose(i) => {
                    if selected {
                        fill(
                            dc,
                            rect(
                                r.left,
                                r.top + 3 * u / 2,
                                r.left + (u * 3 / 4).max(2),
                                r.bottom - 3 * u / 2,
                            ),
                            p.accent,
                            u / 2,
                        );
                    }
                    if v.english {
                        label(
                            dc,
                            &v.items[i],
                            rect(r.left + u, r.top, r.right - u, r.bottom),
                            DT_CENTER,
                            if selected { p.on_active } else { p.fg },
                        );
                        continue;
                    }
                    let right = r.left + 3 * u / 2 + self.font.digit;
                    label(
                        dc,
                        &(i + 1).to_string(),
                        rect(r.left + u / 2, r.top, right, r.bottom),
                        DT_RIGHT,
                        if selected { p.accent } else { p.sub },
                    );
                    if let Some((slot, image)) = &self.icon
                        && *slot == i
                    {
                        let size = self.font.height;
                        GdiAlphaBlend(
                            dc,
                            (right + r.right - size) / 2,
                            (r.top + r.bottom - size) / 2,
                            size,
                            size,
                            image.dc,
                            0,
                            0,
                            size,
                            size,
                            BLENDFUNCTION {
                                BlendOp: AC_SRC_OVER as u8,
                                BlendFlags: 0,
                                SourceConstantAlpha: 255,
                                AlphaFormat: AC_SRC_ALPHA as u8,
                            },
                        );
                    } else {
                        self.font.candidate(
                            dc,
                            &v.items[i],
                            rect(right + u, r.top, r.right - u, r.bottom),
                            if selected { p.on_active } else { p.fg },
                        );
                    }
                }
                _ => {
                    let x = (r.left + r.right) / 2;
                    let d = if action == Action::Next { 1 } else { -1 };
                    let pen = CreatePen(
                        PS_SOLID,
                        (u / 2).max(1),
                        if disabled { mix(p.bg, p.fg, 26) } else { p.sub },
                    );
                    let old = SelectObject(dc, pen);
                    MoveToEx(dc, x - d * u / 2, m / 2 - u, null_mut());
                    LineTo(dc, x + d * u / 2, m / 2);
                    LineTo(dc, x - d * u / 2, m / 2 + u);
                    SelectObject(dc, old);
                    DeleteObject(pen);
                }
            }
        }
        SelectObject(dc, oldpen);
        SelectObject(dc, prev);
    }
}

// A single backing bitmap lives as long as the popup. Allocate spare room
// in chunks so alternating single characters and words doesn't reallocate it.
struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    stock: HGDIOBJ,
    width: i32,
    height: i32,
    pixels: *mut u32,
}
impl Surface {
    unsafe fn new(target: HDC, w: i32, h: i32) -> Option<Self> {
        Self::exact(target, (w + 63) & !63, (h + 7) & !7)
    }
    unsafe fn exact(target: HDC, width: i32, height: i32) -> Option<Self> {
        let dc = CreateCompatibleDC(target);
        if dc.is_null() {
            return None;
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels = null_mut();
        let bitmap = CreateDIBSection(target, &info, DIB_RGB_COLORS, &mut pixels, null_mut(), 0);
        if bitmap.is_null() {
            DeleteDC(dc);
            return None;
        }
        let stock = SelectObject(dc, bitmap);
        Some(Self {
            dc,
            bitmap,
            stock,
            width,
            height,
            pixels: pixels.cast(),
        })
    }
    // GDI writes RGB. Supply opaque alpha, with premultiplied antialiased
    // corners for the compositor. Only touch the visible portion of the DIB.
    unsafe fn finish(&mut self, f: &Frame) {
        GdiFlush();
        let stride = self.width as usize;
        let (w, h) = (f.w as usize, f.h as usize);
        let pixels = std::slice::from_raw_parts_mut(self.pixels, stride * h);
        for row in pixels.chunks_exact_mut(stride) {
            for pixel in &mut row[..w] {
                *pixel |= 0xff000000;
            }
        }
        // Only coverage changes at the edge. A notice has a full semicircle
        // at either end, including at scales where its height is odd.
        let limit = w.min(h) as f32 / 2.;
        let radius = if f.view.items.is_empty() {
            limit
        } else {
            limit.min((f.unit * 2) as f32)
        };
        for y in 0..radius as usize {
            let dy = radius - y as f32 - 0.5;
            for x in 0..radius as usize {
                let dx = radius - x as f32 - 0.5;
                let coverage = (radius + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0., 1.);
                if coverage == 1. {
                    break;
                }
                let a = (coverage * 255.) as u32;
                for offset in [y * stride, (h - 1 - y) * stride] {
                    for i in [offset + x, offset + w - 1 - x] {
                        let p = pixels[i];
                        let component = |s: u32| ((((p >> s) & 255) * a + 127) / 255) << s;
                        pixels[i] = (a << 24) | component(16) | component(8) | component(0);
                    }
                }
            }
        }
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.stock);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

struct Data {
    button: crate::mode_button::ModeButton,
    suggestion: Cell<Option<(Instant, bool)>>,
    reveal: Box<dyn Fn()>,
    notice: Cell<Option<(Instant, bool)>>,
    opacity: Cell<u8>,
    prefs: Cell<Preferences>,
    timeout: Box<dyn Fn()>,
    frame: RefCell<Option<Frame>>,
    surface: RefCell<Option<Surface>>,
    colors: Cell<Option<Palette>>,
    bounds: Cell<Option<(i32, i32, i32, i32)>>,
    font_stale: Cell<bool>,
    dirty: Cell<bool>,
    scheduled: Cell<bool>,
    visible: Cell<bool>,
    layered: Cell<bool>,
    hover: Cell<Option<Action>>,
    hover_deadline: Cell<Option<Instant>>,
    translate: Box<dyn Fn(usize) -> Option<Vec<String>>>,
    dispatch: Box<dyn Fn(Action)>,
}
impl Data {
    unsafe fn cancel_hover(&self, hwnd: HWND) {
        if self.hover_deadline.take().is_some() && !hwnd.is_null() {
            KillTimer(hwnd, HOVER_TIMER);
        }
        self.hover.set(None);
        if let Some(f) = self.frame.borrow_mut().as_mut() {
            f.translation = None;
            f.sense = 0;
        }
    }
    unsafe fn hover_at(&self, hwnd: HWND, hit: Option<Action>) {
        if self.hover.get() == hit {
            return;
        }
        let old = self.translation_slot();
        self.hover.set(hit);
        if old == self.translation_slot() {
            self.repaint(hwnd);
            return;
        }
        self.cancel_hover(hwnd);
        self.hover.set(hit);
        self.arm_translation(hwnd, 0);
        self.repaint(hwnd);
    }
    fn translation_slot(&self) -> Option<usize> {
        self.bounds.get()?;
        let frame = self.frame.borrow();
        let view = &frame.as_ref()?.view;
        let slot = match self.hover.get() {
            Some(Action::Choose(i)) => i,
            None if self.prefs.get().translate_on_pause => view.selected,
            _ => return None,
        };
        (slot < view.items.len()).then_some(slot)
    }
    unsafe fn arm_translation(&self, hwnd: HWND, elapsed_ms: u32) {
        let delay = self.prefs.get().hover_ms;
        if delay == 0 || self.translation_slot().is_none() {
            if self.hover_deadline.take().is_some() {
                KillTimer(hwnd, HOVER_TIMER);
            }
            return;
        }
        // While typing, move the deadline in memory. Only an earlier deadline
        // needs a new system timer. A queued tick rechecks the current view.
        let delay = delay.saturating_sub(elapsed_ms).max(1);
        let end = Instant::now() + Duration::from_millis(delay.into());
        if self
            .hover_deadline
            .replace(Some(end))
            .is_none_or(|old| old > end)
            && SetTimer(hwnd, HOVER_TIMER, delay, None) == 0
        {
            self.hover_deadline.set(None);
        }
    }
    unsafe fn prepare(&self, target: HDC) {
        if !self.dirty.replace(false) {
            return;
        }
        let colors = self.colors.get().unwrap_or_else(|| {
            let prefs = self.prefs.get();
            let dark = match prefs.theme {
                1 => false,
                2 => true,
                _ => dark_mode(),
            };
            let colors = Palette::system(dark, prefs.accent);
            self.colors.set(Some(colors));
            colors
        });
        let frame = self.frame.borrow();
        let Some(f) = frame.as_ref() else { return };
        let mut buffer = self.surface.borrow_mut();
        if buffer
            .as_ref()
            .is_none_or(|s| s.width < f.w || s.height < f.h)
        {
            *buffer = Surface::new(target, f.w, f.h);
        }
        if let Some(s) = buffer.as_mut() {
            f.draw(s.dc, self.hover.get(), colors);
            if self.layered.get() {
                s.finish(f);
            }
        }
    }
    unsafe fn present(&self, wnd: HWND) {
        self.scheduled.set(false);
        let Some((x, y, w, h)) = self.bounds.get() else {
            if self.visible.replace(false) {
                ShowWindow(wnd, SW_HIDE);
            }
            return;
        };
        let dc = GetDC(wnd);
        self.prepare(dc);
        ReleaseDC(wnd, dc);
        if self.layered.get() {
            let src = self.surface.borrow().as_ref().map(|s| s.dc);
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: self.opacity.get(),
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            // Present size, position and all pixels as one operation. Never
            // expose the old frame stretched over a newly-sized window.
            if let Some(src) = src
                && UpdateLayeredWindow(
                    wnd,
                    null_mut(),
                    &POINT { x, y },
                    &SIZE { cx: w, cy: h },
                    src,
                    &POINT::default(),
                    0,
                    &blend,
                    ULW_ALPHA,
                ) != 0
            {
                if !self.visible.replace(true) {
                    ShowWindow(wnd, SW_SHOWNOACTIVATE);
                }
                return;
            }
            // Some display drivers do not support a layered window.
            self.layered.set(false);
            let style = GetWindowLongW(wnd, GWL_EXSTYLE);
            SetWindowLongW(wnd, GWL_EXSTYLE, style & !(WS_EX_LAYERED as i32));
        }
        self.visible.set(true);
        SetWindowPos(
            wnd,
            HWND_TOPMOST,
            x,
            y,
            w,
            h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        InvalidateRect(wnd, null(), 0);
        UpdateWindow(wnd);
    }
    unsafe fn repaint(&self, wnd: HWND) {
        self.dirty.set(true);
        if !self.scheduled.replace(true) && PostMessageW(wnd, REPAINT, 0, 0) == 0 {
            self.present(wnd);
        }
    }
}
const MODE_CHANGED: u32 = WM_APP + 12;
const REPAINT: u32 = WM_APP + 1;
const ENGLISH_TIMER: usize = 1;
const NOTICE_TIMER: usize = 2;
const SUGGEST_TIMER: usize = 3;
const HOVER_TIMER: usize = 4;
pub struct Popup {
    wnd: HWND,
    data: Rc<Data>,
    class: Vec<u16>,
}

impl Popup {
    pub fn new(
        translate: impl Fn(usize) -> Option<Vec<String>> + 'static,
        dispatch: impl Fn(Action) + 'static,
        timeout: impl Fn() + 'static,
        reveal: impl Fn() + 'static,
    ) -> Self {
        unsafe {
            let data = Rc::new(Data {
                button: Default::default(),
                suggestion: Cell::new(None),
                reveal: Box::new(reveal),
                notice: Cell::new(None),
                opacity: Cell::new(255),
                prefs: Cell::new(Preferences::load()),
                timeout: Box::new(timeout),
                frame: RefCell::new(None),
                surface: RefCell::new(None),
                colors: Cell::new(None),
                bounds: Cell::new(None),
                font_stale: Cell::new(true),
                dirty: Cell::new(true),
                scheduled: Cell::new(false),
                visible: Cell::new(false),
                layered: Cell::new(true),
                hover: Cell::new(None),
                hover_deadline: Cell::new(None),
                translate: Box::new(translate),
                dispatch: Box::new(dispatch),
            });
            let class: Vec<_> = format!("{}{:p}\0", refresh::CLASS, Rc::as_ptr(&data))
                .encode_utf16()
                .collect();
            let wc = WNDCLASSW {
                hInstance: module(),
                lpfnWndProc: Some(window_proc),
                lpszClassName: class.as_ptr(),
                style: 0,
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                ..Default::default()
            };
            RegisterClassW(&wc);
            let wnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_LAYERED,
                class.as_ptr(),
                w!("Rustype 拼音"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                wc.hInstance,
                null(),
            );
            if !wnd.is_null() {
                SetWindowLongPtrW(wnd, GWLP_USERDATA, Rc::as_ptr(&data) as _);
                DwmSetWindowAttribute(
                    wnd,
                    DWMWA_TRANSITIONS_FORCEDISABLED as u32,
                    (&1i32 as *const i32).cast(),
                    4,
                );
                DwmSetWindowAttribute(
                    wnd,
                    DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                    (&DWMWCP_ROUND as *const i32).cast(),
                    4,
                );
            }
            Self { wnd, data, class }
        }
    }
    pub fn preferences(&self) -> Preferences {
        self.data.prefs.get()
    }
    pub fn bind(&self, toggle: impl Fn() + 'static) {
        self.data
            .button
            .bind(toggle, self.preferences().mode_button);
    }
    pub fn set_language(&self, english: bool) {
        if !self.wnd.is_null() {
            unsafe {
                PostMessageW(self.wnd, MODE_CHANGED, english as usize, 0);
            }
        }
    }
    fn cancel_notice(&self) {
        if self.data.notice.take().is_some() && !self.wnd.is_null() {
            self.data.opacity.set(255);
            unsafe {
                KillTimer(self.wnd, NOTICE_TIMER);
            }
        }
    }
    pub fn language(&self, english: bool, anchor: RECT) {
        self.cancel_suggestion();
        if !self.preferences().switch_popup || self.wnd.is_null() {
            return;
        }
        self.cancel_notice();
        let mut view = mode_view(english);
        if english {
            let extra = self
                .preferences()
                .packs
                .iter()
                .map(|p| p.name)
                .take(2)
                .collect::<Vec<_>>();
            if let Some(name) = extra.first() {
                view.reading = if extra.len() == 1 {
                    format!("English + {name}")
                } else {
                    "ABC".into()
                };
            }
        }
        self.present_view(view, anchor, 0, Placement::Language, None);
        unsafe {
            let mut motion = 0i32;
            SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                (&mut motion as *mut i32).cast(),
                0,
            );
            let fade = motion != 0 && self.data.layered.get();
            self.data.notice.set(Some((
                Instant::now() + Duration::from_millis(if fade { 740 } else { 650 }),
                fade,
            )));
            if SetTimer(self.wnd, NOTICE_TIMER, 650, None) == 0 {
                self.hide();
            }
        }
    }
    pub fn timer(&self, millis: u32) {
        if self.wnd.is_null() {
            return;
        }
        unsafe {
            if millis == 0 {
                KillTimer(self.wnd, ENGLISH_TIMER);
            } else {
                SetTimer(self.wnd, ENGLISH_TIMER, millis, None);
            }
        }
    }
    fn cancel_suggestion(&self) {
        if self.data.suggestion.take().is_some() && !self.wnd.is_null() {
            unsafe {
                KillTimer(self.wnd, SUGGEST_TIMER);
            }
        }
    }
    pub fn defer_suggestion(&self, delay_ms: u32, definition: bool) {
        if self.wnd.is_null() {
            return;
        }
        let end = Instant::now() + Duration::from_millis(delay_ms.into());
        let previous = self.data.suggestion.replace(Some((end, definition)));
        if previous.is_none_or(|(_, was_definition)| was_definition != definition) {
            self.clear_frame();
            if unsafe { SetTimer(self.wnd, SUGGEST_TIMER, delay_ms, None) } == 0 {
                self.data.suggestion.set(None);
            }
        }
    }
    pub fn hide(&self) {
        self.cancel_suggestion();
        self.cancel_notice();
        unsafe {
            self.data.cancel_hover(self.wnd);
            self.data.bounds.set(None);
            if !self.wnd.is_null() && self.data.visible.replace(false) {
                ShowWindow(self.wnd, SW_HIDE);
            }
        }
    }
    pub fn finish_word(&self) {
        self.cancel_suggestion();
        self.clear_frame();
    }
    fn clear_frame(&self) {
        self.cancel_notice();
        unsafe { self.data.cancel_hover(self.wnd) }
        if self.data.bounds.take().is_some() && !self.wnd.is_null() {
            unsafe {
                self.data.repaint(self.wnd);
            }
        }
    }
    pub fn show(&self, view: View, anchor: RECT) {
        self.cancel_suggestion();
        self.cancel_notice();
        if view.items.is_empty() {
            self.hide();
            return;
        }
        self.present_view(view, anchor, 0, Placement::Input, None);
    }
    pub fn reveal(&self, view: View, anchor: RECT) {
        self.present_view(
            view,
            anchor,
            self.preferences().suggestion_delay_ms,
            Placement::Input,
            None,
        );
    }
    pub fn definition(&self, pages: Vec<String>, anchor: RECT) {
        if pages.is_empty() {
            self.hide();
            return;
        }
        self.present_view(mode_view(true), anchor, 0, Placement::Input, Some(pages));
    }
    fn present_view(
        &self,
        view: View,
        anchor: RECT,
        elapsed_ms: u32,
        placement: Placement,
        definitions: Option<Vec<String>>,
    ) {
        if self.wnd.is_null() {
            return;
        }
        unsafe {
            let monitor = MonitorFromRect(&anchor, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(monitor, &mut info) == 0 {
                return;
            }
            let area = info.rcWork;
            let mut dpi = 96;
            GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut 96);
            let dc = GetDC(self.wnd);
            let old = self.data.bounds.get();
            let stale = self.data.font_stale.replace(false);
            let cached = self.data.frame.borrow().as_ref().map(|f| f.font.clone());
            let font = cached
                .filter(|f| !stale && f.dpi == dpi)
                .unwrap_or_else(|| Font::new(dc, dpi, self.preferences()));
            let mut frame = Frame::layout(
                dc,
                view,
                font,
                area.right - area.left,
                old.map_or(0, |b| b.2),
            );
            if let Some(pages) = definitions {
                // Measure the widest entry once. Browsing must not shift the arrows.
                let old = SelectObject(dc, frame.font.face);
                let width = pages.iter().map(|s| measure(dc, s)).max().unwrap_or(0);
                SelectObject(dc, old);
                let padding = if pages.len() > 1 { 21 } else { 6 };
                frame.w = (width + padding * frame.unit).min(area.right - area.left);
                frame.translation = Some(pages);
            }
            let (w, h, gap) = (frame.w, frame.h, frame.unit);
            let (x, y) = popup_origin(area, anchor, w, h, gap, placement);
            self.data.hover.set(None);
            self.data.frame.replace(Some(frame));
            ReleaseDC(self.wnd, dc);
            self.data.bounds.set(Some((x, y, w, h)));
            self.data.arm_translation(self.wnd, elapsed_ms);
            // One pending presentation for the latest view, including the
            // first frame. A burst of keys never draws intermediate states.
            self.data.repaint(self.wnd);
        }
    }
}

impl Drop for Popup {
    fn drop(&mut self) {
        unsafe {
            if !self.wnd.is_null() {
                SetWindowLongPtrW(self.wnd, GWLP_USERDATA, 0);
                DestroyWindow(self.wnd);
            }
            UnregisterClassW(self.class.as_ptr(), module());
        }
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let raw = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Data;
    if raw.is_null() {
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    // A click can cause TSF to deactivate us synchronously.
    Rc::increment_strong_count(raw);
    let data = Rc::from_raw(raw);
    match msg {
        MODE_CHANGED => {
            data.button.update(wp == 1);
            0
        }
        WM_TIMER if wp == HOVER_TIMER => {
            KillTimer(hwnd, HOVER_TIMER);
            if let Some(end) = data.hover_deadline.take() {
                let left = end.saturating_duration_since(Instant::now());
                if !left.is_zero() {
                    if SetTimer(hwnd, HOVER_TIMER, 1 + left.as_millis() as u32, None) != 0 {
                        data.hover_deadline.set(Some(end));
                    }
                    return 0;
                }
                if let Some(i) = data.translation_slot()
                    && let Some(text) = (data.translate)(i)
                    && data.translation_slot() == Some(i)
                    && data.hover_deadline.get().is_none()
                {
                    if let Some(f) = data.frame.borrow_mut().as_mut() {
                        f.sense = 0;
                        f.translation = Some(text)
                    }
                    data.repaint(hwnd);
                }
            }
            0
        }
        WM_TIMER if wp == SUGGEST_TIMER => {
            KillTimer(hwnd, SUGGEST_TIMER);
            if let Some((end, definition)) = data.suggestion.take() {
                let left = end.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    (data.reveal)();
                } else if SetTimer(hwnd, SUGGEST_TIMER, 1 + left.as_millis() as u32, None) != 0 {
                    data.suggestion.set(Some((end, definition)));
                }
            }
            0
        }
        WM_TIMER if wp == NOTICE_TIMER => {
            KillTimer(hwnd, NOTICE_TIMER);
            if let Some((end, fade)) = data.notice.get() {
                let remaining = end.saturating_duration_since(Instant::now()).as_millis();
                if remaining == 0 || !fade {
                    data.notice.set(None);
                    data.opacity.set(255);
                    data.bounds.set(None);
                    data.repaint(hwnd);
                } else if remaining > 90 {
                    SetTimer(hwnd, NOTICE_TIMER, (remaining - 90) as u32, None);
                } else {
                    // Reuse the same pixels for the short exit. Word changes
                    // cancel this timer and always render at full opacity.
                    data.opacity.set((remaining * 255 / 90) as u8);
                    data.present(hwnd);
                    SetTimer(hwnd, NOTICE_TIMER, 16, None);
                }
            }
            0
        }
        WM_TIMER if wp == ENGLISH_TIMER => {
            KillTimer(hwnd, ENGLISH_TIMER);
            (data.timeout)();
            0
        }
        WM_NCHITTEST
            if data
                .frame
                .borrow()
                .as_ref()
                .is_some_and(|f| f.view.items.is_empty() && !f.multi()) =>
        {
            HTTRANSPARENT as isize
        }
        WM_MOUSEACTIVATE => MA_NOACTIVATE as isize,
        WM_ERASEBKGND => 1,
        REPAINT => {
            data.present(hwnd);
            0
        }
        WM_PAINT if data.layered.get() => {
            ValidateRect(hwnd, null());
            0
        }
        WM_PAINT | WM_PRINTCLIENT => {
            let mut ps = PAINTSTRUCT::default();
            let target = if msg == WM_PAINT {
                BeginPaint(hwnd, &mut ps)
            } else {
                wp as HDC
            };
            data.prepare(target);
            if let Some(f) = data.frame.borrow().as_ref() {
                if let Some(s) = data.surface.borrow().as_ref() {
                    BitBlt(target, 0, 0, f.w, f.h, s.dc, 0, 0, SRCCOPY);
                } else if let Some(colors) = data.colors.get() {
                    f.draw(target, data.hover.get(), colors);
                }
            }
            if msg == WM_PAINT {
                EndPaint(hwnd, &ps);
            }
            0
        }
        WM_MOUSEMOVE | WM_LBUTTONDOWN | 0x02a3 => {
            let (x, y) = (lp as i16 as i32, (lp >> 16) as i16 as i32);
            // A translated header owns its arrows. Never send those clicks
            // to the editor or the underlying candidate page controls.
            if msg != 0x02a3 {
                let header = data
                    .frame
                    .borrow()
                    .as_ref()
                    .is_some_and(|f| f.translation.is_some() && y <= f.mid + (f.unit + 1) / 2);
                if header {
                    if msg == WM_LBUTTONDOWN && data.bounds.get().is_some() && !data.scheduled.get()
                    {
                        let changed = {
                            let mut frame = data.frame.borrow_mut();
                            if let Some(f) = frame.as_mut()
                                && let Some(next) = f.meaning_control(x, y)
                            {
                                f.page_meaning(next);
                                true
                            } else {
                                false
                            }
                        };
                        if changed {
                            data.repaint(hwnd);
                        }
                    }
                    return 0;
                }
            }
            let hit = if msg == 0x02a3 {
                None
            } else {
                data.frame.borrow().as_ref().and_then(|f| {
                    f.buttons
                        .iter()
                        .find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
                        .map(|b| b.1)
                })
            };
            if msg == WM_LBUTTONDOWN {
                if let Some(action) = hit
                    && data.bounds.get().is_some()
                    && !data.scheduled.get()
                {
                    (data.dispatch)(action)
                }
            } else if data.hover.get() != hit {
                TrackMouseEvent(&mut TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                });
                data.hover_at(hwnd, hit);
            }
            0
        }
        WM_THEMECHANGED
        | WM_SETTINGCHANGE
        | refresh::CHANGED
        | WM_SYSCOLORCHANGE
        | WM_DWMCOLORIZATIONCOLORCHANGED
        | WM_FONTCHANGE
        | WM_DPICHANGED => {
            if matches!(msg, WM_SETTINGCHANGE | refresh::CHANGED) {
                let prefs = Preferences::load();
                let old = data.prefs.replace(prefs);
                let changed = old.hover_ms != prefs.hover_ms
                    || old.translate_on_pause != prefs.translate_on_pause;
                if changed {
                    data.cancel_hover(hwnd);
                    data.arm_translation(hwnd, 0);
                    if data.notice.get().is_none()
                        && data
                            .frame
                            .borrow()
                            .as_ref()
                            .is_some_and(|f| f.view.items.is_empty())
                    {
                        data.bounds.set(None);
                    }
                }
                if let Some((end, definition)) = data.suggestion.get() {
                    let delay = |p: Preferences| {
                        if definition {
                            p.pause_ms()
                        } else {
                            p.suggestion_delay_ms
                        }
                    };
                    if definition && prefs.pause_ms() == 0 {
                        data.suggestion.set(None);
                        KillTimer(hwnd, SUGGEST_TIMER);
                    } else if delay(old) != delay(prefs) {
                        let last = end - Duration::from_millis(delay(old).into());
                        data.suggestion.set(Some((
                            last + Duration::from_millis(delay(prefs).into()),
                            definition,
                        )));
                        PostMessageW(hwnd, WM_TIMER, SUGGEST_TIMER, 0);
                    }
                }
                data.button.apply(data.prefs.get().mode_button);
            }
            if matches!(
                msg,
                WM_SETTINGCHANGE | refresh::CHANGED | WM_DWMCOLORIZATIONCOLORCHANGED | WM_SYSCOLORCHANGE
            ) {
                data.button.refresh();
            }
            data.colors.set(None);
            data.font_stale.set(true);
            data.repaint(hwnd);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn mode_view(english: bool) -> View {
    View {
        reading: if english { "English" } else { "中文" }.into(),
        hint: String::new(),
        items: Vec::new(),
        selected: 0,
        page: 0,
        pages: 1,
        english,
    }
}

#[cfg(test)]
mod preview;
