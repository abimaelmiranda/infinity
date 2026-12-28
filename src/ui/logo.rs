//! Deixa um logo legível no fundo do tema. As lojas mandam um só, quase sempre branco, para fundos escuros.
use image::RgbaImage;

/// Inverte o preto e branco de um logo que sumiria no tema. As cores ficam como são.
pub fn adapt(pixels: &mut RgbaImage, light_theme: bool) {
    if !vanishes(pixels, light_theme) {
        return;
    }
    for pixel in pixels.pixels_mut() {
        let [r, g, b, _] = pixel.0.map(|value| value as f32 / 255.);
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        // De cinza (1) a cor viva (0), sem degrau, para as bordas suavizadas não mancharem.
        let color = ((max - min - 0.2) / 0.3).clamp(0., 1.);
        let gray = 1. - color * color * (3. - 2. * color);
        // Somar o mesmo valor aos três canais troca o claro pelo escuro e preserva o tom.
        let shift = (1. - max - min) * gray;
        for (channel, value) in pixel.0.iter_mut().zip([r, g, b]) {
            *channel = ((value + shift).clamp(0., 1.) * 255.) as u8;
        }
    }
}

/// Os limites foram medidos em uma biblioteca com 143 logos.
fn vanishes(pixels: &RgbaImage, light_theme: bool) -> bool {
    let (mut total, mut light, mut dark, mut outline) = (0., 0., 0., 0.);
    for pixel in pixels.pixels() {
        let [r, g, b, a] = pixel.0.map(|value| value as f32 / 255.);
        let level = 0.299 * r + 0.587 * g + 0.114 * b;
        total += a;
        light += if level > 0.6 { a } else { 0. };
        dark += if level < 0.25 { a } else { 0. };
        // Preto sólido é contorno ou letra; o transparente é só sombra.
        outline += if level < 0.25 && a > 0.78 { a } else { 0. };
    }
    if light_theme { light > total * 0.25 && outline < total * 0.15 } else { dark > total * 0.7 && light < total * 0.1 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    const WHITE: Rgba<u8> = Rgba([255, 255, 255, 255]);
    const BLACK: Rgba<u8> = Rgba([0, 0, 0, 255]);
    const RED: Rgba<u8> = Rgba([220, 20, 30, 255]);

    /// Um logo de dez colunas, com as cores dadas em ordem e depois transparente.
    fn logo(columns: &[Rgba<u8>], light_theme: bool) -> Vec<Rgba<u8>> {
        let mut image = RgbaImage::new(10, 4);
        for (x, _, pixel) in image.enumerate_pixels_mut() {
            *pixel = columns.get(x as usize).copied().unwrap_or(Rgba([0; 4]));
        }
        adapt(&mut image, light_theme);
        (0..columns.len() as u32).map(|x| *image.get_pixel(x, 0)).collect()
    }

    #[test]
    fn letra_troca_e_a_cor_fica() {
        assert_eq!(logo(&[WHITE, WHITE, RED], true), [BLACK, BLACK, RED]);
        assert_eq!(logo(&[BLACK, BLACK, BLACK, RED], false), [WHITE, WHITE, WHITE, RED]);
    }

    #[test]
    fn logo_que_ja_aparece_nao_muda() {
        assert_eq!(logo(&[WHITE, WHITE, RED], false), [WHITE, WHITE, RED]);
        assert_eq!(logo(&[BLACK, RED], true), [BLACK, RED]);
        let outlined = [BLACK, WHITE, WHITE, BLACK];
        assert_eq!(logo(&outlined, true), outlined, "o contorno escuro já separa do fundo");
    }

    #[test]
    fn imagem_transparente() {
        assert!(logo(&[], true).is_empty());
    }
}
