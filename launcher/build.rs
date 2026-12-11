use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=tauri.conf.json");
    println!("cargo:rerun-if-changed=ui");

    // Procedural icon (no binary asset committed): written to icons/icon.ico (gitignored) so both
    // tauri-build (Windows resource) and `tauri::generate_context!` (window icon) can read it.
    let manifest_dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR missing"));
    let icons_dir = manifest_dir.join("icons");
    fs::create_dir_all(&icons_dir).expect("failed to create icons dir");
    let ico_path = icons_dir.join("icon.ico");
    let ico_bytes = generate_loq_ico(&[16, 24, 32, 48, 64, 128, 256]);
    if fs::read(&ico_path).ok().as_deref() != Some(ico_bytes.as_slice()) {
        fs::write(&ico_path, ico_bytes).expect("failed to write generated .ico");
    }

    let attrs = tauri_build::Attributes::new()
        .windows_attributes(tauri_build::WindowsAttributes::new().window_icon_path(&ico_path));
    tauri_build::try_build(attrs).expect("tauri-build failed");
}

/// Procedurally builds a multi-resolution 32-bit RGBA `.ico` file (zero binary assets in git).
fn generate_loq_ico(sizes: &[u32]) -> Vec<u8> {
    let entries: Vec<(u32, Vec<u8>)> = sizes
        .iter()
        .map(|&s| (s, render_bmp_icon_entry(s)))
        .collect();

    let count = entries.len() as u16;
    let mut out = Vec::new();
    // ICONDIR header (6 bytes)
    out.extend_from_slice(&0u16.to_le_bytes()); // reserved
    out.extend_from_slice(&1u16.to_le_bytes()); // type = ICO
    out.extend_from_slice(&count.to_le_bytes());

    let mut offset = 6u32 + 16u32 * u32::from(count);
    for (size, data) in &entries {
        let dim = if *size >= 256 { 0u8 } else { *size as u8 };
        out.push(dim); // bWidth
        out.push(dim); // bHeight
        out.push(0); // bColorCount
        out.push(0); // bReserved
        out.extend_from_slice(&1u16.to_le_bytes()); // wPlanes
        out.extend_from_slice(&32u16.to_le_bytes()); // wBitCount
        out.extend_from_slice(&(data.len() as u32).to_le_bytes()); // dwBytesInRes
        out.extend_from_slice(&offset.to_le_bytes()); // dwImageOffset
        offset += data.len() as u32;
    }

    for (_, data) in entries {
        out.extend_from_slice(&data);
    }
    out
}

/// Renders one `size × size` 32bpp BGRA DIB + 1bpp AND mask entry for Win32 `.ico`.
fn render_bmp_icon_entry(size: u32) -> Vec<u8> {
    let w = size as usize;
    let h = size as usize;
    let pixel_bytes = w * h * 4;
    let and_row_stride = (w.div_ceil(32)) * 4;
    let and_bytes = and_row_stride * h;

    let mut buf = Vec::with_capacity(40 + pixel_bytes + and_bytes);

    // BITMAPINFOHEADER (40 bytes)
    buf.extend_from_slice(&40u32.to_le_bytes()); // biSize
    buf.extend_from_slice(&(size as i32).to_le_bytes()); // biWidth
    buf.extend_from_slice(&((size * 2) as i32).to_le_bytes()); // biHeight (XOR + AND)
    buf.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
    buf.extend_from_slice(&32u16.to_le_bytes()); // biBitCount
    buf.extend_from_slice(&0u32.to_le_bytes()); // biCompression = BI_RGB
    buf.extend_from_slice(&((pixel_bytes + and_bytes) as u32).to_le_bytes()); // biSizeImage
    buf.extend_from_slice(&0i32.to_le_bytes()); // biXPelsPerMeter
    buf.extend_from_slice(&0i32.to_le_bytes()); // biYPelsPerMeter
    buf.extend_from_slice(&0u32.to_le_bytes()); // biClrUsed
    buf.extend_from_slice(&0u32.to_le_bytes()); // biClrImportant

    let mut and_mask = vec![0u8; and_bytes];

    // Bottom-up pixel rows (y = h-1 down to 0) with 2×2 supersampling for crisp edges.
    for row_idx in 0..h {
        let y = h - 1 - row_idx;
        for x in 0..w {
            let mut acc_r = 0.0f32;
            let mut acc_g = 0.0f32;
            let mut acc_b = 0.0f32;
            let mut acc_a = 0.0f32;
            for sy in [0.25f32, 0.75] {
                for sx in [0.25f32, 0.75] {
                    let u = (x as f32 + sx) / w as f32;
                    let v = (y as f32 + sy) / h as f32;
                    let [r, g, b, a] = sample_loq_emblem(u, v);
                    acc_r += r * a;
                    acc_g += g * a;
                    acc_b += b * a;
                    acc_a += a;
                }
            }
            let a = (acc_a * 0.25).clamp(0.0, 1.0);
            let (r, g, b) = if acc_a > 0.001 {
                (
                    (acc_r / acc_a).clamp(0.0, 255.0) as u8,
                    (acc_g / acc_a).clamp(0.0, 255.0) as u8,
                    (acc_b / acc_a).clamp(0.0, 255.0) as u8,
                )
            } else {
                (0, 0, 0)
            };
            let a_u8 = (a * 255.0).round() as u8;
            buf.extend_from_slice(&[b, g, r, a_u8]);

            if a_u8 == 0 {
                let byte_i = row_idx * and_row_stride + (x / 8);
                and_mask[byte_i] |= 1u8 << (7 - (x % 8));
            }
        }
    }

    buf.extend_from_slice(&and_mask);
    buf
}

/// Evaluates the normalized `(u, v) in [0, 1]^2` LOQ Obsidian + Crimson emblem.
fn sample_loq_emblem(u: f32, v: f32) -> [f32; 4] {
    // Rounded-square SDF (corner radius 0.22, margin 0.04)
    let cx = (u - 0.5).abs();
    let cy = (v - 0.5).abs();
    let half = 0.46;
    let rad = 0.21;
    let qx = (cx - (half - rad)).max(0.0);
    let qy = (cy - (half - rad)).max(0.0);
    let sd = (qx * qx + qy * qy).sqrt() + (cx - (half - rad)).max(cy - (half - rad)).min(0.0) - rad;

    if sd > 0.015 {
        return [0.0, 0.0, 0.0, 0.0];
    }
    let alpha = ((0.015 - sd) / 0.03).clamp(0.0, 1.0);

    // Base carbon-obsidian background with subtle crimson bottom-right warmth
    let diag = (u * 0.65 + v * 0.35).clamp(0.0, 1.0);
    let mut r = 13.0 + diag * 24.0;
    let mut g = 14.0 + diag * 6.0;
    let mut b = 20.0 + diag * 12.0;

    // Subtle crimson top-left to bottom-right border rim
    if sd > -0.055 {
        r = 235.0;
        g = 59.0;
        b = 82.0;
    }

    // Crisp geometric white "L" monogram
    let in_l_vert = (0.24..=0.40).contains(&u) && (0.22..=0.77).contains(&v);
    let in_l_horiz = (0.24..=0.76).contains(&u) && (0.62..=0.77).contains(&v);

    // Signature LOQ Crimson diagonal speed-slash in top-right quadrant
    let slash_sum = (u - 0.52) + (v - 0.22);
    let in_slash = (0.50..=0.76).contains(&u)
        && (0.22..=0.54).contains(&v)
        && (0.14..=0.31).contains(&slash_sum);

    if in_l_vert || in_l_horiz {
        r = 248.0;
        g = 250.0;
        b = 252.0;
    } else if in_slash {
        r = 235.0;
        g = 59.0;
        b = 82.0;
    }

    [r, g, b, alpha]
}
