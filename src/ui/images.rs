//! Imagens decodificadas fora da thread da interface, com limite de memória.
use crate::ui::{Msg, logo};
use async_channel::Sender;
use gpui::{RenderImage, Rgba, Window};
use image::{Frame, RgbaImage, imageops::FilterType};
use infinity::model::ArtKind;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};

const WORKERS: usize = 3;

pub struct Decoded {
    pub pixels: RgbaImage,
    pub accent: Option<Rgba>,
}

/// Tamanho em que a imagem fica na memória.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Size {
    Cover,
    Square,
    Hero,
    Logo,
    /// Logo no lugar do título, ajustado para aparecer no fundo do tema.
    Title {
        light_theme: bool,
    },
    /// Fundo reduzido, para quadros largos.
    Tile,
    /// Ícone de conquista.
    Icon,
}

impl From<ArtKind> for Size {
    fn from(kind: ArtKind) -> Self {
        match kind {
            ArtKind::Cover => Size::Cover,
            ArtKind::Square => Size::Square,
            ArtKind::Hero => Size::Hero,
            ArtKind::Logo => Size::Logo,
        }
    }
}

struct Entry {
    /// `None` enquanto carrega ou se o arquivo não abriu.
    image: Option<Arc<RenderImage>>,
    accent: Option<Rgba>,
    used: u64,
}

pub struct Images {
    entries: HashMap<(PathBuf, Size), Entry>,
    jobs: Sender<(PathBuf, Size)>,
    frame: u64,
}

fn capacity(kind: Size) -> usize {
    match kind {
        Size::Cover | Size::Square => 90,
        Size::Hero => 5,
        Size::Logo | Size::Title { .. } => 20,
        Size::Tile => 40,
        Size::Icon => 60,
    }
}

impl Images {
    pub fn new(tx: Sender<Msg>) -> Self {
        let (jobs, queue) = async_channel::unbounded::<(PathBuf, Size)>();
        for _ in 0..WORKERS {
            let (queue, tx) = (queue.clone(), tx.clone());
            std::thread::spawn(move || {
                while let Ok((path, kind)) = queue.recv_blocking() {
                    let decoded = decode(&path, kind);
                    if tx.send_blocking(Msg::Decoded(path, kind, decoded)).is_err() {
                        return;
                    }
                }
            });
        }
        Self { entries: HashMap::new(), jobs, frame: 0 }
    }

    pub fn next_frame(&mut self) {
        self.frame += 1;
    }

    /// Devolve a imagem se já estiver pronta; senão, pede para carregar.
    pub fn get(&mut self, path: &Path, size: impl Into<Size>) -> Option<Arc<RenderImage>> {
        let key = (path.to_path_buf(), size.into());
        if let Some(entry) = self.entries.get_mut(&key) {
            entry.used = self.frame;
            return entry.image.clone();
        }
        self.entries.insert(key.clone(), Entry { image: None, accent: None, used: self.frame });
        _ = self.jobs.try_send(key);
        None
    }

    pub fn accent(&self, path: &Path) -> Option<Rgba> {
        self.entries.get(&(path.to_path_buf(), Size::Cover))?.accent
    }

    pub fn loaded(&mut self, path: PathBuf, size: Size, decoded: Option<Decoded>, window: &mut Window) {
        let Some(entry) = self.entries.get_mut(&(path, size)) else { return };
        let Some(decoded) = decoded else { return };
        entry.accent = decoded.accent;
        entry.image = Some(Arc::new(RenderImage::new(vec![Frame::new(decoded.pixels)])));
        let mut same: Vec<(u64, PathBuf)> = self
            .entries
            .iter()
            .filter(|((_, kind), entry)| *kind == size && entry.image.is_some() && entry.used + 1 < self.frame)
            .map(|((path, _), entry)| (entry.used, path.clone()))
            .collect();
        let total = self.entries.iter().filter(|((_, kind), entry)| *kind == size && entry.image.is_some()).count();
        same.sort();
        for (_, path) in same.into_iter().take(total.saturating_sub(capacity(size))) {
            if let Some(image) = self.entries.remove(&(path, size)).and_then(|entry| entry.image) {
                _ = window.drop_image(image);
            }
        }
    }
}

fn decode(path: &Path, kind: Size) -> Option<Decoded> {
    // Pelo conteúdo, não pela extensão: capas escolhidas à mão podem mentir.
    let image = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?.decode().ok()?;
    let (width, height) = match kind {
        Size::Cover => (400, 600),
        Size::Square => (400, 400),
        Size::Hero => (1920, 1080),
        Size::Logo | Size::Title { .. } => (640, 320),
        Size::Tile => (720, 405),
        Size::Icon => (128, 128),
    };
    let image = if matches!(kind, Size::Logo | Size::Title { .. }) { trim(image) } else { image };
    let image = if image.width() > width || image.height() > height {
        image.resize(width, height, FilterType::Triangle)
    } else {
        image
    };
    let mut pixels = image.into_rgba8();
    let accent = (kind == Size::Cover).then(|| accent(&pixels)).flatten();
    if let Size::Title { light_theme } = kind {
        logo::adapt(&mut pixels, light_theme);
    }
    // O GPUI espera BGRA.
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Some(Decoded { pixels, accent })
}

/// Tira a borda transparente, para o logo alinhar com o texto.
fn trim(image: image::DynamicImage) -> image::DynamicImage {
    let pixels = image.to_rgba8();
    let visible = pixels.enumerate_pixels().filter(|(_, _, pixel)| pixel.0[3] > 12);
    let bounds = visible.fold(None, |bounds: Option<(u32, u32, u32, u32)>, (x, y, _)| {
        let (left, top, right, bottom) = bounds.unwrap_or((x, y, x, y));
        Some((left.min(x), top.min(y), right.max(x), bottom.max(y)))
    });
    match bounds {
        Some((left, top, right, bottom)) => image.crop_imm(left, top, right - left + 1, bottom - top + 1),
        None => image,
    }
}

/// Cor viva dominante da capa, clara o bastante para destacar no fundo escuro.
fn accent(pixels: &RgbaImage) -> Option<Rgba> {
    const BUCKETS: usize = 12;
    let mut buckets = [[0f32; 4]; BUCKETS];
    for pixel in pixels.pixels().step_by(23) {
        let [r, g, b] = [0, 1, 2].map(|i| pixel.0[i] as f32 / 255.);
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        let delta = max - min;
        if delta < 0.15 || max < 0.2 {
            continue;
        }
        let hue = if max == r {
            ((g - b) / delta).rem_euclid(6.)
        } else if max == g {
            (b - r) / delta + 2.
        } else {
            (r - g) / delta + 4.
        };
        let bucket = &mut buckets[(hue * 2.) as usize % BUCKETS];
        let weight = delta * delta;
        for (sum, value) in bucket.iter_mut().zip([r, g, b, 1.]) {
            *sum += value * weight;
        }
    }
    let best = buckets.into_iter().max_by(|a, b| a[3].total_cmp(&b[3]))?;
    if best[3] < 0.5 {
        return None;
    }
    let [r, g, b] = [0, 1, 2].map(|i| best[i] / best[3]);
    let boost = (0.92 / r.max(g).max(b)).max(1.);
    let floor = 0.22;
    let lift = |c: f32| (c * boost).min(1.) * (1. - floor) + floor;
    Some(Rgba { r: lift(r), g: lift(g), b: lift(b), a: 1. })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cor_dominante() {
        let mut image = RgbaImage::from_pixel(100, 100, image::Rgba([20, 20, 20, 255]));
        assert!(accent(&image).is_none(), "capa cinza usa a cor padrão");
        for (x, _, pixel) in image.enumerate_pixels_mut() {
            if x < 50 {
                *pixel = image::Rgba([30, 60, 200, 255]);
            }
        }
        let color = accent(&image).unwrap();
        assert!(color.b > color.r && color.b > 0.8);
    }
}
