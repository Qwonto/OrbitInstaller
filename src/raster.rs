// Fixed-coordinate, CPU-only renderer. UI and tests use the exact same pixels.
// Paint is invalidated on interaction; the idle window has no animation loop.
use super::ui::{H, View, W};
use egui::{ColorImage, Context, ImageData, Pos2, Rect, TextureId, epaint, pos2, vec2};
use std::collections::HashMap;

const KNOT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/knot.rgba"));
fn rgb(r: f32, g: f32, b: f32) -> u32 {
    u32::from_be_bytes([0, r as u8, g as u8, b as u8])
}
fn background() -> Vec<u32> {
    let mut surface = vec![0x12141bu32; W * H];
    for y in 0..H {
        for x in 0..345 {
            let dx = x as f32 - 171.;
            let dy = y as f32 - 282.;
            let r = dx.hypot(dy);
            let glow = (-r * r / 28000.).exp();
            let top = (-((dx + 130.).powi(2) + (dy + 208.).powi(2)) / 57000.).exp();
            let accent = (-((dx - 85.).powi(2) + (dy - 120.).powi(2)) / 13000.).exp();
            let grain = (((x * 13371337) ^ (y * 1299709) ^ (x * y * 173)).wrapping_mul(1234567)
                & 255) as f32
                / 255.
                - 0.5;
            let ring = ([147., 174., 213.]
                .into_iter()
                .map(|rr: f32| ((rr - r).abs().min(1.0) - 1.).abs())
                .sum::<f32>())
                * 13.;
            let dxg = grain * 3. + ring;
            surface[x + y * W] = rgb(
                9. + 23. * glow + 10. * top + 11. * accent + dxg,
                15. + 45. * glow + 16. * top + 1. * accent + dxg,
                26. + 81. * glow + 24. * top + 38. * accent + dxg,
            );
        }
    }
    let mut seed = 10_104u64;
    for _ in 0..142 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        let x = (seed >> 32) as usize % 342;
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        let y = (seed >> 32) as usize % H;
        let m = 43. + ((seed >> 24) & 63) as f32;
        surface[y * W + x] = rgb(m * 0.68, m * 0.8, m);
    }
    for y in 0..304 {
        for x in 0..304 {
            let pos = 4 * (y * 304 + x);
            let bg = &mut surface[(y + 126) * W + x + 20];
            let [_, r, g, b] = bg.to_be_bytes();
            let a = KNOT[pos + 3] as f32 / 255.;
            *bg = rgb(
                r as f32 * (1. - a) + KNOT[pos] as f32 * a,
                g as f32 * (1. - a) + KNOT[pos + 1] as f32 * a,
                b as f32 * (1. - a) + KNOT[pos + 2] as f32 * a,
            );
        }
    }
    surface
}

pub struct Renderer {
    ctx: Context,
    atlas: HashMap<TextureId, ColorImage>,
    back: Vec<u32>,
    pub pixels: Vec<u32>,
}
impl Renderer {
    pub fn new() -> Self {
        Self {
            ctx: Context::default(),
            atlas: HashMap::new(),
            back: background(),
            pixels: vec![0; W * H],
        }
    }
    pub fn render(&mut self, view: &View) {
        self.pixels.copy_from_slice(&self.back);
        let canvas = Rect::from_min_size(Pos2::ZERO, vec2(W as f32, H as f32));
        let mut out = self.ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(canvas),
                ..Default::default()
            },
            |ui| {
                view.paint(ui.painter());
            },
        );
        for (id, delta) in out.textures_delta.set.drain(..) {
            let ImageData::Color(img) = delta.image;
            if let Some([x0, y0]) = delta.pos {
                if let Some(image) = self.atlas.get_mut(&id) {
                    let stride = image.width();
                    for y in 0..img.height() {
                        let j = x0 + (y + y0) * stride;
                        image.pixels[j..j + img.width()]
                            .copy_from_slice(&img.pixels[y * img.width()..(y + 1) * img.width()]);
                    }
                }
            } else {
                self.atlas.insert(id, (*img).clone());
            }
        }
        for clipped in self.ctx.tessellate(out.shapes, out.pixels_per_point) {
            let clip = clipped.clip_rect.intersect(canvas);
            if !clip.is_positive() {
                continue;
            }
            let epaint::Primitive::Mesh(mesh) = clipped.primitive else {
                continue;
            };
            let Some(tex) = self.atlas.get(&mesh.texture_id) else {
                continue;
            };
            for indices in mesh.indices.chunks_exact(3) {
                triangle(
                    &mut self.pixels,
                    clip,
                    tex,
                    mesh.vertices[indices[0] as usize],
                    mesh.vertices[indices[1] as usize],
                    mesh.vertices[indices[2] as usize],
                );
            }
        }
        for id in out.textures_delta.free {
            self.atlas.remove(&id);
        }
    }
}

fn triangle(
    surface: &mut [u32],
    clip: Rect,
    tex: &ColorImage,
    a: epaint::Vertex,
    b: epaint::Vertex,
    c: epaint::Vertex,
) {
    let rect = Rect::from_two_pos(a.pos, b.pos)
        .union(Rect::from_two_pos(c.pos, c.pos))
        .intersect(clip);
    if !rect.is_positive() {
        return;
    }
    let d = b.pos - a.pos;
    let e = c.pos - a.pos;
    let det = d.x * e.y - d.y * e.x;
    if det.abs() < 1e-6 {
        return;
    }
    let ac = a.color.to_array();
    let bc = b.color.to_array();
    let cc = c.color.to_array();
    let solid = a.color == b.color
        && b.color == c.color
        && a.uv == b.uv
        && b.uv == c.uv
        && a.uv == epaint::WHITE_UV;
    let base = u32::from_be_bytes([0, ac[0], ac[1], ac[2]]);
    for y in rect.min.y.floor() as usize..(rect.max.y.ceil() as usize).min(H) {
        for x in rect.min.x.floor() as usize..(rect.max.x.ceil() as usize).min(W) {
            let p = pos2(x as f32 + 0.5, y as f32 + 0.5) - a.pos;
            let u = (p.x * e.y - p.y * e.x) / det;
            let v = (p.y * d.x - p.x * d.y) / det;
            let w = 1. - u - v;
            if u < -0.00001 || v < -0.00001 || w < -0.00001 {
                continue;
            }
            let pixel = &mut surface[y * W + x];
            if solid && ac[3] == 255 {
                *pixel = base;
                continue;
            }
            let uv = a.uv.to_vec2() * w + b.uv.to_vec2() * u + c.uv.to_vec2() * v;
            let sx = ((uv.x * tex.width() as f32) as usize).min(tex.width() - 1);
            let sy = ((uv.y * tex.height() as f32) as usize).min(tex.height() - 1);
            let sample = tex.pixels[sx + sy * tex.width()].to_array();
            let comp = |i: usize| {
                ((ac[i] as f32 * w + bc[i] as f32 * u + cc[i] as f32 * v) * sample[i] as f32) / 255.
            };
            let factor = 1. - comp(3) / 255.;
            let [_, r, g, b] = pixel.to_be_bytes();
            *pixel = rgb(
                comp(0) + factor * r as f32,
                comp(1) + factor * g as f32,
                comp(2) + factor * b as f32,
            );
        }
    }
}

#[cfg(test)]
impl Renderer {
    pub fn write_png(&self, path: &str) {
        let file = std::fs::File::create(path).unwrap();
        let mut writer = png::Encoder::new(file, W as u32, H as u32);
        writer.set_color(png::ColorType::Rgb);
        writer.set_depth(png::BitDepth::Eight);
        let bytes: Vec<_> = self
            .pixels
            .iter()
            .flat_map(|x| {
                let [_, r, g, b] = x.to_be_bytes();
                [r, g, b]
            })
            .collect();
        writer
            .write_header()
            .unwrap()
            .write_image_data(&bytes)
            .unwrap();
    }
}
