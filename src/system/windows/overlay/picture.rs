//! A imagem do contador que vai para dentro do jogo, com a mesma cara da janela que fica por cima.
use super::{
    protocol::{MAX_HEIGHT, MAX_WIDTH},
    wide,
};
use crate::system::overlay::Line;
use std::ptr;
use windows_sys::Win32::{
    Foundation::SIZE,
    Graphics::Gdi::{
        ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CLIP_DEFAULT_PRECIS, CreateCompatibleDC,
        CreateDIBSection, CreateFontW, DEFAULT_CHARSET, DIB_RGB_COLORS, DeleteDC, DeleteObject, FW_BOLD, FW_NORMAL,
        GdiFlush, GetTextExtentPoint32W, HDC, HGDIOBJ, OUT_DEFAULT_PRECIS, SelectObject, SetBkMode, SetTextColor,
        TRANSPARENT, TextOutW,
    },
};

/// Em unidades de 1080p, iguais às de `ui/view/counter.rs`.
const SIDE: f32 = 18.;
const TOP: f32 = 16.;
const LINE: f32 = 36.;
const TEXT: f32 = 23.;
const RADIUS: f32 = 10.;
const SHADE: f32 = 0.62;

/// Vermelho, verde e azul, do menor para o maior byte, como o GDI pede.
const LABEL: u32 = 0xb8b8b8;
const VALUE: u32 = 0xffffff;
const HOT: u32 = 0x7f7bff;

#[derive(Default)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    /// Vermelho, verde, azul e opacidade, com as cores já multiplicadas por ela.
    pub pixels: Vec<u32>,
}

/// `None` quando não há o que mostrar ou não cabe.
pub fn draw(lines: &[Line], width: f32, factor: f32) -> Option<Picture> {
    let size = |units: f32| (units * factor).round() as i32;
    let (wide, tall) = (size(width), size(TOP * 2. + LINE * lines.len() as f32));
    if lines.is_empty() || wide as usize > MAX_WIDTH || tall as usize > MAX_HEIGHT {
        return None;
    }
    let canvas = Canvas::new(wide, tall)?;
    let (plain, bold) = (Font::new(size(TEXT), FW_NORMAL), Font::new(size(TEXT), FW_BOLD));
    for (index, line) in lines.iter().enumerate() {
        let middle = size(TOP + LINE * (index as f32 + 0.5));
        canvas.text(&line.label, &plain, LABEL, middle, |_| size(SIDE));
        let color = if line.hot { HOT } else { VALUE };
        canvas.text(&line.value, &bold, color, middle, |length| wide - size(SIDE) - length);
    }
    let radius = RADIUS * factor;
    let pixels = canvas.pixels().iter().enumerate().map(|(index, pixel)| {
        let (x, y) = (index as i32 % wide, index as i32 / wide);
        let [blue, green, red, _] = pixel.to_le_bytes();
        // As letras saem sobre preto: a cor já vem multiplicada, e o brilho diz quanto da letra há ali.
        let ink = f32::from(red.max(green).max(blue)) / 255.;
        let inside = corner(x, y, wide, tall, radius);
        let part = |value: u8| (f32::from(value) * inside).round() as u32;
        let shade = ((SHADE + (1. - SHADE) * ink) * inside * 255.).round() as u32;
        part(red) | part(green) << 8 | part(blue) << 16 | shade << 24
    });
    Some(Picture { width: wide as u32, height: tall as u32, pixels: pixels.collect() })
}

/// De 0 a 1, quanto deste ponto está dentro dos cantos arredondados.
fn corner(x: i32, y: i32, width: i32, height: i32, radius: f32) -> f32 {
    let out = |at: i32, length: i32| {
        let at = at as f32 + 0.5;
        (radius - at).max(at - (length as f32 - radius)).max(0.)
    };
    (radius - out(x, width).hypot(out(y, height)) + 0.5).clamp(0., 1.)
}

struct Font(HGDIOBJ);

impl Font {
    fn new(size: i32, weight: u32) -> Self {
        let (charset, output) = (u32::from(DEFAULT_CHARSET), u32::from(OUT_DEFAULT_PRECIS));
        let (clip, quality) = (u32::from(CLIP_DEFAULT_PRECIS), u32::from(ANTIALIASED_QUALITY));
        let name = wide("Segoe UI");
        let weight = weight as i32;
        Self(unsafe { CreateFontW(-size, 0, 0, 0, weight, 0, 0, 0, charset, output, clip, quality, 0, name.as_ptr()) })
    }
}

impl Drop for Font {
    fn drop(&mut self) {
        unsafe { DeleteObject(self.0) };
    }
}

/// Um desenho na memória, que começa todo preto.
struct Canvas {
    context: HDC,
    bitmap: HGDIOBJ,
    before: HGDIOBJ,
    pixels: *const u32,
    count: usize,
}

impl Canvas {
    fn new(width: i32, height: i32) -> Option<Self> {
        let mut info: BITMAPINFO = unsafe { std::mem::zeroed() };
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            // Negativa: a primeira linha é a de cima.
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..info.bmiHeader
        };
        let mut pixels = ptr::null_mut();
        unsafe {
            let context = CreateCompatibleDC(ptr::null_mut());
            let bitmap = CreateDIBSection(context, &info, DIB_RGB_COLORS, &mut pixels, ptr::null_mut(), 0);
            if bitmap.is_null() || pixels.is_null() {
                DeleteDC(context);
                return None;
            }
            let before = SelectObject(context, bitmap);
            SetBkMode(context, TRANSPARENT as i32);
            Some(Self { context, bitmap, before, pixels: pixels.cast(), count: (width * height) as usize })
        }
    }

    /// `place` recebe o comprimento do texto e diz onde ele começa.
    fn text(&self, text: &str, font: &Font, color: u32, middle: i32, place: impl Fn(i32) -> i32) {
        let text: Vec<u16> = text.encode_utf16().collect();
        let count = text.len() as i32;
        let mut size = SIZE { cx: 0, cy: 0 };
        unsafe {
            let before = SelectObject(self.context, font.0);
            GetTextExtentPoint32W(self.context, text.as_ptr(), count, &mut size);
            SetTextColor(self.context, color);
            TextOutW(self.context, place(size.cx), middle - size.cy / 2, text.as_ptr(), count);
            SelectObject(self.context, before);
        }
    }

    fn pixels(&self) -> &[u32] {
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts(self.pixels, self.count)
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.context, self.before);
            DeleteObject(self.bitmap);
            DeleteDC(self.context);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desenha_letras_sobre_um_fundo_arredondado() {
        let line = |hot| Line { label: "Placa".into(), value: "90 °C".into(), hot };
        let picture = draw(&[line(false), line(true)], 300., 1.).unwrap();
        assert_eq!((picture.width, picture.height, picture.pixels.len()), (300, 104, 300 * 104));
        let opacity = |x: usize, y: usize| picture.pixels[y * 300 + x] >> 24;
        assert!(opacity(0, 0) < 10 && opacity(150, 2) == 158, "{} {}", opacity(0, 0), opacity(150, 2));
        assert!(picture.pixels.iter().any(|pixel| pixel >> 24 > 250), "as letras são opacas");
        assert!(draw(&[], 300., 1.).is_none() && draw(&[line(true)], 9000., 1.).is_none());
    }
}
