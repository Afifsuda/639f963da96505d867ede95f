pub struct HdrImage {
    pub width: u32,
    pub height: u32,
    pub data: Vec<f32>,
}

pub fn parse_radiance_hdr(bytes: &[u8]) -> Result<HdrImage, String> {
    let mut pos = 0usize;
    let mut read_line = || -> String {
        let mut line = String::new();
        while pos < bytes.len() {
            let ch = bytes[pos];
            pos += 1;
            if ch == b'\n' {
                break;
            }
            if ch != b'\r' {
                line.push(ch as char);
            }
        }
        line
    };

    let magic = read_line();
    if !magic.starts_with("#?RADIANCE") && !magic.starts_with("#?RGBE") {
        return Err("Invalid .hdr file (missing Radiance RGBE header)".into());
    }

    let mut format = String::new();
    while pos < bytes.len() {
        let line = read_line();
        if line.is_empty() {
            break;
        }
        if let Some(rest) = line.strip_prefix("FORMAT=") {
            format = rest.trim().to_string();
        }
    }

    if !format.is_empty() && format != "32-bit_rle_rgbe" && format != "32-bit_rle_xyze" {
        return Err(format!("Unsupported HDR format: {format}"));
    }

    let res_line = read_line();
    let parts: Vec<&str> = res_line.split_whitespace().collect();
    if parts.len() != 4 {
        return Err("Invalid HDR resolution string".into());
    }
    let flip_y = parts[0] == "+Y";
    let height: usize = parts[1].parse().map_err(|_| "Invalid HDR height")?;
    let width: usize = parts[3].parse().map_err(|_| "Invalid HDR width")?;

    let mut rgba_float = vec![0.0f32; width * height * 4];
    let mut scanline = vec![0u8; width * 4];

    for y in 0..height {
        if pos + 4 > bytes.len() {
            return Err("Truncated HDR scanline data".into());
        }
        let (b0, b1, b2, b3) = (bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]);
        let is_new_rle = b0 == 2
            && b1 == 2
            && (((b2 as usize) << 8) | (b3 as usize)) == width
            && (8..=32767).contains(&width);

        if is_new_rle {
            pos += 4;
            for ch in 0..4 {
                let mut x = 0usize;
                while x < width {
                    let code = *bytes.get(pos).ok_or("Truncated HDR RLE")?;
                    pos += 1;
                    if code > 128 {
                        let run_len = (code - 128) as usize;
                        let val = *bytes.get(pos).ok_or("Truncated HDR RLE val")?;
                        pos += 1;
                        for _ in 0..run_len {
                            if x < width {
                                scanline[ch * width + x] = val;
                                x += 1;
                            }
                        }
                    } else {
                        let run_len = code as usize;
                        for _ in 0..run_len {
                            let val = *bytes.get(pos).ok_or("Truncated HDR raw")?;
                            pos += 1;
                            if x < width {
                                scanline[ch * width + x] = val;
                                x += 1;
                            }
                        }
                    }
                }
            }
        } else {
            for x in 0..width {
                if pos + 4 > bytes.len() {
                    return Err("Truncated uncompressed HDR".into());
                }
                scanline[x] = bytes[pos];
                scanline[width + x] = bytes[pos + 1];
                scanline[2 * width + x] = bytes[pos + 2];
                scanline[3 * width + x] = bytes[pos + 3];
                pos += 4;
            }
        }

        let dst_y = if flip_y { height - 1 - y } else { y };
        let row_offset = dst_y * width * 4;
        for x in 0..width {
            let r = scanline[x] as f32;
            let g = scanline[width + x] as f32;
            let b = scanline[2 * width + x] as f32;
            let e = scanline[3 * width + x];
            let out_idx = row_offset + x * 4;
            if e == 0 {
                rgba_float[out_idx] = 0.0;
                rgba_float[out_idx + 1] = 0.0;
                rgba_float[out_idx + 2] = 0.0;
                rgba_float[out_idx + 3] = 1.0;
            } else {
                let f = 2.0f32.powi((e as i32) - 136);
                rgba_float[out_idx] = r * f;
                rgba_float[out_idx + 1] = g * f;
                rgba_float[out_idx + 2] = b * f;
                rgba_float[out_idx + 3] = 1.0;
            }
        }
    }

    Ok(HdrImage {
        width: width as u32,
        height: height as u32,
        data: rgba_float,
    })
}
