//! La marca de un espacio, una campaña o una marca: lo que se ve de un vistazo en la barra, los
//! menús y las listas para saber de cuál se habla.
//!
//! Se guarda como texto en su ficha (y viaja con ella a Supabase):
//! - `""`: sus iniciales (o la clave del espacio) sobre su color.
//! - `i:<icono>`: uno de los iconos de [`MARK_ICONS`] sobre su color.
//! - `img:data:image/png;base64,…`: una imagen pequeña (96 px, como un favicon) que se elige del
//!   disco con [`read_favicon`].

use gpui::{AnyElement, Hsla, Image, ImageFormat, IntoElement, ObjectFit, ParentElement, Styled, StyledImage, div, img, px};
use schwarck_core::negocio as ng;
use schwarck_ui::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

/// Los iconos que se pueden elegir: (clave guardada, icono, nombre para el lector de pantalla).
pub const MARK_ICONS: [(&str, IconName, &str); 28] = [
    ("briefcase", IconName::Briefcase, "Maletín"),
    ("rocket", IconName::Rocket, "Cohete"),
    ("megaphone", IconName::Megaphone, "Megáfono"),
    ("heart", IconName::Heart, "Corazón"),
    ("star", IconName::Star, "Estrella"),
    ("bulb", IconName::Bulb, "Bombilla"),
    ("globe", IconName::Globe, "Mundo"),
    ("house", IconName::House, "Casa"),
    ("persons", IconName::Persons, "Personas"),
    ("shield", IconName::ShieldCheck, "Escudo"),
    ("bolt", IconName::Thunderbolt, "Rayo"),
    ("palette", IconName::Palette, "Paleta"),
    ("code", IconName::Code, "Código"),
    ("book", IconName::BookOpen, "Libro"),
    ("chart", IconName::ChartLine, "Gráfica"),
    ("box", IconName::Box, "Caja"),
    ("phone", IconName::Smartphone, "Teléfono"),
    ("wallet", IconName::Wallet, "Cartera"),
    ("flag", IconName::Flag, "Bandera"),
    ("sparkles", IconName::Sparkles, "Brillos"),
    ("tag", IconName::Tag, "Etiqueta"),
    ("display", IconName::Display, "Pantalla"),
    ("money", IconName::CircleDollar, "Dinero"),
    ("calendar", IconName::Calendar, "Calendario"),
    ("picture", IconName::Picture, "Imagen"),
    ("wrench", IconName::Wrench, "Llave"),
    ("thumbs", IconName::ThumbsUp, "Pulgar arriba"),
    ("pin", IconName::MapPin, "Lugar"),
];

/// Lado de la imagen que se guarda (en píxeles).
pub const FAVICON_SIDE: u32 = 96;

/// Lo más que ocupa una marca guardada. La ficha de un espacio admite 40 000 bytes en Supabase
/// (`crm_spaces_data_check`): con esto queda sitio de sobra para el resto de sus datos.
pub const MARK_MAX: usize = 20_000;

/// Qué es una marca guardada.
#[derive(Debug, Clone, PartialEq)]
pub enum Mark {
    /// Sin marca propia: las iniciales.
    Letters,
    Icon(IconName),
    /// La `data:` URL de la imagen.
    Image(String),
}

/// Lee la marca guardada (`""`, `i:<icono>` o `img:<data url>`). Lo que no se entiende son letras.
pub fn parse(mark: &str) -> Mark {
    if let Some(k) = mark.strip_prefix("i:") {
        return MARK_ICONS.iter().find(|(key, _, _)| *key == k).map_or(Mark::Letters, |(_, i, _)| Mark::Icon(*i));
    }
    if let Some(url) = mark.strip_prefix("img:")
        && url.starts_with("data:image/")
    {
        return Mark::Image(url.to_string());
    }
    Mark::Letters
}

/// La marca de un icono, para guardarla.
pub fn icon_mark(key: &str) -> String {
    format!("i:{key}")
}

/// Hasta dos letras para la marca sin icono: la clave si es corta, o las iniciales del nombre.
pub fn letters(key: &str, name: &str) -> String {
    let key = key.trim();
    if !key.is_empty() && key.chars().count() <= 3 {
        return key.to_uppercase();
    }
    let mut out: String = name.split_whitespace().filter_map(|w| w.chars().next()).take(2).collect();
    if out.is_empty() {
        out = key.chars().take(2).collect();
    }
    out.to_uppercase()
}

/// Lee una imagen del disco y la deja como marca: recortada al cuadrado del centro, a 96 px y en PNG.
pub fn read_favicon(path: &std::path::Path) -> Result<String, String> {
    let name = path.to_string_lossy();
    let mime = ng::image_mime(&name).ok_or_else(|| "Tiene que ser una imagen PNG, JPG o WebP.".to_string())?;
    if mime == "image/svg+xml" {
        return Err("Para la marca usa un PNG, JPG o WebP (el SVG no se recorta).".into());
    }
    let bytes = std::fs::read(path).map_err(|_| "No se pudo leer esa imagen.".to_string())?;
    favicon_from_bytes(&bytes)
}

/// [`read_favicon`] con la imagen ya en memoria.
pub fn favicon_from_bytes(bytes: &[u8]) -> Result<String, String> {
    let pic = image::load_from_memory(bytes).map_err(|_| "No se pudo leer esa imagen.".to_string())?;
    let side = pic.width().min(pic.height()).max(1);
    let (x, y) = ((pic.width() - side) / 2, (pic.height() - side) / 2);
    let square = pic.crop_imm(x, y, side, side);
    // Una foto con mucho detalle pesa más: se achica hasta que quepa en su ficha.
    for target in [FAVICON_SIDE, 80, 64, 48, 32] {
        let small = if side > target { square.resize_exact(target, target, image::imageops::FilterType::Lanczos3) } else { square.clone() };
        // Sin transparencia, el PNG no guarda ese canal.
        let small = if small.to_rgba8().pixels().all(|px| px.0[3] == 255) { image::DynamicImage::ImageRgb8(small.to_rgb8()) } else { small };
        let mut png = Vec::new();
        small.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).map_err(|_| "No se pudo leer esa imagen.".to_string())?;
        let mark = format!("img:{}", ng::data_url("image/png", &png));
        if mark.len() <= MARK_MAX {
            return Ok(mark);
        }
    }
    Err("Esa imagen pesa demasiado para un icono: prueba con otra.".into())
}

thread_local! {
    /// Las imágenes ya leídas, por su `data:` URL (se pintan muchas veces por segundo).
    static IMAGES: RefCell<HashMap<String, Option<Arc<Image>>>> = RefCell::new(HashMap::new());
}

/// La imagen de una `data:` URL (PNG, JPG, WebP, GIF o SVG), leída una sola vez.
pub fn data_image(url: &str) -> Option<Arc<Image>> {
    IMAGES.with(|cache| {
        if let Some(hit) = cache.borrow().get(url) {
            return hit.clone();
        }
        let image = ng::parse_data_url(url).and_then(|(mime, bytes)| {
            let format = match mime.as_str() {
                "image/png" => ImageFormat::Png,
                "image/jpeg" => ImageFormat::Jpeg,
                "image/webp" => ImageFormat::Webp,
                "image/svg+xml" => ImageFormat::Svg,
                "image/gif" => ImageFormat::Gif,
                _ => return None,
            };
            Some(Arc::new(Image::from_bytes(format, bytes)))
        });
        let mut cache = cache.borrow_mut();
        if cache.len() > 256 {
            cache.clear();
        }
        cache.insert(url.to_string(), image.clone());
        image
    })
}

/// La marca pintada a `side` px: la imagen recortada con sus esquinas, el icono o las letras sobre
/// `color`. Las esquinas son un 28 % del lado (un cuadrado suave, como un icono de app).
pub fn mark_view(mark: &str, text: &str, color: Hsla, side: f32) -> AnyElement {
    mark_view_rounded(mark, text, color, side, (side * 0.28).round())
}

/// [`mark_view`] con otras esquinas (`side / 2`: un círculo, como la foto de un perfil).
pub fn mark_view_rounded(mark: &str, text: &str, color: Hsla, side: f32, radius: f32) -> AnyElement {
    let ink = ink_on(color);
    let tile = || div().size(px(side)).flex_none().flex().items_center().justify_center().rounded(px(radius)).overflow_hidden();
    match parse(mark) {
        Mark::Image(url) => match data_image(&url) {
            Some(image) => tile().bg(gpui::white()).child(img(image).size(px(side)).rounded(px(radius)).object_fit(ObjectFit::Cover)).into_any_element(),
            None => tile().bg(color).child(letters_text(text, side, ink)).into_any_element(),
        },
        Mark::Icon(i) => tile().bg(color).child(icon(i, (side * 0.55).round(), ink)).into_any_element(),
        Mark::Letters => tile().bg(color).child(letters_text(text, side, ink)).into_any_element(),
    }
}

fn letters_text(text: &str, side: f32, ink: Hsla) -> AnyElement {
    let size = if text.chars().count() > 2 { side * 0.34 } else { side * 0.42 };
    div().text_size(px(size.max(8.0))).line_height(px(size.max(8.0))).font_weight(gpui::FontWeight::BOLD).text_color(ink).child(text.to_string()).into_any_element()
}

/// Blanco o casi negro, el que se lea mejor sobre `bg`.
pub fn ink_on(bg: Hsla) -> Hsla {
    let rgb = bg.to_rgb();
    let lum = 0.2126 * rgb.r + 0.7152 * rgb.g + 0.0722 * rgb.b;
    if lum > 0.62 { schwarck_ui::color_from_hex(0x16181b) } else { schwarck_ui::Palette::white() }
}

/// La marca de un espacio (su icono o imagen, o su clave sobre su color).
pub fn space_mark(s: &schwarck_core::spaces::Space, side: f32) -> AnyElement {
    let color: Hsla = schwarck_ui::color_from_hex(schwarck_core::marketing::hex(schwarck_core::spaces::color_hex(&s.color)));
    mark_view(&s.icon, &letters(&s.key, &s.name), color, side)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_are_read_back_as_they_were_saved() {
        assert_eq!(parse(""), Mark::Letters);
        assert_eq!(parse("i:rocket"), Mark::Icon(IconName::Rocket));
        assert_eq!(parse("i:nada"), Mark::Letters);
        assert_eq!(parse("img:data:image/png;base64,AAAA"), Mark::Image("data:image/png;base64,AAAA".into()));
        assert_eq!(parse("img:https://fuera.com/a.png"), Mark::Letters);
        assert_eq!(icon_mark("star"), "i:star");
        assert!(MARK_ICONS.iter().all(|(k, _, _)| parse(&icon_mark(k)) != Mark::Letters));
    }

    #[test]
    fn letters_use_the_key_or_the_initials() {
        assert_eq!(letters("GTC", "Global Talent Connections"), "GTC");
        assert_eq!(letters("", "Patryk BioHacker"), "PB");
        assert_eq!(letters("LARGA", "Física"), "F");
        assert_eq!(letters("", ""), "");
    }

    #[test]
    fn a_photo_becomes_a_small_square_png() {
        let mut big = image::RgbaImage::new(300, 200);
        for (x, _, px) in big.enumerate_pixels_mut() {
            *px = image::Rgba([if x < 150 { 255 } else { 0 }, 80, 160, 255]);
        }
        let mut bytes = Vec::new();
        image::DynamicImage::ImageRgba8(big).write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png).unwrap();
        let mark = favicon_from_bytes(&bytes).unwrap();
        let Mark::Image(url) = parse(&mark) else { panic!("no es imagen") };
        let (_, png) = ng::parse_data_url(&url).unwrap();
        let back = image::load_from_memory(&png).unwrap();
        assert_eq!((back.width(), back.height()), (FAVICON_SIDE, FAVICON_SIDE));
        assert!(mark.len() <= MARK_MAX, "la marca tiene que viajar ligera");
        // Lo peor: ruido puro, que el PNG no puede comprimir. Se achica hasta que cabe.
        let mut seed = 7u32;
        let mut noise = image::RgbaImage::new(400, 400);
        for px in noise.pixels_mut() {
            let mut next = || {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (seed >> 24) as u8
            };
            *px = image::Rgba([next(), next(), next(), next()]);
        }
        let mut raw = Vec::new();
        image::DynamicImage::ImageRgba8(noise).write_to(&mut std::io::Cursor::new(&mut raw), image::ImageFormat::Png).unwrap();
        let heavy = favicon_from_bytes(&raw).unwrap();
        assert!(heavy.len() <= MARK_MAX, "{} caracteres", heavy.len());
        assert!(matches!(parse(&heavy), Mark::Image(_)));
        assert!(favicon_from_bytes(b"no es una imagen").is_err());
    }

    #[test]
    fn the_ink_reads_on_light_and_dark_colors() {
        assert_eq!(ink_on(gpui::white()), gpui::rgb(0x16181b).into());
        assert_eq!(ink_on(gpui::black()), gpui::white());
    }
}
