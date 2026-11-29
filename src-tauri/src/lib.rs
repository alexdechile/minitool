use serde::{Deserialize, Serialize};
use palette::{Srgb, Hsl, FromColor, ShiftHue, Lighten};
use image::{Rgb, RgbImage};

#[derive(Serialize, Deserialize)]
struct ColorResult {
    hex: String,
    name: String,
    palette: Vec<String>,
    design_md: String,
}

fn to_hex(color: Srgb<f32>) -> String {
    let (r, g, b) = color.into_format::<u8>().into_components();
    format!("#{:02X}{:02X}{:02X}", r, g, b)
}

fn strip_accents(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let lower: String = c.to_lowercase().collect();
        out.push(match lower.as_str() {
            "á" | "à" | "ä" | "â" => 'a',
            "é" | "è" | "ë" | "ê" => 'e',
            "í" | "ì" | "ï" | "î" => 'i',
            "ó" | "ò" | "ö" | "ô" => 'o',
            "ú" | "ù" | "ü" | "û" => 'u',
            "ñ" => 'n',
            "ç" => 'c',
            _ => c,
        });
    }
    out
}

fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut dp = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for i in 0..=a.len() { dp[i][0] = i; }
    for j in 0..=b.len() { dp[0][j] = j; }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            dp[i][j] = std::cmp::min(std::cmp::min(dp[i - 1][j] + 1, dp[i][j - 1] + 1), dp[i - 1][j - 1] + cost);
        }
    }
    dp[a.len()][b.len()]
}

/// Map an organic color name (Spanish or English) to RGB.
fn name_to_rgb(name: &str) -> Option<(u8, u8, u8)> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return None;
    }

    // 1) Exact CSS color name (English) via the color_name crate.
    if let Ok(rgb) = color_name::Color::val().by_string(trimmed.to_string()) {
        return Some((rgb[0], rgb[1], rgb[2]));
    }

    // 2) Spanish hardcoded table.
    let n = strip_accents(trimmed).to_lowercase();
    let spanish: &[(&str, (u8, u8, u8))] = &[
        ("rojo", (255, 0, 0)),
        ("red", (255, 0, 0)),
        ("verde", (0, 128, 0)),
        ("green", (0, 128, 0)),
        ("azul", (0, 0, 255)),
        ("blue", (0, 0, 255)),
        ("amarillo", (255, 255, 0)),
        ("yellow", (255, 255, 0)),
        ("blanco", (255, 255, 255)),
        ("white", (255, 255, 255)),
        ("negro", (0, 0, 0)),
        ("black", (0, 0, 0)),
        ("beige", (245, 245, 220)),
        ("gris", (128, 128, 128)),
        ("gray", (128, 128, 128)),
        ("grey", (128, 128, 128)),
        ("naranja", (255, 165, 0)),
        ("orange", (255, 165, 0)),
        ("morado", (128, 0, 128)),
        ("purple", (128, 0, 128)),
        ("rosa", (255, 192, 203)),
        ("pink", (255, 192, 203)),
        ("marrón", (165, 42, 42)),
        ("marron", (165, 42, 42)),
        ("brown", (165, 42, 42)),
        ("violeta", (238, 130, 238)),
        ("violet", (238, 130, 238)),
        ("indigo", (75, 0, 130)),
        ("índigo", (75, 0, 130)),
        ("cian", (0, 255, 255)),
        ("cyan", (0, 255, 255)),
        ("magenta", (255, 0, 255)),
        ("fucsia", (255, 0, 255)),
        ("fuchsia", (255, 0, 255)),
        ("lima", (0, 255, 0)),
        ("lime", (0, 255, 0)),
        ("oliva", (128, 128, 0)),
        ("olive", (128, 128, 0)),
        ("plata", (192, 192, 192)),
        ("silver", (192, 192, 192)),
        ("oro", (255, 215, 0)),
        ("gold", (255, 215, 0)),
        ("turquesa", (64, 224, 208)),
        ("turquoise", (64, 224, 208)),
        ("coral", (255, 127, 80)),
        ("crema", (255, 253, 208)),
        ("esmeralda", (0, 255, 127)),
        ("emerald", (0, 255, 127)),
        ("celeste", (135, 206, 235)),
        ("skyblue", (135, 206, 235)),
        ("vino", (128, 0, 32)),
        ("wine", (128, 0, 32)),
        ("salmon", (250, 128, 114)),
        ("lavanda", (230, 230, 250)),
        ("lavender", (230, 230, 250)),
        ("mostaza", (255, 219, 88)),
        ("mustard", (255, 219, 88)),
        ("terracotta", (226, 114, 91)),
        ("aguamarina", (127, 255, 212)),
        ("aquamarine", (127, 255, 212)),
        ("café", (165, 42, 42)),
        ("cafe", (165, 42, 42)),
        ("chocolate", (210, 105, 30)),
        ("navy", (0, 0, 128)),
        ("peach", (255, 218, 185)),
        ("melocotón", (255, 218, 185)),
        ("melocoton", (255, 218, 185)),
        ("salmón", (250, 128, 114)),
        ("amarillo dorado", (255, 215, 0)),
        ("naranja quemada", (255, 140, 0)),
    ];
    for (k, rgb) in spanish.iter().copied() {
        if k.eq_ignore_ascii_case(n.as_str()) {
            return Some(rgb);
        }
    }

    // 3) Fuzzy matching: find the closest candidate among Spanish + CSS names.
    let mut best_rgb: Option<[u8; 3]> = None;
    let mut best_dist: usize = usize::MAX;
    let mut consider = |cname: &str, crgb: (u8, u8, u8), n: &str| {
        let a = strip_accents(n).replace(' ', "");
        let b = strip_accents(cname).replace(' ', "");
        if a.is_empty() || b.is_empty() { return; }
        let dist = levenshtein(&a, &b);
        let max_len = a.chars().count().max(b.chars().count());
        if max_len > 0 && dist <= 3 && dist < best_dist {
            best_dist = dist;
            best_rgb = Some([crgb.0, crgb.1, crgb.2]);
        }
    };

    for (k, rgb) in spanish.iter().copied() {
        consider(k, rgb, n.as_str());
    }
    for (cn, cv) in color_name::css::COLORS_DATA.iter().copied() {
        consider(cn, (cv[0], cv[1], cv[2]), n.as_str());
    }

    if let Some(rgb) = best_rgb {
        return Some((rgb[0], rgb[1], rgb[2]));
    }

    None
}

#[derive(Serialize)]
struct ColorOption {
    name: String,
    hex: String,
}

/// Curated color families so "azul" can expand into every blue the app knows.
fn color_family(input: &str) -> Option<Vec<(&'static str, [u8; 3])>> {
    let n = strip_accents(input).trim().to_lowercase();
    Some(match n.as_str() {
        "azul" | "blue" => vec![
            ("Azul marino", [0, 0, 128]),
            ("Azul cielo", [135, 206, 235]),
            ("Azul rey", [65, 105, 225]),
            ("Azul cobalto", [0, 71, 171]),
            ("Azul turquesa", [64, 224, 208]),
            ("Azul petróleo", [0, 128, 128]),
            ("Azul acero", [70, 130, 180]),
            ("Azul eléctrico", [0, 255, 255]),
            ("Azul índigo", [75, 0, 130]),
            ("Azul violeta", [138, 43, 226]),
            ("Azul oscuro", [0, 0, 139]),
            ("Azul claro", [173, 216, 230]),
            ("Azul polvo", [176, 224, 230]),
            ("Azul pizarra", [106, 90, 205]),
            ("Azul medianoche", [25, 25, 112]),
            ("Azul Dodger", [30, 144, 255]),
            ("Azul aciano", [100, 149, 237]),
            ("Azul hielo", [240, 248, 255]),
        ],
        "rojo" | "red" => vec![
            ("Rojo", [255, 0, 0]),
            ("Rojo oscuro", [139, 0, 0]),
            ("Rojo ladrillo", [178, 34, 34]),
            ("Rojo carmesí", [220, 20, 60]),
            ("Rojo cereza", [222, 49, 99]),
            ("Rojo coral", [255, 127, 80]),
            ("Rojo tomate", [255, 99, 71]),
            ("Rojo salmón", [250, 128, 114]),
            ("Rojo vino", [128, 0, 32]),
            ("Rojo teja", [226, 114, 91]),
            ("Rojo indio", [205, 92, 92]),
        ],
        "verde" | "green" => vec![
            ("Verde", [0, 128, 0]),
            ("Verde claro", [144, 238, 144]),
            ("Verde oscuro", [0, 100, 0]),
            ("Verde lima", [0, 255, 0]),
            ("Verde oliva", [128, 128, 0]),
            ("Verde esmeralda", [0, 255, 127]),
            ("Verde menta", [152, 255, 152]),
            ("Verde bosque", [34, 139, 34]),
            ("Verde mar", [46, 139, 87]),
            ("Verde pistacho", [147, 219, 112]),
        ],
        "amarillo" | "yellow" => vec![
            ("Amarillo", [255, 255, 0]),
            ("Amarillo dorado", [255, 215, 0]),
            ("Amarillo mostaza", [255, 219, 88]),
            ("Amarillo limón", [255, 247, 0]),
            ("Amarillo pálido", [255, 255, 224]),
            ("Ámbar", [255, 191, 0]),
        ],
        "naranja" | "orange" => vec![
            ("Naranja", [255, 165, 0]),
            ("Naranja oscuro", [255, 140, 0]),
            ("Naranja quemada", [204, 85, 0]),
            ("Naranja coral", [255, 127, 80]),
            ("Naranja mandarina", [255, 153, 51]),
            ("Calabaza", [255, 117, 24]),
        ],
        "morado" | "purple" | "violeta" | "violet" => vec![
            ("Morado", [128, 0, 128]),
            ("Violeta", [238, 130, 238]),
            ("Lavanda", [230, 230, 250]),
            ("Lila", [200, 162, 200]),
            ("Ciruela", [128, 0, 128]),
            ("Uva", [87, 33, 26]),
            ("Orquídea", [218, 112, 214]),
            ("Índigo", [75, 0, 130]),
        ],
        "rosa" | "pink" => vec![
            ("Rosa", [255, 192, 203]),
            ("Rosa claro", [255, 182, 193]),
            ("Rosa fuerte", [255, 20, 147]),
            ("Fucsia", [255, 0, 255]),
            ("Magenta", [255, 0, 255]),
            ("Salmón", [250, 128, 114]),
            ("Coral", [255, 127, 80]),
        ],
        "marron" | "marrón" | "brown" | "cafe" | "café" => vec![
            ("Marrón", [165, 42, 42]),
            ("Chocolate", [210, 105, 30]),
            ("Café", [111, 78, 55]),
            ("Terracota", [226, 114, 91]),
            ("Caramelo", [255, 184, 92]),
            ("Bronce", [205, 127, 50]),
        ],
        "gris" | "gray" | "grey" => vec![
            ("Gris", [128, 128, 128]),
            ("Gris claro", [211, 211, 211]),
            ("Gris oscuro", [105, 105, 105]),
            ("Plata", [192, 192, 192]),
            ("Pizarra", [112, 128, 144]),
        ],
        "blanco" | "white" => vec![
            ("Blanco", [255, 255, 255]),
            ("Blanco humo", [245, 245, 245]),
            ("Marfil", [255, 255, 240]),
            ("Crema", [255, 253, 208]),
            ("Perla", [234, 234, 234]),
        ],
        "negro" | "black" => vec![
            ("Negro", [0, 0, 0]),
            ("Negro carbón", [54, 69, 79]),
            ("Azabache", [0, 0, 0]),
        ],
        _ => return None,
    })
}

const FAMILY_KEYS: &[&str] = &[
    "azul", "blue", "rojo", "red", "verde", "green", "amarillo", "yellow",
    "naranja", "orange", "morado", "purple", "violeta", "violet", "rosa", "pink",
    "marron", "marrón", "brown", "cafe", "café", "gris", "gray", "grey",
    "blanco", "white", "negro", "black",
];

/// Look up an exact family member name (e.g. "Rojo ladrillo") across all families.
fn family_lookup(name: &str) -> Option<(u8, u8, u8)> {
    let n = strip_accents(name).trim().to_lowercase();
    for key in FAMILY_KEYS {
        if let Some(list) = color_family(key) {
            for (cname, rgb) in list {
                if strip_accents(cname).trim().to_lowercase() == n {
                    return Some((rgb[0], rgb[1], rgb[2]));
                }
            }
        }
    }
    None
}

/// Return the family that contains a member matching the input as a substring.
fn family_substring(input: &str) -> Option<Vec<(&'static str, [u8; 3])>> {
    let n = strip_accents(input).trim().to_lowercase();
    if n.is_empty() {
        return None;
    }
    for key in FAMILY_KEYS {
        if let Some(list) = color_family(key) {
            if list
                .iter()
                .any(|(cname, _)| strip_accents(cname).to_lowercase().contains(n.as_str()))
            {
                return Some(list);
            }
        }
    }
    None
}

#[tauri::command]
fn color_suggestions(input: String) -> Vec<ColorOption> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }

    let to_options = |list: Vec<(&str, [u8; 3])>| -> Vec<ColorOption> {
        list.into_iter()
            .map(|(name, rgb)| ColorOption {
                name: name.to_string(),
                hex: format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]),
            })
            .collect()
    };

    if let Some(list) = color_family(trimmed) {
        return to_options(list);
    }

    // Typing a family member ("Rojo ladrillo", "azul marino") shows that family.
    if let Some(list) = family_substring(trimmed) {
        return to_options(list);
    }

    // Fallback: substring match over the CSS color table.
    let n = strip_accents(trimmed).to_lowercase();
    let mut out = Vec::new();
    for (cname, crgb) in color_name::css::COLORS_DATA.iter().copied() {
        let cl = strip_accents(cname).to_lowercase();
        if cl.contains(&n) || n.contains(&cl) {
            out.push(ColorOption {
                name: cname.to_string(),
                hex: format!("#{:02X}{:02X}{:02X}", crgb[0], crgb[1], crgb[2]),
            });
        }
        if out.len() >= 20 {
            break;
        }
    }
    out
}

#[tauri::command]
fn analyze_color(input: String) -> Result<ColorResult, String> {
    let trimmed = input.trim();

    // Resolve the input into a canonical #RRGGBB hex string.
    let hex = if trimmed.starts_with('#') {
        let h = trimmed.to_uppercase();
        if h.len() != 7 || !h[1..].chars().all(|c| c.is_ascii_hexdigit()) {
            return Err("Hex inválido. Usa #RRGGBB o escribe un nombre como 'rojo'".to_string());
        }
        h
    } else if trimmed.len() == 6 && trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
        format!("#{}", trimmed.to_uppercase())
    } else {
        match name_to_rgb(trimmed).or_else(|| family_lookup(trimmed)) {
            Some((r, g, b)) => format!("#{:02X}{:02X}{:02X}", r, g, b),
            None => {
                return Err(format!(
                    "No reconocí el color '{}'. Prueba con 'rojo', 'beige', 'azul', 'verde'…",
                    trimmed
                ))
            }
        }
    };

    // Parse hex to Srgb
    let r = u8::from_str_radix(&hex[1..3], 16).unwrap_or(0) as f32 / 255.0;
    let g = u8::from_str_radix(&hex[3..5], 16).unwrap_or(0) as f32 / 255.0;
    let b = u8::from_str_radix(&hex[5..7], 16).unwrap_or(0) as f32 / 255.0;
    
    let base_color = Srgb::new(r, g, b);
    let hsl_base: Hsl = Hsl::from_color(base_color);

    // Get organic name
    let (r_u8, g_u8, b_u8) = base_color.into_format::<u8>().into_components();
    let name = color_name::Color::similar([r_u8, g_u8, b_u8]);

    // Generate Palette (Analogous + Complementary)
    let mut palette = Vec::new();
    
    // 1. Base
    palette.push(hex.clone());
    
    // 2. Analogous 1 (+30 deg)
    let analogous1: Srgb = Srgb::from_color(hsl_base.shift_hue(30.0));
    palette.push(to_hex(analogous1));
    
    // 3. Analogous 2 (-30 deg)
    let analogous2: Srgb = Srgb::from_color(hsl_base.shift_hue(-30.0));
    palette.push(to_hex(analogous2));
    
    // 4. Complementary (+180 deg)
    let complementary: Srgb = Srgb::from_color(hsl_base.shift_hue(180.0));
    palette.push(to_hex(complementary));
    
    // 5. Light Variation
    let light: Srgb = Srgb::from_color(hsl_base.lighten(0.2));
    palette.push(to_hex(light));

    // Generate design.md
    let palette_str = palette.iter().map(|c| format!("- {}", c)).collect::<Vec<_>>().join("\n");
    let design_md = format!(
r#"# Design Specs: {name}
## Main Color
- **Name:** {name}
- **Hex:** {hex}

## Suggested Palette
{palette_str}

## AI Prompt Context
This palette is based on the organic color '{name}'. 
Use it to create a modern, minimalist web interface. 
The main color should be used for primary actions, while the analogous colors provide depth and the complementary color serves as a high-contrast accent."#
    );

    Ok(ColorResult {
        hex,
        name: name.to_string(),
        palette,
        design_md,
    })
}

#[derive(Serialize)]
struct PalettePng {
    path: String,
}

fn parse_hex(hex: &str) -> (u8, u8, u8) {
    let h = hex.trim_start_matches('#');
    (
        u8::from_str_radix(&h[0..2], 16).unwrap_or(0),
        u8::from_str_radix(&h[2..4], 16).unwrap_or(0),
        u8::from_str_radix(&h[4..6], 16).unwrap_or(0),
    )
}

/// Genera una imagen PNG con la paleta de colores y devuelve la ruta del archivo.
#[tauri::command]
fn generate_palette_png(hex: String, name: String, palette: Vec<String>) -> Result<PalettePng, String> {
    let swatch_w: u32 = 400;
    let swatch_h: u32 = 110;
    let pad: u32 = 24;
    let total_h = pad + palette.len() as u32 * (swatch_h + pad);

    let mut img = RgbImage::new(swatch_w, total_h);
    let white = Rgb([255, 255, 255]);

    // Fondo blanco
    for y in 0..total_h {
        for x in 0..swatch_w {
            img.put_pixel(x, y, white);
        }
    }

    // Barras de color
    for (i, h) in palette.iter().enumerate() {
        let ii = i as u32;
        let (r, g, b) = parse_hex(h);
        let y0 = pad + ii * (swatch_h + pad);
        for y in y0..y0 + swatch_h {
            for x in 0..swatch_w {
                img.put_pixel(x, y, Rgb([r, g, b]));
            }
        }
    }

    let safe_name = name
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-')
        .collect::<String>()
        .replace(' ', "_");
    let file = std::env::temp_dir().join(format!("sensolab_palette_{}.png", safe_name));
    img.save(&file).map_err(|e| format!("No se pudo guardar la imagen: {}", e))?;

    Ok(PalettePng {
        path: file.to_string_lossy().to_string(),
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_share::init())
        .plugin(tauri_plugin_sharekit::init())
        .plugin(tauri_plugin_fs::init())
        .invoke_handler(tauri::generate_handler![analyze_color, color_suggestions, generate_palette_png])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

