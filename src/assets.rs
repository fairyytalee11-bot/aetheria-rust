//! Embedded button atlas built from the fantasy button pack.
//! File format: "AAT1", u16 width, u16 height, then a zlib stream of RGBA8 rows.
//! No external crates: a small inflate decoder lives here.

use std::sync::OnceLock;

#[derive(Clone, Copy, Debug)]
pub struct Sprite {
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
}

pub struct Atlas {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

const ATLAS_BIN: &[u8] = include_bytes!("../assets/buttons/atlas.bin");

pub fn atlas() -> &'static Atlas {
    static A: OnceLock<Atlas> = OnceLock::new();
    A.get_or_init(|| decode().expect("button atlas is valid"))
}

/// Centre of the white texel block at the atlas corner (used by untextured geometry).
pub fn white_uv() -> (f32, f32) {
    let a = atlas();
    (2.0 / a.w as f32, 2.0 / a.h as f32)
}

/// Normalised texture coordinates of a sprite: (u0, v0, u1, v1).
pub fn sprite_uv(sp: Sprite) -> (f32, f32, f32, f32) {
    let a = atlas();
    let w = a.w as f32;
    let h = a.h as f32;
    // Pull the sample edges half a texel inward so linear filtering never bleeds
    // from a neighbour or from the transparent atlas background.
    let e = 0.25;
    (
        (sp.x as f32 + e) / w,
        (sp.y as f32 + e) / h,
        (sp.x as f32 + sp.w as f32 - e) / w,
        (sp.y as f32 + sp.h as f32 - e) / h,
    )
}

const CELL: u16 = 192;

fn cell(i: u16, cols: u16, x0: u16, y0: u16) -> Sprite {
    Sprite { x: x0 + (i % cols) * CELL, y: y0 + (i / cols) * CELL, w: CELL, h: CELL }
}

/// Pixel rectangle of a named sprite. Layout matches tools/build_buttons_atlas.py.
pub fn sprite(name: &str) -> Sprite {
    match name {
        // Round pack icons: 4 x 4 grid of 192 px cells at (8, 8).
        "btn_attack" => cell(0, 4, 8, 8),
        "btn_jump" => cell(1, 4, 8, 8),
        "btn_run" => cell(2, 4, 8, 8),
        "btn_heal" => cell(3, 4, 8, 8),
        "btn_teleport" => cell(4, 4, 8, 8),
        "elem_fire" => cell(5, 4, 8, 8),
        "elem_earth" => cell(6, 4, 8, 8),
        "elem_ice" => cell(7, 4, 8, 8),
        "elem_storm" => cell(8, 4, 8, 8),
        "elem_strength" => cell(9, 4, 8, 8),
        "skill_air" => cell(10, 4, 8, 8),
        "skill_dark" => cell(11, 4, 8, 8),
        "skill_water" => cell(12, 4, 8, 8),
        "template_circle" => cell(13, 4, 8, 8),
        "template_square" => cell(14, 4, 8, 8),
        // Redesigned skill gems: 5 columns from y = 784.
        "skill_meteor" => cell(0, 5, 8, 784),
        "skill_nova" => cell(1, 5, 8, 784),
        "skill_apoc" => cell(2, 5, 8, 784),
        "skill_doom" => cell(3, 5, 8, 784),
        "skill_boulder" => cell(4, 5, 8, 784),
        "skill_spikes" => cell(5, 5, 8, 784),
        "skill_quake" => cell(6, 5, 8, 784),
        "skill_glacier" => cell(7, 5, 8, 784),
        "skill_frostnova" => cell(8, 5, 8, 784),
        "skill_zero" => cell(9, 5, 8, 784),
        "skill_thunder" => cell(10, 5, 8, 784),
        "skill_cyclone" => cell(11, 5, 8, 784),
        "skill_wrath" => cell(12, 5, 8, 784),
        "skill_slam" => cell(13, 5, 8, 784),
        "skill_charge" => cell(14, 5, 8, 784),
        "skill_skyfall" => cell(15, 5, 8, 784),
        "skill_titan" => cell(16, 5, 8, 784),
        // Blank menu plates (dark and lit gold) and the menu medallions.
        "template_rect" => Sprite { x: 980, y: 8, w: 512, h: 128 },
        "template_rect_on" => Sprite { x: 980, y: 144, w: 512, h: 128 },
        "min_play" => Sprite { x: 980, y: 280, w: 128, h: 128 },
        "min_pause" => Sprite { x: 1108, y: 280, w: 128, h: 128 },
        "min_quit" => Sprite { x: 1236, y: 280, w: 128, h: 128 },
        "min_settings" => Sprite { x: 1364, y: 280, w: 128, h: 128 },
        "min_options" => Sprite { x: 980, y: 408, w: 128, h: 128 },
        "min_restart" => Sprite { x: 1108, y: 408, w: 128, h: 128 },
        "min_shop" => Sprite { x: 1236, y: 408, w: 128, h: 128 },
        "min_main" => Sprite { x: 1364, y: 408, w: 128, h: 128 },
        _ => Sprite { x: 0, y: 0, w: 8, h: 8 },
    }
}

/// Bilinear atlas sample for the CPU preview rasterizers.
pub fn sample(u: f32, v: f32) -> [f32; 4] {
    let a = atlas();
    let w = a.w as i32;
    let h = a.h as i32;
    let fx = (u * w as f32 - 0.5).clamp(0.0, (w - 1) as f32);
    let fy = (v * h as f32 - 0.5).clamp(0.0, (h - 1) as f32);
    let x0 = fx.floor() as usize;
    let y0 = fy.floor() as usize;
    let x1 = (x0 + 1).min(w as usize - 1);
    let y1 = (y0 + 1).min(h as usize - 1);
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;
    let texel = |x: usize, y: usize| -> [f32; 4] {
        let i = (y * w as usize + x) * 4;
        [a.px[i] as f32 / 255.0, a.px[i + 1] as f32 / 255.0, a.px[i + 2] as f32 / 255.0, a.px[i + 3] as f32 / 255.0]
    };
    let p00 = texel(x0, y0);
    let p10 = texel(x1, y0);
    let p01 = texel(x0, y1);
    let p11 = texel(x1, y1);
    let mut out = [0.0f32; 4];
    for k in 0..4 {
        let top = p00[k] + (p10[k] - p00[k]) * tx;
        let bot = p01[k] + (p11[k] - p01[k]) * tx;
        out[k] = top + (bot - top) * ty;
    }
    out
}

fn decode() -> Result<Atlas, String> {
    if ATLAS_BIN.len() < 8 || &ATLAS_BIN[..4] != b"AAT1" {
        return Err("atlas: bad header".to_string());
    }
    let w = u16::from_le_bytes([ATLAS_BIN[4], ATLAS_BIN[5]]) as u32;
    let h = u16::from_le_bytes([ATLAS_BIN[6], ATLAS_BIN[7]]) as u32;
    let px = inflate(&ATLAS_BIN[8..])?;
    if px.len() != (w * h * 4) as usize {
        return Err(format!("atlas: size mismatch {} != {}", px.len(), w * h * 4));
    }
    Ok(Atlas { w, h, px })
}

// ---- minimal inflate (RFC 1951/1950, fixed and dynamic Huffman, stored blocks) ----

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    bit: u32,
    nbits: u32,
}

impl<'a> BitReader<'a> {
    fn bit(&mut self) -> Result<u32, String> {
        if self.nbits == 0 {
            if self.pos >= self.data.len() {
                return Err("inflate: unexpected end".to_string());
            }
            self.bit = self.data[self.pos] as u32;
            self.pos += 1;
            self.nbits = 8;
        }
        let b = self.bit & 1;
        self.bit >>= 1;
        self.nbits -= 1;
        Ok(b)
    }
    fn bits(&mut self, n: u32) -> Result<u32, String> {
        let mut v = 0;
        for i in 0..n {
            v |= self.bit()? << i;
        }
        Ok(v)
    }
}

struct Huff {
    count: [u16; 16],
    sym: Vec<u16>,
}

impl Huff {
    fn new(lengths: &[u8]) -> Result<Huff, String> {
        let mut count = [0u16; 16];
        for &l in lengths {
            if l as usize >= 16 {
                return Err("inflate: code too long".to_string());
            }
            count[l as usize] += 1;
        }
        count[0] = 0;
        let mut offs = [0u16; 16];
        for i in 1..16 {
            offs[i] = offs[i - 1] + count[i - 1];
        }
        let mut sym = vec![0u16; lengths.len()];
        for (s, &l) in lengths.iter().enumerate() {
            if l != 0 {
                sym[offs[l as usize] as usize] = s as u16;
                offs[l as usize] += 1;
            }
        }
        Ok(Huff { count, sym })
    }
    fn decode(&self, br: &mut BitReader) -> Result<u16, String> {
        let mut code = 0i32;
        let mut first = 0i32;
        let mut index = 0i32;
        for len in 1..16 {
            code |= br.bit()? as i32;
            let count = self.count[len] as i32;
            if code - count < first {
                return Ok(self.sym[(index + (code - first)) as usize]);
            }
            index += count;
            first += count;
            first <<= 1;
            code <<= 1;
        }
        Err("inflate: bad code".to_string())
    }
}

fn inflate(z: &[u8]) -> Result<Vec<u8>, String> {
    if z.len() < 6 {
        return Err("inflate: short stream".to_string());
    }
    if (z[0] & 0x0f) != 8 || ((z[0] as u16) << 8 | z[1] as u16) % 31 != 0 {
        return Err("inflate: bad zlib header".to_string());
    }
    const LBASE: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
    const LEXT: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
    const DBASE: [u16; 30] = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
    const DEXT: [u8; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];
    let mut br = BitReader { data: &z[2..], pos: 0, bit: 0, nbits: 0 };
    let mut out: Vec<u8> = Vec::with_capacity(4_500_000);
    loop {
        let last = br.bit()?;
        let ty = br.bits(2)?;
        match ty {
            0 => {
                // Stored block: skip the rest of the current byte, then LEN / NLEN.
                br.nbits = 0;
                if br.pos + 4 > br.data.len() {
                    return Err("inflate: short stored block".to_string());
                }
                let len = u16::from_le_bytes([br.data[br.pos], br.data[br.pos + 1]]) as usize;
                let nlen = u16::from_le_bytes([br.data[br.pos + 2], br.data[br.pos + 3]]) as usize;
                if len != (!nlen & 0xffff) {
                    return Err("inflate: stored length mismatch".to_string());
                }
                br.pos += 4;
                if br.pos + len > br.data.len() {
                    return Err("inflate: short stored data".to_string());
                }
                out.extend_from_slice(&br.data[br.pos..br.pos + len]);
                br.pos += len;
            }
            1 | 2 => {
                let (lit, dist) = if ty == 1 {
                    let mut l = [0u8; 288];
                    for i in 0..144 {
                        l[i] = 8;
                    }
                    for i in 144..256 {
                        l[i] = 9;
                    }
                    for i in 256..280 {
                        l[i] = 7;
                    }
                    for i in 280..288 {
                        l[i] = 8;
                    }
                    (Huff::new(&l)?, Huff::new(&[5u8; 32])?)
                } else {
                    let hlit = br.bits(5)? as usize + 257;
                    let hdist = br.bits(5)? as usize + 1;
                    let hclen = br.bits(4)? as usize + 4;
                    const ORD: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
                    let mut cl = [0u8; 19];
                    for i in 0..hclen {
                        cl[ORD[i]] = br.bits(3)? as u8;
                    }
                    let ch = Huff::new(&cl)?;
                    let mut lens: Vec<u8> = Vec::with_capacity(hlit + hdist);
                    while lens.len() < hlit + hdist {
                        let s = ch.decode(&mut br)?;
                        match s {
                            0..=15 => lens.push(s as u8),
                            16 => {
                                let prev = *lens.last().ok_or("inflate: bad repeat")?;
                                let n = br.bits(2)? as usize + 3;
                                for _ in 0..n {
                                    lens.push(prev);
                                }
                            }
                            17 => {
                                let n = br.bits(3)? as usize + 3;
                                for _ in 0..n {
                                    lens.push(0);
                                }
                            }
                            18 => {
                                let n = br.bits(7)? as usize + 11;
                                for _ in 0..n {
                                    lens.push(0);
                                }
                            }
                            _ => return Err("inflate: bad code length".to_string()),
                        }
                    }
                    if lens.len() != hlit + hdist {
                        return Err("inflate: code length overflow".to_string());
                    }
                    (Huff::new(&lens[..hlit])?, Huff::new(&lens[hlit..])?)
                };
                loop {
                    let s = lit.decode(&mut br)? as usize;
                    if s < 256 {
                        out.push(s as u8);
                    } else if s == 256 {
                        break;
                    } else {
                        let li = s - 257;
                        if li >= 29 {
                            return Err("inflate: bad length symbol".to_string());
                        }
                        let len = LBASE[li] as usize + br.bits(LEXT[li] as u32)? as usize;
                        let ds = dist.decode(&mut br)? as usize;
                        if ds >= 30 {
                            return Err("inflate: bad distance symbol".to_string());
                        }
                        let d = DBASE[ds] as usize + br.bits(DEXT[ds] as u32)? as usize;
                        if d > out.len() {
                            return Err("inflate: distance too far".to_string());
                        }
                        let start = out.len() - d;
                        for i in 0..len {
                            let b = out[start + i];
                            out.push(b);
                        }
                    }
                }
            }
            _ => return Err("inflate: bad block type".to_string()),
        }
        if last == 1 {
            break;
        }
    }
    Ok(out)
}
