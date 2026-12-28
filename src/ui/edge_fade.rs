//! Fading what's drawn out over the edges of a view instead of cutting it off there: the
//! lyrics at the top and bottom, a shelf's cards at the sides. The shapes themselves are
//! dimmed, so it works over any background, a see-through window's included.

use std::sync::Arc;

use egui::epaint::text::RowVisuals;
use egui::epaint::{Tessellator, TextShape, Vertex};
use egui::layers::ShapeIdx;
use egui::{Mesh, Pos2, Rect, Shape};

/// Geometry crossing an edge zone is sliced into thin bands along the edge, each dimmed by
/// its own distance from it, so the fade is smooth and reaches zero exactly at the edge
/// (per-vertex alpha alone interpolates across a glyph and leaves a visible cut).
#[derive(Clone, Copy)]
pub(super) struct EdgeFade {
    /// The way it fades: 0 across, 1 down.
    pub axis: usize,
    /// Where the view starts and ends that way.
    pub range: [f32; 2],
    /// How far in from each end it fades, in points; at 0, that end doesn't.
    pub zones: [f32; 2],
    /// How thick a band is at most, in points.
    pub band: f32,
}

impl EdgeFade {
    /// How much of a point `v` along the axis shows, 0 to 1.
    pub fn k(&self, v: f32) -> f32 {
        let s = |d: f32, zone: f32| {
            if zone <= 0.0 {
                return 1.0;
            }
            let x = (d / zone).clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        };
        s(v - self.range[0], self.zones[0]) * s(self.range[1] - v, self.zones[1])
    }

    /// Dims everything painted on `layer` since `from`. Only what reaches into an edge zone
    /// is turned into triangles; the rest is left as it is.
    pub fn apply(&self, ctx: &egui::Context, layer: egui::LayerId, from: ShapeIdx) {
        if self.zones == [0.0; 2] {
            return;
        }
        // No discs from the font atlas and its text in texels: an atlas that grows later in
        // the frame would leave coordinates worked out here pointing at other glyphs.
        let mut tess = Tessellator::new(ctx.pixels_per_point(), ctx.options(|o| o.tessellation_options), [1, 1], Vec::new());
        ctx.graphics_mut(|g| {
            let list = g.entry(layer);
            for i in from.0..list.next_idx().0 {
                list.mutate_shape(ShapeIdx(i), |c| self.shape(&mut c.shape, &mut tess));
            }
        });
    }

    fn shape(&self, shape: &mut Shape, tess: &mut Tessellator) {
        match shape {
            // The GPU's own drawing can't be cut up: who paints it asks `k`.
            Shape::Noop | Shape::Callback(_) => return,
            Shape::Vec(v) => return v.iter_mut().for_each(|s| self.shape(s, tess)),
            _ => {}
        }
        if !self.touches(shape.visual_bounding_rect()) {
            return;
        }
        match shape {
            Shape::Mesh(m) => *m = Arc::new(self.mesh(m)),
            Shape::Text(t) => self.text(t, tess),
            other => {
                let mut mesh = Mesh::default();
                tess.tessellate_shape(std::mem::replace(other, Shape::Noop), &mut mesh);
                *other = Shape::mesh(self.mesh(&mesh));
            }
        }
    }

    /// Whether any of `bounds` is in an edge zone, its soft edge included.
    fn touches(&self, bounds: Rect) -> bool {
        let (lo, hi) = (bounds.min[self.axis] - 1.0, bounds.max[self.axis] + 1.0);
        let ([start, end], [a, b]) = (self.range, self.zones);
        (a > 0.0 && lo < start + a && hi > start) || (b > 0.0 && hi > end - b && lo < end)
    }

    /// Stays text, its glyphs cut up and colored in a single row: see [`Self::apply`].
    fn text(&self, t: &mut TextShape, tess: &mut Tessellator) {
        let mut mesh = Mesh::default();
        tess.tessellate_text(t, &mut mesh);
        let mesh = self.mesh(&mesh);
        let galley = Arc::make_mut(&mut t.galley);
        galley.rows.truncate(1);
        let Some(placed) = galley.rows.first_mut() else { return };
        placed.pos = Pos2::ZERO;
        galley.mesh_bounds = mesh.calc_bounds();
        (galley.num_vertices, galley.num_indices) = (mesh.vertices.len(), mesh.indices.len());
        let row = Arc::make_mut(&mut placed.row);
        row.glyphs.clear();
        row.visuals = RowVisuals { mesh_bounds: galley.mesh_bounds, mesh, ..Default::default() };
        *t = TextShape::new(Pos2::ZERO, t.galley.clone(), t.fallback_color);
    }

    pub fn mesh(&self, m: &Mesh) -> Mesh {
        let axis = self.axis;
        let ([start, end], [za, zb]) = (self.range, self.zones);
        // An end that doesn't fade doesn't cut either.
        let first = if za > 0.0 { start } else { f32::NEG_INFINITY };
        let last = if zb > 0.0 { end } else { f32::INFINITY };
        let mut cuts = Vec::new();
        for (a, b) in [(start, start + za), (end - zb, end)] {
            if b > a {
                let n = ((b - a) / self.band).ceil().max(1.0) as usize;
                cuts.extend((0..=n).map(|i| a + (b - a) * i as f32 / n as f32));
            }
        }
        // Zones that meet in a narrow view have their cuts mixed.
        cuts.sort_by(f32::total_cmp);
        let lerp = |a: &Vertex, b: &Vertex, t: f32| Vertex {
            pos: a.pos + (b.pos - a.pos) * t,
            uv: a.uv + (b.uv - a.uv) * t,
            color: a.color.lerp_to_gamma(b.color, t),
        };
        // The part of a polygon on one side of a line across the axis.
        let clip = |poly: &[Vertex], at: f32, keep_after: bool, kept: &mut Vec<Vertex>| {
            let inside = |v: &Vertex| if keep_after { v.pos[axis] >= at } else { v.pos[axis] <= at };
            kept.clear();
            for i in 0..poly.len() {
                let (a, b) = (&poly[i], &poly[(i + 1) % poly.len()]);
                if inside(a) {
                    kept.push(*a);
                }
                if inside(a) != inside(b) {
                    kept.push(lerp(a, b, (at - a.pos[axis]) / (b.pos[axis] - a.pos[axis])));
                }
            }
        };
        let mut out = Mesh::with_texture(m.texture_id);
        let (mut ats, mut after, mut piece): (Vec<f32>, Vec<Vertex>, Vec<Vertex>) = (Vec::new(), Vec::new(), Vec::new());
        for tri in m.indices.as_chunks::<3>().0 {
            let poly = [m.vertices[tri[0] as usize], m.vertices[tri[1] as usize], m.vertices[tri[2] as usize]];
            let lo = poly.iter().map(|v| v.pos[axis]).fold(f32::INFINITY, f32::min);
            let hi = poly.iter().map(|v| v.pos[axis]).fold(f32::NEG_INFINITY, f32::max);
            if hi <= first || lo >= last {
                continue;
            }
            // Clear of both edge zones: nothing to cut or dim.
            if lo >= first + za && hi <= last - zb {
                let base = out.vertices.len() as u32;
                out.vertices.extend_from_slice(&poly);
                out.indices.extend([base, base + 1, base + 2]);
                continue;
            }
            ats.clear();
            ats.push(lo.max(first));
            ats.extend(cuts.iter().copied().filter(|&c| c > lo && c < hi));
            ats.push(hi.min(last));
            for w in ats.windows(2) {
                clip(&poly, w[0], true, &mut after);
                clip(&after, w[1], false, &mut piece);
                if piece.len() < 3 {
                    continue;
                }
                let base = out.vertices.len() as u32;
                out.vertices.extend(piece.iter().map(|v| Vertex { color: v.color.gamma_multiply(self.k(v.pos[axis])), ..*v }));
                for i in 1..piece.len() as u32 - 1 {
                    out.indices.extend([base, base + i, base + i + 1]);
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Color32, TextureId, pos2, vec2};

    /// The view is 0 to 300 across, its last 80 points fading.
    const FADE: EdgeFade = EdgeFade { axis: 0, range: [0.0, 300.0], zones: [0.0, 80.0], band: 4.0 };

    fn tess() -> Tessellator {
        Tessellator::new(1.5, Default::default(), [1, 1], Vec::new())
    }

    #[test]
    fn fades_to_nothing_exactly_at_the_edge() {
        assert_eq!((FADE.k(-20.0), FADE.k(0.0), FADE.k(220.0)), (1.0, 1.0, 1.0));
        assert_eq!((FADE.k(260.0), FADE.k(300.0), FADE.k(310.0)), (0.5, 0.0, 0.0));
    }

    #[test]
    fn a_cover_fades_across_itself_and_keeps_its_picture() {
        let rect = Rect::from_min_size(pos2(200.0, 10.0), vec2(176.0, 176.0));
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let tint = Color32::from_rgba_premultiplied(200, 100, 50, 200);
        let tex = TextureId::User(7);
        let mut shape = egui::epaint::RectShape::filled(rect, 8.0, tint).with_texture(tex, uv).into();
        FADE.shape(&mut shape, &mut tess());
        let Shape::Mesh(m) = shape else { panic!("still {shape:?}") };
        assert_eq!(m.texture_id, tex);
        assert!(m.is_valid() && !m.is_empty());
        for v in &m.vertices {
            assert!(v.pos.x <= 300.01, "past the edge: {v:?}");
            // Inside the soft outline: the tint, as dim as its place says, over the same
            // part of the picture as before.
            if rect.shrink(4.0).contains(v.pos) {
                let want = tint.gamma_multiply(FADE.k(v.pos.x));
                assert!(v.color.to_array().iter().zip(want.to_array()).all(|(a, b)| a.abs_diff(b) <= 2), "{v:?}, not {want:?}");
                assert!((v.uv.x - (v.pos.x - rect.left()) / rect.width()).abs() < 0.01, "{v:?}");
            }
        }
    }

    #[test]
    fn what_no_edge_zone_reaches_is_left_alone() {
        for x in [-30.0, 100.0, 320.0] {
            let was: Shape = egui::epaint::RectShape::filled(Rect::from_min_size(pos2(x, 0.0), vec2(100.0, 50.0)), 8.0, Color32::RED).into();
            let mut now = was.clone();
            FADE.shape(&mut now, &mut tess());
            assert_eq!(was, now, "at {x}");
        }
    }

    #[test]
    fn text_fades_within_its_glyphs() {
        let ctx = egui::Context::default();
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert("inter".into(), Arc::new(egui::FontData::from_static(include_bytes!("../../assets/fonts/Inter-Regular.ttf"))));
        fonts.families.insert(egui::FontFamily::Proportional, vec!["inter".into()]);
        ctx.set_fonts(fonts);
        ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let galley = ui.painter().layout_no_wrap("A title that runs past the edge".into(), egui::FontId::proportional(20.0), Color32::PLACEHOLDER);
            let mut tess = Tessellator::new(ctx.pixels_per_point(), Default::default(), [1, 1], Vec::new());
            let mut shape = Shape::Text(TextShape::new(pos2(195.0, 10.0), galley, Color32::WHITE));
            let (mut was, mut now) = (Mesh::default(), Mesh::default());
            tess.tessellate_shape(shape.clone(), &mut was);
            FADE.shape(&mut shape, &mut tess);
            assert!(matches!(shape, Shape::Text(_)));
            tess.tessellate_shape(shape, &mut now);
            // As though it had been cut up as triangles in the first place.
            assert_eq!(now, FADE.mesh(&was));
            // One glyph lies across the edge, others before the fade.
            assert!(now.vertices.iter().any(|v| v.color.a() == 0) && now.vertices.iter().any(|v| v.color.a() == 255));
        });
        out.textures_delta.clear();
    }
}
