//! Shapes drawn into a picture without the GPU, for saving what the window shows as a PNG
//! (the Recap's share cards). Shapes are tessellated the way egui does it, then each
//! triangle is filled here, blending as egui's renderers do: premultiplied colors in
//! gamma space, the vertex color times the texture's.

use std::collections::HashMap;

use egui::epaint::{ClippedPrimitive, ClippedShape, Primitive, TessellationOptions, Tessellator, Vertex};
use egui::{Color32, ColorImage, Rect, Shape, TextureId};

/// Draw `shapes`, laid out one point to a pixel, into a `width × height` picture over
/// `background`. `textures` has the font atlas (`TextureId::default()`) and every picture
/// the shapes use; a missing one draws as plain white, as egui's would. The font atlas
/// also has the small circles it draws faster.
pub fn render(width: u32, height: u32, background: Color32, shapes: Vec<Shape>, textures: &HashMap<TextureId, ColorImage>, atlas: Option<&egui::epaint::TextureAtlas>) -> image::RgbaImage {
    let font_size = textures.get(&TextureId::default()).map_or([1, 1], |t| t.size);
    let mut tessellator = Tessellator::new(1.0, TessellationOptions::default(), font_size, atlas.map(|a| a.prepared_discs()).unwrap_or_default());
    let screen = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width as f32, height as f32));
    let clipped = shapes.into_iter().map(|shape| ClippedShape::new(screen, shape)).collect();
    let primitives = tessellator.tessellate_shapes(clipped);
    let mut canvas = Canvas::new(width as usize, height as usize, background);
    for p in &primitives {
        canvas.primitive(p, textures);
    }
    canvas.into_image()
}

struct Canvas {
    width: usize,
    height: usize,
    /// Premultiplied, 0 to 1, in gamma space.
    px: Vec<[f32; 4]>,
}

impl Canvas {
    fn new(width: usize, height: usize, background: Color32) -> Self {
        let bg = rgba(background);
        Self { width, height, px: vec![bg; width * height] }
    }

    fn primitive(&mut self, p: &ClippedPrimitive, textures: &HashMap<TextureId, ColorImage>) {
        let Primitive::Mesh(mesh) = &p.primitive else { return };
        let texture = textures.get(&mesh.texture_id);
        let clip = p.clip_rect.intersect(Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(self.width as f32, self.height as f32)));
        if !clip.is_positive() {
            return;
        }
        for tri in mesh.indices.as_chunks::<3>().0 {
            let v = |i: u32| &mesh.vertices[i as usize];
            self.triangle([v(tri[0]), v(tri[1]), v(tri[2])], texture, clip);
        }
    }

    fn triangle(&mut self, v: [&Vertex; 3], texture: Option<&ColorImage>, clip: Rect) {
        let [a, b, c] = v.map(|v| v.pos);
        let area = edge(a, b, c);
        if area.abs() < 1e-8 {
            return;
        }
        let x0 = a.x.min(b.x).min(c.x).max(clip.min.x).floor() as usize;
        let y0 = a.y.min(b.y).min(c.y).max(clip.min.y).floor() as usize;
        let x1 = (a.x.max(b.x).max(c.x).min(clip.max.x).ceil() as usize).min(self.width);
        let y1 = (a.y.max(b.y).max(c.y).min(clip.max.y).ceil() as usize).min(self.height);
        // Either winding: the weights are divided by the signed area.
        let inv = 1.0 / area;
        // Pixels exactly on an edge two triangles share are filled by one of them only, so
        // a see-through fill doesn't come out darker along its seams.
        let owns = |p: egui::Pos2, q: egui::Pos2| {
            let (dx, dy) = ((q.x - p.x) * inv.signum(), (q.y - p.y) * inv.signum());
            dy > 0.0 || (dy == 0.0 && dx < 0.0)
        };
        let edges = [owns(b, c), owns(c, a), owns(a, b)];
        let colors = v.map(|v| rgba(v.color));
        for y in y0..y1 {
            // Only the stretch of the row that's inside: a circle is slivers right across it,
            // each a sliver of its own bounds. A pixel more at each end, for rounding.
            let (mut from, mut to) = (x0 as f32, x1 as f32);
            for (p, q) in [(b, c), (c, a), (a, b)] {
                let row = egui::pos2(0.5, y as f32 + 0.5);
                let (w, step) = (edge(p, q, row) * inv, (p.y - q.y) * inv);
                if step > 0.0 {
                    from = from.max(-w / step - 1.0);
                } else if step < 0.0 {
                    to = to.min(-w / step + 2.0);
                }
            }
            for x in from as usize..to.max(0.0) as usize {
                let p = egui::pos2(x as f32 + 0.5, y as f32 + 0.5);
                let w = [edge(b, c, p) * inv, edge(c, a, p) * inv, edge(a, b, p) * inv];
                if w.iter().zip(edges).any(|(&w, owned)| w < 0.0 || (w == 0.0 && !owned)) {
                    continue;
                }
                let mut src = [0.0f32; 4];
                for (i, s) in src.iter_mut().enumerate() {
                    *s = w[0] * colors[0][i] + w[1] * colors[1][i] + w[2] * colors[2][i];
                }
                if let Some(tex) = texture {
                    let u = w[0] * v[0].uv.x + w[1] * v[1].uv.x + w[2] * v[2].uv.x;
                    let t = w[0] * v[0].uv.y + w[1] * v[1].uv.y + w[2] * v[2].uv.y;
                    let texel = sample(tex, u, t);
                    for i in 0..4 {
                        src[i] *= texel[i];
                    }
                }
                let dst = &mut self.px[y * self.width + x];
                let keep = 1.0 - src[3].clamp(0.0, 1.0);
                for i in 0..4 {
                    dst[i] = (src[i] + dst[i] * keep).clamp(0.0, 1.0);
                }
            }
        }
    }

    fn into_image(self) -> image::RgbaImage {
        let mut out = image::RgbaImage::new(self.width as u32, self.height as u32);
        for (o, p) in out.pixels_mut().zip(&self.px) {
            // PNG keeps colors unpremultiplied.
            let a = p[3];
            let un = |c: f32| if a > 0.0 { (c / a * 255.0).round().clamp(0.0, 255.0) as u8 } else { 0 };
            *o = image::Rgba([un(p[0]), un(p[1]), un(p[2]), (a * 255.0).round() as u8]);
        }
        out
    }
}

fn edge(a: egui::Pos2, b: egui::Pos2, p: egui::Pos2) -> f32 {
    (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)
}

fn rgba(c: Color32) -> [f32; 4] {
    let [r, g, b, a] = c.to_array();
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a as f32 / 255.0]
}

/// Bilinear, clamped at the edges, as egui's linear textures sample.
fn sample(tex: &ColorImage, u: f32, v: f32) -> [f32; 4] {
    let [w, h] = tex.size;
    if w == 0 || h == 0 {
        return [1.0; 4];
    }
    let x = (u * w as f32 - 0.5).clamp(0.0, (w - 1) as f32);
    let y = (v * h as f32 - 0.5).clamp(0.0, (h - 1) as f32);
    let (x0, y0) = (x.floor() as usize, y.floor() as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let at = |x: usize, y: usize| rgba(tex.pixels[y * w + x]);
    let (p00, p10, p01, p11) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
    let mut out = [0.0; 4];
    for i in 0..4 {
        let top = p00[i] + (p10[i] - p00[i]) * fx;
        let bottom = p01[i] + (p11[i] - p01[i]) * fx;
        out[i] = top + (bottom - top) * fy;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, vec2};

    fn at(img: &image::RgbaImage, x: u32, y: u32) -> [u8; 4] {
        img.get_pixel(x, y).0
    }

    #[test]
    fn fills_shapes_over_the_background() {
        let shapes = vec![Shape::rect_filled(Rect::from_min_size(pos2(10.0, 10.0), vec2(20.0, 20.0)), 0.0, Color32::from_rgb(200, 40, 10))];
        let img = render(40, 40, Color32::from_rgb(0, 0, 255), shapes, &HashMap::new(), None);
        assert_eq!(img.dimensions(), (40, 40));
        assert_eq!(at(&img, 2, 2), [0, 0, 255, 255]);
        assert_eq!(at(&img, 20, 20), [200, 40, 10, 255]);
        // A curved edge between pixels is feathered, not stepped. (Rectangles are snapped
        // to whole pixels, so theirs come out crisp, as on screen.)
        let round = vec![Shape::circle_filled(pos2(20.0, 20.0), 10.3, Color32::WHITE)];
        let img = render(40, 40, Color32::BLACK, round, &HashMap::new(), None);
        let edge = at(&img, 9, 20);
        assert!(edge[0] > 0 && edge[0] < 255, "{edge:?}");
    }

    #[test]
    fn see_through_fills_blend_without_seams() {
        let half = Color32::from_black_alpha(128);
        let shapes = vec![Shape::rect_filled(Rect::from_min_size(pos2(0.0, 0.0), vec2(40.0, 40.0)), 0.0, half)];
        let img = render(40, 40, Color32::WHITE, shapes, &HashMap::new(), None);
        // The rectangle is two triangles; along their shared diagonal it's no darker.
        assert_eq!(at(&img, 20, 20), at(&img, 5, 30));
        assert!((at(&img, 20, 20)[0] as i32 - 127).abs() <= 1);
    }

    #[test]
    fn textures_are_sampled_and_tinted() {
        let mut tex = ColorImage::filled([2, 1], Color32::RED);
        tex.pixels[1] = Color32::GREEN;
        let textures = HashMap::from([(TextureId::User(1), tex)]);
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(40.0, 20.0));
        let shapes = vec![Shape::image(TextureId::User(1), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE)];
        let img = render(40, 20, Color32::BLACK, shapes, &textures, None);
        assert_eq!(at(&img, 2, 10), [255, 0, 0, 255]);
        assert_eq!(at(&img, 37, 10), [0, 255, 0, 255]);
    }

    #[test]
    fn text_comes_out_of_the_font_atlas() {
        let mut fonts = egui::epaint::text::Fonts::new(egui::epaint::text::TextOptions::default(), egui::FontDefinitions::default());
        let galley = fonts.with_pixels_per_point(1.0).layout_no_wrap("Aeri".into(), egui::FontId::proportional(24.0), Color32::WHITE);
        let shapes = vec![Shape::galley(pos2(4.0, 4.0), galley, Color32::WHITE)];
        let textures = HashMap::from([(TextureId::default(), fonts.image())]);
        let img = render(80, 40, Color32::BLACK, shapes, &textures, Some(fonts.texture_atlas()));
        let lit = img.pixels().filter(|p| p.0[0] > 128).count();
        assert!(lit > 40, "only {lit} pixels of text");
        assert_eq!(at(&img, 78, 38), [0, 0, 0, 255]);
    }
}
