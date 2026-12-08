//! Animated album-art background, a port of Kawarp (MIT © 2026 Better Lyrics), the
//! effect behind better-lyrics-shaders: the blurred cover is domain-warped by two
//! octaves of simplex noise, zoomed, vignetted, saturated and dithered. Tracks
//! crossfade. Everything runs in one pass over a 64×64 texture. The warp is worked out
//! at the corners of a grid and interpolated between them: it changes slowly across the
//! window, and the noise for every pixel of every frame was most of what the window cost
//! the GPU (#752). The same shader is written twice: GLSL for OpenGL, WGSL for wgpu (see
//! renderer.rs).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use eframe::glow::{self, HasContext};

use crate::art::{Art, SIZE};

const FRAGMENT: &str = r#"
precision highp float;
uniform sampler2D u_a;
uniform sampler2D u_b;
uniform float u_blend;
uniform float u_time;
uniform float u_scale;
uniform float u_saturation;
uniform float u_dim;
uniform float u_contrast;
uniform float u_dither;
uniform float u_rotate;
uniform float u_alpha;
uniform vec2 u_resolution;
IN vec2 v_uv;
IN vec2 v_warp;
#if NEW_SHADER_INTERFACE
out vec4 frag_color;
#define FRAG frag_color
#define TEX texture
#else
#define FRAG gl_FragColor
#define TEX texture2D
#endif

float hash(vec3 p) {
  p = fract(p * 0.1031);
  p += dot(p, p.zyx + 31.32);
  return fract((p.x + p.y) * p.z);
}

void main() {
  // Zoom in so warped edges never show the clamp.
  vec2 uv = (v_uv - 0.5) / u_scale + 0.5;
  if (u_rotate != 0.0) {
    float s = sin(u_rotate), k = cos(u_rotate);
    uv = mat2(k, s, -s, k) * (uv - 0.5) + 0.5;
  }
  vec2 w = clamp(uv + v_warp, 0.0, 1.0);

  vec3 color = mix(TEX(u_b, w).rgb, TEX(u_a, w).rgb, u_blend);

  vec2 c = v_uv - 0.5;
  color *= 1.0 - dot(c, c) * 0.3;
  float gray = dot(color, vec3(0.299, 0.587, 0.114));
  color = mix(vec3(gray), color, u_saturation);
  color = (color - 0.5) * u_contrast + 0.5;
  color *= u_dim;
  // Dither to hide banding in the smooth gradients.
  color += (hash(vec3(floor(v_uv * u_resolution), floor(u_time * 30.0))) - 0.5) * u_dither;
  // Premultiplied, as egui blends: under 1 it shows what was painted before it.
  FRAG = vec4(color * u_alpha, u_alpha);
}
"#;

const VERTEX: &str = r#"
uniform float u_time;
uniform float u_intensity;
uniform float u_scale;
uniform float u_rotate;
OUT vec2 v_uv;
OUT vec2 v_warp;

vec3 mod289(vec3 x) { return x - floor(x * (1.0 / 289.0)) * 289.0; }
vec2 mod289(vec2 x) { return x - floor(x * (1.0 / 289.0)) * 289.0; }
vec3 permute(vec3 x) { return mod289(((x * 34.0) + 1.0) * x); }
float snoise(vec2 v) {
  const vec4 C = vec4(0.211324865405187, 0.366025403784439, -0.577350269189626, 0.024390243902439);
  vec2 i = floor(v + dot(v, C.yy));
  vec2 x0 = v - i + dot(i, C.xx);
  vec2 i1 = (x0.x > x0.y) ? vec2(1.0, 0.0) : vec2(0.0, 1.0);
  vec4 x12 = x0.xyxy + C.xxzz;
  x12.xy -= i1;
  i = mod289(i);
  vec3 p = permute(permute(i.y + vec3(0.0, i1.y, 1.0)) + i.x + vec3(0.0, i1.x, 1.0));
  vec3 m = max(0.5 - vec3(dot(x0, x0), dot(x12.xy, x12.xy), dot(x12.zw, x12.zw)), 0.0);
  m = m * m; m = m * m;
  vec3 x = 2.0 * fract(p * C.www) - 1.0;
  vec3 h = abs(x) - 0.5;
  vec3 ox = floor(x + 0.5);
  vec3 a0 = x - ox;
  m *= 1.79284291400159 - 0.85373472095314 * (a0 * a0 + h * h);
  vec3 g;
  g.x = a0.x * x0.x + h.x * x0.y;
  g.yz = a0.yz * x12.xz + h.yz * x12.yw;
  return 130.0 * dot(m, g);
}

void main() {
  // A grid of squares from the vertex index, two triangles each; no vertex buffers needed.
  int k = gl_VertexID % 6;
  int q = gl_VertexID / 6;
  vec2 corner = vec2(float(k == 1 || k == 4 || k == 5), float(k == 2 || k == 3 || k == 5));
  vec2 p = (vec2(float(q % GRID), float(q / GRID)) + corner) / float(GRID);
  // Texture row 0 is the image's top edge, drawn at the top of the rect.
  v_uv = vec2(p.x, 1.0 - p.y);
  // A still background (intensity 0) skips the noise.
  v_warp = vec2(0.0);
  if (u_intensity != 0.0) {
    // The same zoomed and turned position FRAGMENT samples at.
    vec2 uv = (v_uv - 0.5) / u_scale + 0.5;
    if (u_rotate != 0.0) {
      float s = sin(u_rotate), c = cos(u_rotate);
      uv = mat2(c, s, -s, c) * (uv - 0.5) + 0.5;
    }
    float t = u_time * 0.05;
    float centerWeight = 1.0 - smoothstep(0.0, 0.7, length(uv - 0.5));
    float n1 = snoise(uv * 0.35 + vec2(t, t * 0.7));
    float n2 = snoise(uv * 0.35 + vec2(-t * 0.8, t * 0.5) + vec2(50.0, 50.0));
    float n3 = snoise(uv * 0.9 + vec2(t * 1.2, -t) + vec2(100.0, 0.0));
    float n4 = snoise(uv * 0.9 + vec2(-t, t * 1.1) + vec2(0.0, 100.0));
    v_warp = vec2(n1 * 0.65 + n3 * 0.35, n2 * 0.65 + n4 * 0.35) * centerWeight * u_intensity;
  }
  gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
"#;

/// Squares along each side of the grid the warp is worked out on. The warp's finest noise
/// spans about a window's width, so between corners this close it is all but a straight line.
const GRID: u32 = 64;

/// [`VERTEX`] and [`FRAGMENT`] in WGSL, for wgpu; keep the two in step.
const WGSL: &str = r#"
struct U {
  blend: f32,
  time: f32,
  intensity: f32,
  scale: f32,
  saturation: f32,
  dim: f32,
  resolution: vec2<f32>,
  contrast: f32,
  dither: f32,
  rotate: f32,
  alpha: f32,
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var tex_a: texture_2d<f32>;
@group(0) @binding(2) var tex_b: texture_2d<f32>;
@group(0) @binding(3) var samp: sampler;

const GRID: u32 = GRID_SIZEu;

struct VOut {
  @builtin(position) pos: vec4<f32>,
  @location(0) uv: vec2<f32>,
  @location(1) warp: vec2<f32>,
};

fn mod289_3(x: vec3<f32>) -> vec3<f32> { return x - floor(x * (1.0 / 289.0)) * 289.0; }
fn mod289_2(x: vec2<f32>) -> vec2<f32> { return x - floor(x * (1.0 / 289.0)) * 289.0; }
fn permute(x: vec3<f32>) -> vec3<f32> { return mod289_3(((x * 34.0) + 1.0) * x); }
fn snoise(v: vec2<f32>) -> f32 {
  let C = vec4<f32>(0.211324865405187, 0.366025403784439, -0.577350269189626, 0.024390243902439);
  var i = floor(v + dot(v, C.yy));
  let x0 = v - i + dot(i, C.xx);
  var i1 = vec2<f32>(0.0, 1.0);
  if (x0.x > x0.y) { i1 = vec2<f32>(1.0, 0.0); }
  var x12 = x0.xyxy + C.xxzz;
  x12 = vec4<f32>(x12.xy - i1, x12.zw);
  i = mod289_2(i);
  let p = permute(permute(i.y + vec3<f32>(0.0, i1.y, 1.0)) + i.x + vec3<f32>(0.0, i1.x, 1.0));
  var m = max(0.5 - vec3<f32>(dot(x0, x0), dot(x12.xy, x12.xy), dot(x12.zw, x12.zw)), vec3<f32>(0.0));
  m = m * m;
  m = m * m;
  let x = 2.0 * fract(p * C.www) - 1.0;
  let h = abs(x) - 0.5;
  let ox = floor(x + 0.5);
  let a0 = x - ox;
  m = m * (1.79284291400159 - 0.85373472095314 * (a0 * a0 + h * h));
  let g = vec3<f32>(a0.x * x0.x + h.x * x0.y, a0.yz * x12.xz + h.yz * x12.yw);
  return 130.0 * dot(m, g);
}
@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> VOut {
  // The grid of squares from the vertex index, as in VERTEX.
  let k = vi % 6u;
  let q = vi / 6u;
  let corner = vec2<f32>(f32(k == 1u || k == 4u || k == 5u), f32(k == 2u || k == 3u || k == 5u));
  let p = (vec2<f32>(f32(q % GRID), f32(q / GRID)) + corner) / f32(GRID);
  var o: VOut;
  o.uv = vec2<f32>(p.x, 1.0 - p.y);
  o.warp = vec2<f32>(0.0);
  if (u.intensity != 0.0) {
    var uv = (o.uv - 0.5) / u.scale + 0.5;
    if (u.rotate != 0.0) {
      let s = sin(u.rotate);
      let c = cos(u.rotate);
      uv = mat2x2<f32>(c, s, -s, c) * (uv - 0.5) + 0.5;
    }
    let t = u.time * 0.05;
    let centerWeight = 1.0 - smoothstep(0.0, 0.7, length(uv - 0.5));
    let n1 = snoise(uv * 0.35 + vec2<f32>(t, t * 0.7));
    let n2 = snoise(uv * 0.35 + vec2<f32>(-t * 0.8, t * 0.5) + vec2<f32>(50.0, 50.0));
    let n3 = snoise(uv * 0.9 + vec2<f32>(t * 1.2, -t) + vec2<f32>(100.0, 0.0));
    let n4 = snoise(uv * 0.9 + vec2<f32>(-t, t * 1.1) + vec2<f32>(0.0, 100.0));
    o.warp = vec2<f32>(n1 * 0.65 + n3 * 0.35, n2 * 0.65 + n4 * 0.35) * centerWeight * u.intensity;
  }
  o.pos = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
  return o;
}

fn hash(q: vec3<f32>) -> f32 {
  var p = fract(q * 0.1031);
  p = p + dot(p, p.zyx + 31.32);
  return fract((p.x + p.y) * p.z);
}

@fragment
fn fs_main(in: VOut) -> @location(0) vec4<f32> {
  var uv = (in.uv - 0.5) / u.scale + 0.5;
  if (u.rotate != 0.0) {
    let s = sin(u.rotate);
    let k = cos(u.rotate);
    uv = mat2x2<f32>(k, s, -s, k) * (uv - 0.5) + 0.5;
  }
  let w = clamp(uv + in.warp, vec2<f32>(0.0), vec2<f32>(1.0));

  var color = mix(textureSample(tex_b, samp, w).rgb, textureSample(tex_a, samp, w).rgb, u.blend);

  let c = in.uv - 0.5;
  color = color * (1.0 - dot(c, c) * 0.3);
  let gray = dot(color, vec3<f32>(0.299, 0.587, 0.114));
  color = mix(vec3<f32>(gray), color, u.saturation);
  color = (color - 0.5) * u.contrast + 0.5;
  color = color * u.dim;
  color = color + (hash(vec3<f32>(floor(in.uv * u.resolution), floor(u.time * 30.0))) - 0.5) * u.dither;
  return vec4<f32>(color * u.alpha, u.alpha);
}
"#;

pub struct Params {
    pub time: f32,
    /// 0..1 crossfade from the previous texture to the current one.
    pub blend: f32,
    pub intensity: f32,
    pub saturation: f32,
    /// Brightness multiplier (lower behind text-heavy pages).
    pub dim: f32,
    /// Extra zoom (audio-reactive pulse rides on this).
    pub scale: f32,
    pub contrast: f32,
    /// Noise against banding, fractions of full brightness.
    pub dither: f32,
    /// Radians.
    pub rotate: f32,
    /// Under 1, what was painted before shows through (1 replaces it).
    pub alpha: f32,
}

struct Gl {
    program: glow::Program,
    vao: glow::VertexArray,
    tex: [glow::Texture; 2],
    /// Index of the texture holding the current art.
    cur: usize,
    /// Uniform locations, looked up once: u_a, u_b, u_blend, u_time, u_intensity,
    /// u_scale, u_saturation, u_dim, u_resolution, u_contrast, u_dither, u_rotate, u_alpha.
    loc: [Option<glow::UniformLocation>; 13],
}

const UNIFORMS: [&str; 13] = ["u_a", "u_b", "u_blend", "u_time", "u_intensity", "u_scale", "u_saturation", "u_dim", "u_resolution", "u_contrast", "u_dither", "u_rotate", "u_alpha"];

/// The wgpu side, kept in egui-wgpu's callback resources.
struct Wgpu {
    pipeline: wgpu::RenderPipeline,
    tex: [wgpu::Texture; 2],
    /// One for each time the background is drawn in a frame (the page, now playing's layer
    /// and canvas, the sidebar's tint, the bar's cover): every draw's uniforms are written
    /// before any of them is painted, so each needs a buffer of its own.
    draws: Vec<WgpuDraw>,
    /// The next of `draws` to hand out, round and round.
    next: usize,
    cur: usize,
}

struct WgpuDraw {
    uniforms: wgpu::Buffer,
    /// Bind group `i` samples `tex[i]` as the current art and the other as the previous.
    groups: [wgpu::BindGroup; 2],
}

/// More than the background is ever drawn in one frame.
const WGPU_DRAWS: usize = 8;

#[derive(Clone)]
pub struct Background {
    gl: Arc<Mutex<Option<Gl>>>,
    pending: Arc<Mutex<Option<Art>>>,
    /// A video's picture, replacing the current art with no crossfade.
    live: Arc<Mutex<Option<Art>>>,
    /// Drawn through wgpu, whose state lives with the renderer (`gl` stays empty).
    wgpu: bool,
}

impl Background {
    pub fn new_wgpu(rs: &eframe::egui_wgpu::RenderState) -> Self {
        let device = &rs.device;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("background"), source: wgpu::ShaderSource::Wgsl(WGSL.replace("GRID_SIZE", &GRID.to_string()).into()) });
        let texture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                multisampled: false,
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("background"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
                texture(1),
                texture(2),
                wgpu::BindGroupLayoutEntry { binding: 3, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("background"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("background"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_main"), buffers: &[], compilation_options: Default::default() },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState { format: rs.target_format, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
                compilation_options: Default::default(),
            }),
            multiview_mask: None,
            cache: None,
        });
        let tex = [0, 1].map(|_| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("background art"),
                size: wgpu::Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("background"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let views = tex.each_ref().map(|t| t.create_view(&Default::default()));
        let draws = (0..WGPU_DRAWS)
            .map(|_| {
                let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("background uniforms"),
                    size: 48,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                let groups = [0, 1].map(|i| {
                    device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("background"),
                        layout: &layout,
                        entries: &[
                            wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() },
                            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&views[i]) },
                            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&views[i ^ 1]) },
                            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&sampler) },
                        ],
                    })
                });
                WgpuDraw { uniforms, groups }
            })
            .collect();
        // Both slots start with the idle backdrop.
        let idle = crate::art::idle();
        for t in &tex {
            upload_wgpu(&rs.queue, t, &idle);
        }
        rs.renderer.write().callback_resources.insert(Wgpu { pipeline, tex, draws, next: 0, cur: 0 });
        Self { gl: Default::default(), pending: Default::default(), live: Default::default(), wgpu: true }
    }

    pub fn new(gl: &glow::Context) -> anyhow::Result<Self> {
        let version = eframe::egui_glow::ShaderVersion::get(gl);
        let header = format!(
            "{}\n#define NEW_SHADER_INTERFACE {}\n#define GRID {GRID}\n{}\n",
            version.version_declaration(),
            version.is_new_shader_interface() as i32,
            if version.is_new_shader_interface() {
                "#define IN in\n#define OUT out"
            } else {
                "#define IN varying\n#define OUT varying"
            }
        );
        unsafe {
            let program = gl.create_program().map_err(anyhow::Error::msg)?;
            let mut shaders = Vec::new();
            for (kind, src) in [(glow::VERTEX_SHADER, VERTEX), (glow::FRAGMENT_SHADER, FRAGMENT)] {
                let s = gl.create_shader(kind).map_err(anyhow::Error::msg)?;
                gl.shader_source(s, &format!("{header}{src}"));
                gl.compile_shader(s);
                anyhow::ensure!(gl.get_shader_compile_status(s), "shader: {}", gl.get_shader_info_log(s));
                gl.attach_shader(program, s);
                shaders.push(s);
            }
            gl.link_program(program);
            anyhow::ensure!(gl.get_program_link_status(program), "link: {}", gl.get_program_info_log(program));
            for s in shaders {
                gl.detach_shader(program, s);
                gl.delete_shader(s);
            }
            let vao = gl.create_vertex_array().map_err(anyhow::Error::msg)?;
            let mk = || -> anyhow::Result<glow::Texture> {
                let t = gl.create_texture().map_err(anyhow::Error::msg)?;
                gl.bind_texture(glow::TEXTURE_2D, Some(t));
                for (p, v) in [
                    (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                    (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                    (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                    (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
                ] {
                    gl.tex_parameter_i32(glow::TEXTURE_2D, p, v as i32);
                }
                // Its storage, made once: new art only overwrites it (`upload`).
                gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, SIZE as i32, SIZE as i32, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
                Ok(t)
            };
            let tex = [mk()?, mk()?];
            let loc = UNIFORMS.map(|n| gl.get_uniform_location(program, n));
            let this = Self {
                gl: Arc::new(Mutex::new(Some(Gl { program, vao, tex, cur: 0, loc }))),
                pending: Default::default(),
                live: Default::default(),
                wgpu: false,
            };
            // Both slots start with the idle backdrop.
            let idle = crate::art::idle();
            for t in tex {
                upload(gl, t, &idle);
            }
            Ok(this)
        }
    }

    /// Queue new art; it is uploaded on the GL thread at the next paint.
    pub fn set_art(&self, art: Art) {
        *self.pending.lock().unwrap() = Some(art);
    }

    /// Show this in place of the current art right away (a video's picture).
    pub fn set_live(&self, art: Art) {
        *self.live.lock().unwrap() = Some(art);
    }

    pub fn paint(&self, painter: &egui::Painter, rect: egui::Rect, p: Params) {
        if self.wgpu {
            painter.add(eframe::egui_wgpu::Callback::new_paint_callback(rect, WgpuPaint { pending: self.pending.clone(), live: self.live.clone(), rect, p, draw: Default::default() }));
            return;
        }
        let (gl_state, pending, live) = (self.gl.clone(), self.pending.clone(), self.live.clone());
        let cb = eframe::egui_glow::CallbackFn::new(move |info, painter| {
            let gl = painter.gl();
            let mut guard = gl_state.lock().unwrap();
            let Some(s) = guard.as_mut() else { return };
            unsafe {
                if let Some(art) = pending.lock().unwrap().take() {
                    // New art goes into the other slot; the app animates `blend` 0→1.
                    s.cur ^= 1;
                    upload(gl, s.tex[s.cur], &art);
                }
                if let Some(art) = live.lock().unwrap().take() {
                    upload(gl, s.tex[s.cur], &art);
                }
                gl.use_program(Some(s.program));
                gl.bind_vertex_array(Some(s.vao));
                let [a, b, blend, time, intensity, scale, saturation, dim, resolution, contrast, dither, rotate, alpha] = s.loc.each_ref();
                gl.active_texture(glow::TEXTURE0);
                gl.bind_texture(glow::TEXTURE_2D, Some(s.tex[s.cur]));
                gl.uniform_1_i32(a.as_ref(), 0);
                gl.active_texture(glow::TEXTURE1);
                gl.bind_texture(glow::TEXTURE_2D, Some(s.tex[s.cur ^ 1]));
                gl.uniform_1_i32(b.as_ref(), 1);
                gl.active_texture(glow::TEXTURE0);
                gl.uniform_1_f32(blend.as_ref(), p.blend);
                gl.uniform_1_f32(time.as_ref(), p.time);
                gl.uniform_1_f32(intensity.as_ref(), p.intensity);
                gl.uniform_1_f32(scale.as_ref(), p.scale);
                gl.uniform_1_f32(saturation.as_ref(), p.saturation);
                gl.uniform_1_f32(dim.as_ref(), p.dim);
                gl.uniform_1_f32(contrast.as_ref(), p.contrast);
                gl.uniform_1_f32(dither.as_ref(), p.dither);
                gl.uniform_1_f32(rotate.as_ref(), p.rotate);
                gl.uniform_1_f32(alpha.as_ref(), p.alpha);
                let vp = info.viewport_in_pixels();
                gl.uniform_2_f32(resolution.as_ref(), vp.width_px as f32, vp.height_px as f32);
                gl.draw_arrays(glow::TRIANGLES, 0, (GRID * GRID * 6) as i32);
            }
        });
        painter.add(egui::PaintCallback { rect, callback: Arc::new(cb) });
    }

    pub fn destroy(&self, gl: &glow::Context) {
        if let Some(s) = self.gl.lock().unwrap().take() {
            unsafe {
                gl.delete_program(s.program);
                gl.delete_vertex_array(s.vao);
                for t in s.tex {
                    gl.delete_texture(t);
                }
            }
        }
    }
}

struct WgpuPaint {
    pending: Arc<Mutex<Option<Art>>>,
    live: Arc<Mutex<Option<Art>>>,
    rect: egui::Rect,
    p: Params,
    /// Which of `Wgpu::draws` this one's uniforms went into.
    draw: std::sync::atomic::AtomicUsize,
}

impl eframe::egui_wgpu::CallbackTrait for WgpuPaint {
    fn prepare(
        &self,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen: &eframe::egui_wgpu::ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        resources: &mut eframe::egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let Some(s) = resources.get_mut::<Wgpu>() else { return Vec::new() };
        if let Some(art) = self.pending.lock().unwrap().take() {
            // New art goes into the other slot; the app animates `blend` 0→1.
            s.cur ^= 1;
            upload_wgpu(queue, &s.tex[s.cur], &art);
        }
        if let Some(art) = self.live.lock().unwrap().take() {
            upload_wgpu(queue, &s.tex[s.cur], &art);
        }
        let p = &self.p;
        let px = self.rect.size() * screen.pixels_per_point;
        let u = [p.blend, p.time, p.intensity, p.scale, p.saturation, p.dim, px.x, px.y, p.contrast, p.dither, p.rotate, p.alpha];
        let draw = s.next;
        s.next = (s.next + 1) % s.draws.len();
        self.draw.store(draw, std::sync::atomic::Ordering::Relaxed);
        queue.write_buffer(&s.draws[draw].uniforms, 0, &u.iter().flat_map(|f| f.to_ne_bytes()).collect::<Vec<u8>>());
        Vec::new()
    }

    fn paint(&self, _info: egui::PaintCallbackInfo, pass: &mut wgpu::RenderPass<'static>, resources: &eframe::egui_wgpu::CallbackResources) {
        let Some(s) = resources.get::<Wgpu>() else { return };
        pass.set_pipeline(&s.pipeline);
        let draw = &s.draws[self.draw.load(std::sync::atomic::Ordering::Relaxed)];
        pass.set_bind_group(0, &draw.groups[s.cur], &[]);
        pass.draw(0..GRID * GRID * 6, 0..1);
    }
}

fn upload_wgpu(queue: &wgpu::Queue, tex: &wgpu::Texture, art: &Art) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo { texture: tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        &art.rgba,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * SIZE), rows_per_image: Some(SIZE) },
        wgpu::Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: 1 },
    );
}

/// Into the texture's existing storage. Making it anew for each cover (and each frame of
/// a music video's picture) has drivers keep the old storage while frames still in flight
/// use it, which NVIDIA's on Linux may not give back (#107).
unsafe fn upload(gl: &glow::Context, tex: glow::Texture, art: &Art) {
    unsafe {
        gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        gl.tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, SIZE as i32, SIZE as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&art.rgba)));
    }
}

// ------------------------------------------------------------------ frosted glass

/// What's on screen behind a panel, blurred: shrunk to half size, then down and back up a
/// few smaller levels (dual Kawase), and drawn back with rounded corners. Only the panel's
/// own region is touched, at a fraction of its pixels, and nothing runs in a frame that
/// isn't drawn. OpenGL only: wgpu can't read the frame it's in the middle of drawing, so
/// panels there keep their plain tint (see [`glass_ready`]).
const GLASS_VERTEX: &str = r#"
OUT vec2 v_uv;
void main() {
  vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
  v_uv = p;
  gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
"#;

const GLASS_HEAD: &str = r#"
precision highp float;
IN vec2 v_uv;
out vec4 frag_color;
uniform sampler2D u_tex;
uniform vec4 u_src;
uniform vec2 u_step;
// Where a sample may land: its source's region, or for a contained frost the panel's own box.
uniform vec4 u_lim;
vec4 at(vec2 uv) { return texture(u_tex, clamp(uv, u_lim.xy, u_lim.zw)); }
"#;

const GLASS_DOWN: &str = r#"
void main() {
  vec2 uv = mix(u_src.xy, u_src.zw, v_uv);
  vec4 c = at(uv) * 4.0;
  c += at(uv - u_step) + at(uv + u_step);
  c += at(uv + vec2(u_step.x, -u_step.y)) + at(uv - vec2(u_step.x, -u_step.y));
  frag_color = c / 8.0;
}
"#;

const GLASS_UP: &str = r#"
void main() {
  vec2 uv = mix(u_src.xy, u_src.zw, v_uv);
  vec4 c = at(uv + vec2(-u_step.x * 2.0, 0.0));
  c += at(uv + vec2(-u_step.x, u_step.y)) * 2.0;
  c += at(uv + vec2(0.0, u_step.y * 2.0));
  c += at(uv + vec2(u_step.x, u_step.y)) * 2.0;
  c += at(uv + vec2(u_step.x * 2.0, 0.0));
  c += at(uv + vec2(u_step.x, -u_step.y)) * 2.0;
  c += at(uv + vec2(0.0, -u_step.y * 2.0));
  c += at(uv + vec2(-u_step.x, -u_step.y)) * 2.0;
  frag_color = c / 12.0;
}
"#;

const GLASS_SHOW: &str = r#"
uniform vec2 u_size;
uniform float u_radius;
uniform float u_opacity;
uniform float u_saturate;
uniform float u_contrast;
uniform float u_fade;
uniform float u_bright;
uniform float u_feather;
void main() {
  vec3 c = at(mix(u_src.xy, u_src.zw, v_uv)).rgb;
  float gray = dot(c, vec3(0.299, 0.587, 0.114));
  c = mix(vec3(gray), c, u_saturate);
  c = clamp((c - 0.5) * u_contrast + 0.5, 0.0, 1.0);
  c = min(c * u_bright, vec3(1.0));
  vec2 p = (v_uv - 0.5) * u_size;
  vec2 q = abs(p) - u_size * 0.5 + u_radius;
  float d = length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - u_radius;
  float a = clamp(0.5 - d, 0.0, 1.0) * u_opacity;
  // A band fading out downward, over its bottom u_fade px, along a smoothstep so the fade
  // has no visible start or end.
  if (u_fade > 0.0) {
    float t = clamp(v_uv.y * u_size.y / u_fade, 0.0, 1.0);
    a *= t * t * (3.0 - 2.0 * t);
  }
  // And out at its left and right ends, over u_feather px.
  if (u_feather > 0.0) {
    float x = v_uv.x * u_size.x;
    float t = clamp(min(x, u_size.x - x) / u_feather, 0.0, 1.0);
    a *= t * t * (3.0 - 2.0 * t);
  }
  frag_color = vec4(c * a, a);
}
"#;

/// How a surface frosts.
#[derive(Clone, Copy)]
pub struct Frost {
    /// `[blur px, saturation, contrast]`, as a theme gives it.
    pub look: [f32; 3],
    pub radius: f32,
    pub opacity: f32,
    /// Fades out over this many points at the bottom.
    pub fade: f32,
}

/// How a frost differs from the usual one that blurs in what's around its panel too.
#[derive(Clone, Copy, Default)]
struct Edges {
    /// Samples only from inside the panel, its edge pixels repeated past it, so nothing
    /// outside it bleeds in.
    contained: bool,
    /// Fades out at the left and right ends over this many points.
    feather: f32,
}

const LEVELS: usize = 6;

struct GlassProgram {
    program: glow::Program,
    tex: Option<glow::UniformLocation>,
    src: Option<glow::UniformLocation>,
    lim: Option<glow::UniformLocation>,
    step: Option<glow::UniformLocation>,
}

struct GlassGl {
    down: GlassProgram,
    up: GlassProgram,
    show: GlassProgram,
    /// u_size, u_radius, u_opacity, u_saturate, u_contrast, u_fade, u_bright, u_feather.
    show_loc: [Option<glow::UniformLocation>; 8],
    vao: glow::VertexArray,
    fbo: glow::Framebuffer,
    tex: [glow::Texture; LEVELS],
    /// The window's size the textures were made for.
    size: [i32; 2],
}

static GLASS: OnceLock<Mutex<Option<GlassGl>>> = OnceLock::new();
static GLASS_ON: AtomicBool = AtomicBool::new(true);

/// Settings › Appearance: frosted panels on or off.
pub fn set_glass_on(on: bool) {
    GLASS_ON.store(on, Ordering::Relaxed);
}

/// Whether panels are really frosted now. If not, they stay opaque enough to read over
/// what's behind them.
pub fn glass_ready() -> bool {
    GLASS_ON.load(Ordering::Relaxed) && GLASS.get().is_some_and(|g| g.lock().unwrap().is_some())
}

/// Make the programs. Failing only leaves panels with their plain tint.
pub fn install_glass(gl: &glow::Context) {
    if std::env::var_os("YTM_NO_GLASS").is_some() {
        return;
    }
    match make_glass(gl) {
        Ok(g) => {
            let _ = GLASS.set(Mutex::new(Some(g)));
        }
        Err(e) => log::warn!("frosted glass unavailable: {e:#}"),
    }
}

pub fn destroy_glass(gl: &glow::Context) {
    if let Some(g) = GLASS.get().and_then(|g| g.lock().unwrap().take()) {
        unsafe {
            gl.delete_program(g.down.program);
            gl.delete_program(g.up.program);
            gl.delete_program(g.show.program);
            gl.delete_vertex_array(g.vao);
            gl.delete_framebuffer(g.fbo);
            for t in g.tex {
                gl.delete_texture(t);
            }
        }
    }
}

fn make_glass(gl: &glow::Context) -> anyhow::Result<GlassGl> {
    let version = eframe::egui_glow::ShaderVersion::get(gl);
    anyhow::ensure!(version.is_new_shader_interface(), "needs a newer OpenGL");
    let header = format!("{}\n#define IN in\n#define OUT out\n", version.version_declaration());
    unsafe {
        let program = |frag: &str| -> anyhow::Result<GlassProgram> {
            let p = gl.create_program().map_err(anyhow::Error::msg)?;
            let mut shaders = Vec::new();
            for (kind, src) in [(glow::VERTEX_SHADER, format!("{header}{GLASS_VERTEX}")), (glow::FRAGMENT_SHADER, format!("{header}{GLASS_HEAD}{frag}"))] {
                let s = gl.create_shader(kind).map_err(anyhow::Error::msg)?;
                gl.shader_source(s, &src);
                gl.compile_shader(s);
                anyhow::ensure!(gl.get_shader_compile_status(s), "glass shader: {}", gl.get_shader_info_log(s));
                gl.attach_shader(p, s);
                shaders.push(s);
            }
            gl.link_program(p);
            anyhow::ensure!(gl.get_program_link_status(p), "glass link: {}", gl.get_program_info_log(p));
            for s in shaders {
                gl.detach_shader(p, s);
                gl.delete_shader(s);
            }
            Ok(GlassProgram { program: p, tex: gl.get_uniform_location(p, "u_tex"), src: gl.get_uniform_location(p, "u_src"), lim: gl.get_uniform_location(p, "u_lim"), step: gl.get_uniform_location(p, "u_step") })
        };
        let (down, up, show) = (program(GLASS_DOWN)?, program(GLASS_UP)?, program(GLASS_SHOW)?);
        let show_loc = ["u_size", "u_radius", "u_opacity", "u_saturate", "u_contrast", "u_fade", "u_bright", "u_feather"].map(|n| gl.get_uniform_location(show.program, n));
        let vao = gl.create_vertex_array().map_err(anyhow::Error::msg)?;
        let fbo = gl.create_framebuffer().map_err(anyhow::Error::msg)?;
        let mut tex = Vec::new();
        for _ in 0..LEVELS {
            let t = gl.create_texture().map_err(anyhow::Error::msg)?;
            gl.bind_texture(glow::TEXTURE_2D, Some(t));
            for (p, v) in [(glow::TEXTURE_MIN_FILTER, glow::LINEAR), (glow::TEXTURE_MAG_FILTER, glow::LINEAR), (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE)] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, p, v as i32);
            }
            tex.push(t);
        }
        Ok(GlassGl { down, up, show, show_loc, vao, fbo, tex: tex.try_into().map_err(|_| anyhow::anyhow!("textures"))?, size: [0, 0] })
    }
}

/// Frost what's already been drawn behind `rect`. Does nothing when glass isn't available.
pub fn frost(painter: &egui::Painter, rect: egui::Rect, f: Frost) {
    frost_bright(painter, rect, f, 1.0);
}

/// `frost` that blurs only what's inside `rect`, its edge pixels repeated past it, so what's
/// beside the panel doesn't smear in. With `feather` points, it also fades out at its left
/// and right ends.
pub fn frost_contained(painter: &egui::Painter, rect: egui::Rect, f: Frost, feather: f32) {
    frost_with(painter, rect, f, 1.0, Edges { contained: true, feather });
}

/// `frost`, with `brightness()` in the filter too.
pub fn frost_bright(painter: &egui::Painter, rect: egui::Rect, f: Frost, bright: f32) {
    frost_with(painter, rect, f, bright, Edges::default());
}

fn frost_with(painter: &egui::Painter, rect: egui::Rect, f: Frost, bright: f32, edges: Edges) {
    if f.opacity <= 0.0 || f.look[0] <= 0.0 || !glass_ready() {
        return;
    }
    let cb = eframe::egui_glow::CallbackFn::new(move |info, painter| {
        let gl = painter.gl();
        let Some(lock) = GLASS.get() else { return };
        let mut guard = lock.lock().unwrap();
        let Some(g) = guard.as_mut() else { return };
        unsafe { draw_frost(gl, g, &info, f, bright, edges) };
    });
    painter.add(egui::PaintCallback { rect, callback: Arc::new(cb) });
}

unsafe fn draw_frost(gl: &glow::Context, g: &mut GlassGl, info: &egui::PaintCallbackInfo, f: Frost, bright: f32, edges: Edges) {
    unsafe {
        let [sw, sh] = info.screen_size_px.map(|v| v as i32);
        if sw <= 0 || sh <= 0 {
            return;
        }
        if g.size != [sw, sh] {
            // Textures follow the window: half, a quarter, ... of it. Under 2 MB at 1080p.
            g.size = [sw, sh];
            for (i, t) in g.tex.iter().enumerate() {
                gl.bind_texture(glow::TEXTURE_2D, Some(*t));
                gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, (sw >> (i + 1)).max(1), (sh >> (i + 1)).max(1), 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
            }
        }
        let vp = info.viewport_in_pixels();
        let sigma = (f.look[0] * info.pixels_per_point).max(1.0);
        // Each level about doubles the blur; the sample distance covers what's in between.
        let n = ((sigma / 1.5).log2().ceil() as i32).clamp(1, LEVELS as i32 - 1) as usize;
        let offset = (sigma / (1.5 * (1u32 << (n - 1)) as f32)).clamp(0.6, 2.0);
        let pad = if edges.contained { 0 } else { (sigma * 2.5) as i32 + (2 << n) };
        // The region to read, with room around it so its edges have something to blur with,
        // on a grid so every level lines up.
        let snap = 1 << n;
        let x0 = ((vp.left_px - pad).max(0) / snap) * snap;
        let y0 = ((vp.from_bottom_px - pad).max(0) / snap) * snap;
        let x1 = (((vp.left_px + vp.width_px + pad).min(sw) + snap - 1) / snap * snap).min(sw);
        let y1 = (((vp.from_bottom_px + vp.height_px + pad).min(sh) + snap - 1) / snap * snap).min(sh);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        // Level `i`'s region and its texture's size.
        let lv = |i: usize| (x0 >> (i + 1), y0 >> (i + 1), (x1 >> (i + 1)).max((x0 >> (i + 1)) + 1), (y1 >> (i + 1)).max((y0 >> (i + 1)) + 1));
        let tex_size = |i: usize| ((sw >> (i + 1)).max(1) as f32, (sh >> (i + 1)).max(1) as f32);
        let src_box = |i: usize| {
            let (a, b, c, d) = lv(i);
            let (w, h) = tex_size(i);
            [a as f32 / w, b as f32 / h, c as f32 / w, d as f32 / h]
        };
        // Where level `i`'s samples may land. Usually its whole region; contained, the panel's
        // box in it, taken in to the middle of its edge texels so none of what's outside is
        // mixed in.
        let lim = |i: usize| {
            if !edges.contained {
                return src_box(i);
            }
            let s = (2u32 << i) as f32;
            let (w, h) = tex_size(i);
            let inset = |lo: i32, hi: i32| {
                let (lo, hi) = (lo as f32 / s + 0.5, hi as f32 / s - 0.5);
                if lo <= hi { (lo, hi) } else { ((lo + hi) / 2.0, (lo + hi) / 2.0) }
            };
            let (xl, xh) = inset(vp.left_px.max(0), (vp.left_px + vp.width_px).min(sw));
            let (yl, yh) = inset(vp.from_bottom_px.max(0), (vp.from_bottom_px + vp.height_px).min(sh));
            [xl / w, yl / h, xh / w, yh / h]
        };
        gl.disable(glow::SCISSOR_TEST);
        gl.disable(glow::BLEND);
        gl.bind_vertex_array(Some(g.vao));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(g.fbo));
        gl.framebuffer_texture_2d(glow::DRAW_FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(g.tex[0]), 0);
        let (a, b, c, d) = lv(0);
        gl.blit_framebuffer(x0, y0, x1, y1, a, b, c, d, glow::COLOR_BUFFER_BIT, glow::LINEAR);
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(g.fbo));
        let set = |p: &GlassProgram, src: [f32; 4], lim: [f32; 4], step: [f32; 2]| {
            gl.use_program(Some(p.program));
            gl.uniform_1_i32(p.tex.as_ref(), 0);
            gl.uniform_4_f32(p.src.as_ref(), src[0], src[1], src[2], src[3]);
            gl.uniform_4_f32(p.lim.as_ref(), lim[0], lim[1], lim[2], lim[3]);
            gl.uniform_2_f32(p.step.as_ref(), step[0], step[1]);
        };
        // Down...
        for i in 1..n {
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(g.tex[i]), 0);
            let (a, b, c, d) = lv(i);
            gl.viewport(a, b, c - a, d - b);
            gl.bind_texture(glow::TEXTURE_2D, Some(g.tex[i - 1]));
            let (w, h) = tex_size(i - 1);
            set(&g.down, src_box(i - 1), lim(i - 1), [offset / w, offset / h]);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
        }
        // ... and back up.
        for i in (0..n.saturating_sub(1)).rev() {
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(g.tex[i]), 0);
            let (a, b, c, d) = lv(i);
            gl.viewport(a, b, c - a, d - b);
            gl.bind_texture(glow::TEXTURE_2D, Some(g.tex[i + 1]));
            let (w, h) = tex_size(i + 1);
            set(&g.up, src_box(i + 1), lim(i + 1), [offset * 0.5 / w, offset * 0.5 / h]);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
        }
        // Onto the frame, in the panel's shape.
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        gl.enable(glow::BLEND);
        gl.enable(glow::SCISSOR_TEST);
        let clip = info.clip_rect_in_pixels();
        gl.scissor(clip.left_px, clip.from_bottom_px, clip.width_px, clip.height_px);
        gl.viewport(vp.left_px, vp.from_bottom_px, vp.width_px, vp.height_px);
        gl.bind_texture(glow::TEXTURE_2D, Some(g.tex[0]));
        // The part of level 0 that's under the panel.
        let (w, h) = tex_size(0);
        let src = [vp.left_px as f32 * 0.5 / w, vp.from_bottom_px as f32 * 0.5 / h, (vp.left_px + vp.width_px) as f32 * 0.5 / w, (vp.from_bottom_px + vp.height_px) as f32 * 0.5 / h];
        set(&g.show, src, if edges.contained { lim(0) } else { src }, [0.0, 0.0]);
        let ppp = info.pixels_per_point;
        let [size, radius, opacity, saturate, contrast, fade, brightness, feather] = g.show_loc.each_ref();
        gl.uniform_2_f32(size.as_ref(), vp.width_px as f32, vp.height_px as f32);
        gl.uniform_1_f32(radius.as_ref(), (f.radius * ppp).min(vp.width_px.min(vp.height_px) as f32 / 2.0));
        gl.uniform_1_f32(opacity.as_ref(), f.opacity.clamp(0.0, 1.0));
        gl.uniform_1_f32(saturate.as_ref(), f.look[1]);
        gl.uniform_1_f32(contrast.as_ref(), f.look[2]);
        gl.uniform_1_f32(fade.as_ref(), f.fade * ppp);
        gl.uniform_1_f32(brightness.as_ref(), bright);
        gl.uniform_1_f32(feather.as_ref(), edges.feather * ppp);
        gl.draw_arrays(glow::TRIANGLES, 0, 3);
    }
}

// ------------------------------------------------------------------ 3D spinning vinyl

const VINYL_VERTEX: &str = r#"
void main() {
  vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
  gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
"#;

const VINYL_FRAGMENT: &str = r#"
precision highp float;
uniform vec2 u_center;
uniform float u_radius;
uniform float u_angle;
uniform float u_cover;
uniform float u_alpha;
uniform float u_overlay;
uniform float u_ridges;
uniform float u_refraction;
#if NEW_SHADER_INTERFACE
out vec4 frag_color;
#define FRAG frag_color
#else
#define FRAG gl_FragColor
#endif

void main() {
  vec2 dxy = (gl_FragCoord.xy - u_center) / max(u_radius, 1.0);
  // Flip Y so top-left lighting matches egui's top-down screen coordinates.
  dxy.y = -dxy.y;
  float r = length(dxy);
  float px = 1.0 / max(u_radius, 1.0);
  float disc_mask = 1.0 - smoothstep(1.0 - 1.5 * px, 1.0 + 0.5 * px, r);
  if (disc_mask <= 0.001) {
    FRAG = vec4(0.0);
    return;
  }
  if (u_overlay > 0.5 && r > u_cover + 1.5 * px) {
    FRAG = vec4(0.0);
    return;
  }

  float phi = atan(dxy.y, dxy.x);
  float rot_phi = phi - u_angle;
  vec2 radial = dxy / max(r, 1e-4);
  vec2 tangent = vec2(-radial.y, radial.x);

  float rim_in = 0.958;
  float dead_out = mix(min(u_cover + 0.055, rim_in - 0.05), min(u_cover + 0.010, rim_in - 0.03), smoothstep(0.35, 0.70, u_cover));
  float outer_groove = smoothstep(dead_out - 0.006, dead_out + 0.008, r)
    * (1.0 - smoothstep(rim_in - 0.008, rim_in + 0.006, r));
  float inner_groove = smoothstep(0.06, 0.14, r) * (1.0 - smoothstep(u_cover - 1.5 * px, u_cover + 0.5 * px, r));
  float groove_mask = (u_overlay > 0.5) ? inner_groove : outer_groove;
  float rim_mask = smoothstep(rim_in - 0.006, rim_in + 0.008, r);

  // Separate track bands across the vinyl with smooth divider rings.
  float tb = clamp((r - 0.10) / max(rim_in - 0.10, 0.01), 0.0, 1.0);
  float g1 = 1.0 - 0.85 * exp(-pow((tb - 0.24) / 0.013, 2.0));
  float g2 = 1.0 - 0.85 * exp(-pow((tb - 0.48) / 0.013, 2.0));
  float g3 = 1.0 - 0.85 * exp(-pow((tb - 0.72) / 0.013, 2.0));
  float g4 = 1.0 - 0.85 * exp(-pow((tb - 0.90) / 0.013, 2.0));
  float track_env = g1 * g2 * g3 * g4;

  // Macro 3D ridges + screen-derivative band-limited micro-grooves to prevent moire aliasing.
#if NEW_SHADER_INTERFACE
  float dr = max(fwidth(r), px);
#else
  float dr = px;
#endif
  float dphi = px / max(r, 0.04);
  float ang5 = 1.0 - smoothstep(0.20, 0.42, dphi * 5.0 * 0.15915494);
  float ang9 = 1.0 - smoothstep(0.20, 0.42, dphi * 9.0 * 0.15915494);
  float ang11 = 1.0 - smoothstep(0.20, 0.42, dphi * 11.0 * 0.15915494);

  float warp = 0.26 * sin(rot_phi * 2.0 + r * 11.0)
    + 0.16 * sin(rot_phi * 5.0 - r * 19.0) * ang5
    + 0.08 * cos(rot_phi * 9.0 + r * 31.0) * ang9;
  float phase_macro = (r * 44.0 + rot_phi * 0.15915494) * 6.2831853 + warp;
  float fade_macro = 1.0 - smoothstep(0.26, 0.52, dr * 44.0);
  float micro_cycles = clamp(u_radius * 0.19, 58.0, 140.0);
  float fade_micro = 1.0 - smoothstep(0.22, 0.45, dr * micro_cycles);
  float phase_micro = (r * micro_cycles + rot_phi * 0.31830989) * 6.2831853 + warp * 0.5;

  float h_macro = 0.5 + 0.5 * sin(phase_macro) * fade_macro;
  float slope_macro = cos(phase_macro) * fade_macro;
  float slope_micro = cos(phase_micro) * fade_micro;
  float ridge_slope = (slope_macro * 0.70 + slope_micro * 0.32) * track_env * u_ridges;

  // Outer black rim bevel profile: inner step into the grooves and rounded outer lip.
  float rim_t = clamp((r - rim_in) / (1.0 - rim_in), 0.0, 1.0);
  float rim_slope = smoothstep(0.35, 0.95, rim_t) * 0.88
    - sin(clamp(rim_t / 0.24, 0.0, 1.0) * 3.14159265) * 0.44;

  // Lead-out spiral shimmer in the narrow band around the cover art.
  float fade_dead = 1.0 - smoothstep(0.24, 0.48, dr * 26.0);
  float dead_mask = smoothstep(u_cover - 0.004, u_cover + 0.008, r) * (1.0 - outer_groove) * (1.0 - rim_mask);
  float dead_slope = cos((r * 26.0 + rot_phi * 0.15915494) * 6.2831853) * 0.14 * dead_mask * fade_dead * u_ridges;

  float grain = 0.048 * u_ridges * (
    cos(rot_phi * 5.0 + r * 22.0) * ang5
    + 0.55 * cos(rot_phi * 11.0 - r * 36.0) * ang11
  );
  float total_radial = mix(rim_slope, ridge_slope * 0.48 + (r - 0.58) * 0.06, groove_mask) + dead_slope;
  vec3 N = normalize(vec3(radial * total_radial + tangent * (grain * groove_mask), 1.0));

  vec3 L1 = normalize(vec3(-0.56, -0.62, 0.55));
  vec3 L2 = normalize(vec3(0.56, 0.62, 0.48));
  vec3 V = vec3(0.0, 0.0, 1.0);
  vec3 H1 = normalize(L1 + V);
  vec3 H2 = normalize(L2 + V);

  // Anisotropic bow-tie specular cones across the grooved vinyl.
  vec2 axis1 = normalize(vec2(-0.56, -0.62));
  float aniso = abs(dot(radial, axis1));
  float bow_broad = pow(aniso, 3.0);
  float bow_tight = pow(aniso, 11.0);
  float shimmer = 0.72
    + 0.18 * sin(rot_phi * 4.0 + r * 15.0) * ang5
    + 0.20 * pow(0.5 + 0.5 * cos(rot_phi * 11.0 - r * 24.0), 3.0) * ang11;

  float spec1 = pow(max(dot(N, H1), 0.0), 20.0);
  float spec2 = pow(max(dot(N, H2), 0.0), 16.0);
  float crisp = pow(max(dot(N, H1), 0.0), 40.0);

  float shine = (bow_broad * 0.24 + bow_tight * 0.48) * shimmer * (0.35 + 0.65 * spec1)
    + spec1 * 0.28 + spec2 * 0.16 + crisp * 0.34;

  // Grating refraction: spectral rainbow bands that shift across the 3D ridges while rotating.
  float grate = dot(radial, axis1) * 2.1
    + r * 4.8
    + 0.42 * sin(rot_phi * 3.0 + r * 11.0)
    + 0.20 * cos(rot_phi * 7.0 - r * 18.0)
    + ridge_slope * 0.30;
  vec3 prism = 0.5 + 0.5 * cos(6.2831853 * (grate + vec3(0.0, 0.33, 0.67)));
  float refract_env = groove_mask * (0.28 + 0.72 * track_env) * (bow_broad * 0.55 + bow_tight * 0.45) * (0.45 + 0.55 * spec1);

  if (u_overlay > 0.5) {
    // Embossed 3D groove troughs + rotating specular shine & rainbow refraction over the cover art.
    float trough_dim = (1.0 - h_macro) * 0.11 * groove_mask * track_env * u_ridges;
    float shine_scale = mix(0.06, 0.26, u_ridges);
    vec3 highlight = (vec3(0.92, 0.95, 1.0) * shine * shine_scale + prism * refract_env * (0.24 * u_refraction)) * groove_mask;
    float a = clamp(trough_dim, 0.0, 0.25) * u_alpha;
    FRAG = vec4(highlight * u_alpha, a);
    return;
  }

  float ndotl1 = max(dot(N, L1), 0.0);
  float ndotl2 = max(dot(N, L2), 0.0);
  float ao = mix(1.0, mix(1.0, 0.68 + 0.32 * h_macro * track_env, u_ridges), groove_mask);

  vec3 base = vec3(0.018, 0.018, 0.023) * ao
    + vec3(0.036, 0.038, 0.045) * (ndotl1 * 0.85 + ndotl2 * 0.35) * ao;
  // Deep glossy black outer rim.
  base = mix(base, vec3(0.010, 0.010, 0.013), rim_mask);

  float rim_glint = rim_mask * (pow(max(dot(N, H1), 0.0), 34.0) * 0.36 + pow(max(dot(N, H2), 0.0), 26.0) * 0.18);
  float label_shadow = mix(0.62, 1.0, smoothstep(u_cover, u_cover + 0.016, r));

  vec3 color = base * label_shadow
    + vec3(0.92, 0.95, 1.0) * (shine * (1.0 - 0.85 * rim_mask) + rim_glint)
    + prism * refract_env * (0.42 * u_refraction);
  color = clamp(color, 0.0, 1.0);

  float a = disc_mask * u_alpha;
  FRAG = vec4(color * a, a);
}
"#;

const VINYL_WGSL: &str = r#"
struct VinylU {
  center: vec2<f32>,
  radius: f32,
  angle: f32,
  cover: f32,
  alpha: f32,
  overlay: f32,
  ridges: f32,
  refraction: f32,
  pad0: f32,
  pad1: f32,
  pad2: f32,
};
@group(0) @binding(0) var<uniform> u: VinylU;

@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
  let p = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
  return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
  let dxy = (pos.xy - u.center) / max(u.radius, 1.0);
  let r = length(dxy);
  let px = 1.0 / max(u.radius, 1.0);
  let disc_mask = 1.0 - smoothstep(1.0 - 1.5 * px, 1.0 + 0.5 * px, r);
  if (disc_mask <= 0.001) {
    return vec4<f32>(0.0);
  }
  if (u.overlay > 0.5 && r > u.cover + 1.5 * px) {
    return vec4<f32>(0.0);
  }

  let phi = atan2(dxy.y, dxy.x);
  let rot_phi = phi - u.angle;
  let radial = dxy / max(r, 1e-4);
  let tangent = vec2<f32>(-radial.y, radial.x);

  let rim_in = 0.958;
  let dead_out = mix(min(u.cover + 0.055, rim_in - 0.05), min(u.cover + 0.010, rim_in - 0.03), smoothstep(0.35, 0.70, u.cover));
  let outer_groove = smoothstep(dead_out - 0.006, dead_out + 0.008, r)
    * (1.0 - smoothstep(rim_in - 0.008, rim_in + 0.006, r));
  let inner_groove = smoothstep(0.06, 0.14, r) * (1.0 - smoothstep(u.cover - 1.5 * px, u.cover + 0.5 * px, r));
  var groove_mask = outer_groove;
  if (u.overlay > 0.5) {
    groove_mask = inner_groove;
  }
  let rim_mask = smoothstep(rim_in - 0.006, rim_in + 0.008, r);

  let tb = clamp((r - 0.10) / max(rim_in - 0.10, 0.01), 0.0, 1.0);
  let g1 = 1.0 - 0.85 * exp(-pow((tb - 0.24) / 0.013, 2.0));
  let g2 = 1.0 - 0.85 * exp(-pow((tb - 0.48) / 0.013, 2.0));
  let g3 = 1.0 - 0.85 * exp(-pow((tb - 0.72) / 0.013, 2.0));
  let g4 = 1.0 - 0.85 * exp(-pow((tb - 0.90) / 0.013, 2.0));
  let track_env = g1 * g2 * g3 * g4;

  let dr = max(fwidth(r), px);
  let dphi = px / max(r, 0.04);
  let ang5 = 1.0 - smoothstep(0.20, 0.42, dphi * 5.0 * 0.15915494);
  let ang9 = 1.0 - smoothstep(0.20, 0.42, dphi * 9.0 * 0.15915494);
  let ang11 = 1.0 - smoothstep(0.20, 0.42, dphi * 11.0 * 0.15915494);

  let warp = 0.26 * sin(rot_phi * 2.0 + r * 11.0)
    + 0.16 * sin(rot_phi * 5.0 - r * 19.0) * ang5
    + 0.08 * cos(rot_phi * 9.0 + r * 31.0) * ang9;
  let phase_macro = (r * 44.0 + rot_phi * 0.15915494) * 6.2831853 + warp;
  let fade_macro = 1.0 - smoothstep(0.26, 0.52, dr * 44.0);
  let micro_cycles = clamp(u.radius * 0.19, 58.0, 140.0);
  let fade_micro = 1.0 - smoothstep(0.22, 0.45, dr * micro_cycles);
  let phase_micro = (r * micro_cycles + rot_phi * 0.31830989) * 6.2831853 + warp * 0.5;

  let h_macro = 0.5 + 0.5 * sin(phase_macro) * fade_macro;
  let slope_macro = cos(phase_macro) * fade_macro;
  let slope_micro = cos(phase_micro) * fade_micro;
  let ridge_slope = (slope_macro * 0.70 + slope_micro * 0.32) * track_env * u.ridges;

  let rim_t = clamp((r - rim_in) / (1.0 - rim_in), 0.0, 1.0);
  let rim_slope = smoothstep(0.35, 0.95, rim_t) * 0.88
    - sin(clamp(rim_t / 0.24, 0.0, 1.0) * 3.14159265) * 0.44;

  let fade_dead = 1.0 - smoothstep(0.24, 0.48, dr * 26.0);
  let dead_mask = smoothstep(u.cover - 0.004, u.cover + 0.008, r) * (1.0 - outer_groove) * (1.0 - rim_mask);
  let dead_slope = cos((r * 26.0 + rot_phi * 0.15915494) * 6.2831853) * 0.14 * dead_mask * fade_dead * u.ridges;

  let grain = 0.048 * u.ridges * (
    cos(rot_phi * 5.0 + r * 22.0) * ang5
    + 0.55 * cos(rot_phi * 11.0 - r * 36.0) * ang11
  );
  let total_radial = mix(rim_slope, ridge_slope * 0.48 + (r - 0.58) * 0.06, groove_mask) + dead_slope;
  let N = normalize(vec3<f32>(radial * total_radial + tangent * (grain * groove_mask), 1.0));

  let L1 = normalize(vec3<f32>(-0.56, -0.62, 0.55));
  let L2 = normalize(vec3<f32>(0.56, 0.62, 0.48));
  let V = vec3<f32>(0.0, 0.0, 1.0);
  let H1 = normalize(L1 + V);
  let H2 = normalize(L2 + V);

  let axis1 = normalize(vec2<f32>(-0.56, -0.62));
  let aniso = abs(dot(radial, axis1));
  let bow_broad = pow(aniso, 3.0);
  let bow_tight = pow(aniso, 11.0);
  let shimmer = 0.72
    + 0.18 * sin(rot_phi * 4.0 + r * 15.0) * ang5
    + 0.20 * pow(0.5 + 0.5 * cos(rot_phi * 11.0 - r * 24.0), 3.0) * ang11;

  let spec1 = pow(max(dot(N, H1), 0.0), 20.0);
  let spec2 = pow(max(dot(N, H2), 0.0), 16.0);
  let crisp = pow(max(dot(N, H1), 0.0), 40.0);

  let shine = (bow_broad * 0.24 + bow_tight * 0.48) * shimmer * (0.35 + 0.65 * spec1)
    + spec1 * 0.28 + spec2 * 0.16 + crisp * 0.34;

  let grate = dot(radial, axis1) * 2.1
    + r * 4.8
    + 0.42 * sin(rot_phi * 3.0 + r * 11.0)
    + 0.20 * cos(rot_phi * 7.0 - r * 18.0)
    + ridge_slope * 0.30;
  let prism = 0.5 + 0.5 * cos(6.2831853 * (grate + vec3<f32>(0.0, 0.33, 0.67)));
  let refract_env = groove_mask * (0.28 + 0.72 * track_env) * (bow_broad * 0.55 + bow_tight * 0.45) * (0.45 + 0.55 * spec1);

  if (u.overlay > 0.5) {
    let trough_dim = (1.0 - h_macro) * 0.11 * groove_mask * track_env * u.ridges;
    let shine_scale = mix(0.06, 0.26, u.ridges);
    let highlight = (vec3<f32>(0.92, 0.95, 1.0) * shine * shine_scale + prism * refract_env * (0.24 * u.refraction)) * groove_mask;
    let a = clamp(trough_dim, 0.0, 0.25) * u.alpha;
    return vec4<f32>(highlight * u.alpha, a);
  }

  let ndotl1 = max(dot(N, L1), 0.0);
  let ndotl2 = max(dot(N, L2), 0.0);
  let ao = mix(1.0, mix(1.0, 0.68 + 0.32 * h_macro * track_env, u.ridges), groove_mask);

  var base = vec3<f32>(0.018, 0.018, 0.023) * ao
    + vec3<f32>(0.036, 0.038, 0.045) * (ndotl1 * 0.85 + ndotl2 * 0.35) * ao;
  base = mix(base, vec3<f32>(0.010, 0.010, 0.013), rim_mask);

  let rim_glint = rim_mask * (pow(max(dot(N, H1), 0.0), 34.0) * 0.36 + pow(max(dot(N, H2), 0.0), 26.0) * 0.18);
  let label_shadow = mix(0.62, 1.0, smoothstep(u.cover, u.cover + 0.016, r));

  var color = base * label_shadow
    + vec3<f32>(0.92, 0.95, 1.0) * (shine * (1.0 - 0.85 * rim_mask) + rim_glint)
    + prism * refract_env * (0.42 * u.refraction);
  color = clamp(color, vec3<f32>(0.0), vec3<f32>(1.0));

  let a = disc_mask * u.alpha;
  return vec4<f32>(color * a, a);
}
"#;

#[derive(Clone, Copy)]
pub struct VinylParams {
    pub center: egui::Pos2,
    pub radius: f32,
    pub angle: f32,
    pub cover_frac: f32,
    pub alpha: f32,
    pub overlay: bool,
    pub ridges: f32,
    pub refraction: f32,
}

struct VinylGl {
    program: glow::Program,
    vao: glow::VertexArray,
    /// u_center, u_radius, u_angle, u_cover, u_alpha, u_overlay, u_ridges, u_refraction.
    loc: [Option<glow::UniformLocation>; 8],
}

static VINYL_GL: OnceLock<Mutex<Option<VinylGl>>> = OnceLock::new();
static VINYL_WGPU: AtomicBool = AtomicBool::new(false);

struct WgpuVinyl {
    pipeline: wgpu::RenderPipeline,
    draws: Vec<(wgpu::Buffer, wgpu::BindGroup)>,
    next: usize,
}

struct WgpuVinylPaint {
    p: VinylParams,
    draw: std::sync::atomic::AtomicUsize,
}

impl eframe::egui_wgpu::CallbackTrait for WgpuVinylPaint {
    fn prepare(
        &self,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen: &eframe::egui_wgpu::ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        resources: &mut eframe::egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let Some(s) = resources.get_mut::<WgpuVinyl>() else { return Vec::new() };
        let ppp = screen.pixels_per_point;
        let overlay = if self.p.overlay { 1.0 } else { 0.0 };
        let u = [self.p.center.x * ppp, self.p.center.y * ppp, self.p.radius * ppp, self.p.angle, self.p.cover_frac, self.p.alpha, overlay, self.p.ridges, self.p.refraction, 0.0, 0.0, 0.0];
        let draw = s.next;
        s.next = (s.next + 1) % s.draws.len();
        self.draw.store(draw, Ordering::Relaxed);
        queue.write_buffer(&s.draws[draw].0, 0, &u.iter().flat_map(|f| f.to_ne_bytes()).collect::<Vec<u8>>());
        Vec::new()
    }

    fn paint(&self, _info: egui::PaintCallbackInfo, pass: &mut wgpu::RenderPass<'static>, resources: &eframe::egui_wgpu::CallbackResources) {
        let Some(s) = resources.get::<WgpuVinyl>() else { return };
        pass.set_pipeline(&s.pipeline);
        pass.set_bind_group(0, &s.draws[self.draw.load(Ordering::Relaxed)].1, &[]);
        pass.draw(0..3, 0..1);
    }
}

pub fn install_vinyl(gl: &glow::Context) {
    let version = eframe::egui_glow::ShaderVersion::get(gl);
    let header = format!("{}\n#define NEW_SHADER_INTERFACE {}\n", version.version_declaration(), version.is_new_shader_interface() as i32);
    let made = unsafe {
        (|| -> anyhow::Result<VinylGl> {
            let p = gl.create_program().map_err(anyhow::Error::msg)?;
            let mut shaders = Vec::new();
            for (kind, src) in [(glow::VERTEX_SHADER, format!("{header}{VINYL_VERTEX}")), (glow::FRAGMENT_SHADER, format!("{header}{VINYL_FRAGMENT}"))] {
                let s = gl.create_shader(kind).map_err(anyhow::Error::msg)?;
                gl.shader_source(s, &src);
                gl.compile_shader(s);
                anyhow::ensure!(gl.get_shader_compile_status(s), "vinyl shader: {}", gl.get_shader_info_log(s));
                gl.attach_shader(p, s);
                shaders.push(s);
            }
            gl.link_program(p);
            anyhow::ensure!(gl.get_program_link_status(p), "vinyl link: {}", gl.get_program_info_log(p));
            for s in shaders {
                gl.detach_shader(p, s);
                gl.delete_shader(s);
            }
            let vao = gl.create_vertex_array().map_err(anyhow::Error::msg)?;
            let loc = ["u_center", "u_radius", "u_angle", "u_cover", "u_alpha", "u_overlay", "u_ridges", "u_refraction"].map(|n| gl.get_uniform_location(p, n));
            Ok(VinylGl { program: p, vao, loc })
        })()
    };
    match made {
        Ok(v) => {
            let _ = VINYL_GL.set(Mutex::new(Some(v)));
        }
        Err(e) => log::warn!("vinyl shader unavailable: {e:#}"),
    }
}

pub fn install_vinyl_wgpu(rs: &eframe::egui_wgpu::RenderState) {
    let device = &rs.device;
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("vinyl"), source: wgpu::ShaderSource::Wgsl(VINYL_WGSL.into()) });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("vinyl"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        }],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("vinyl"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("vinyl"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_main"), buffers: &[], compilation_options: Default::default() },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_main"),
            targets: &[Some(wgpu::ColorTargetState { format: rs.target_format, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
            compilation_options: Default::default(),
        }),
        multiview_mask: None,
        cache: None,
    });
    let draws = (0..8)
        .map(|_| {
            let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("vinyl uniforms"),
                size: 48,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("vinyl"),
                layout: &layout,
                entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() }],
            });
            (uniforms, group)
        })
        .collect();
    rs.renderer.write().callback_resources.insert(WgpuVinyl { pipeline, draws, next: 0 });
    VINYL_WGPU.store(true, Ordering::Relaxed);
}

pub fn destroy_vinyl(gl: &glow::Context) {
    if let Some(v) = VINYL_GL.get().and_then(|v| v.lock().unwrap().take()) {
        unsafe {
            gl.delete_program(v.program);
            gl.delete_vertex_array(v.vao);
        }
    }
}

/// Draw the 3D grooved vinyl disc with black outer rim, shine, and diffraction refraction.
/// Returns `false` if no vinyl shader is available so the caller can fall back to strokes.
pub fn paint_vinyl(painter: &egui::Painter, rect: egui::Rect, p: VinylParams) -> bool {
    let clipped = rect.intersect(painter.clip_rect());
    if !clipped.is_positive() {
        return true;
    }
    if VINYL_WGPU.load(Ordering::Relaxed) {
        painter.add(eframe::egui_wgpu::Callback::new_paint_callback(clipped, WgpuVinylPaint { p, draw: Default::default() }));
        return true;
    }
    if !VINYL_GL.get().is_some_and(|v| v.lock().unwrap().is_some()) {
        return false;
    }
    let cb = eframe::egui_glow::CallbackFn::new(move |info, painter| {
        let gl = painter.gl();
        let Some(lock) = VINYL_GL.get() else { return };
        let guard = lock.lock().unwrap();
        let Some(v) = guard.as_ref() else { return };
        let ppp = info.pixels_per_point;
        let sh = info.screen_size_px[1] as f32;
        unsafe {
            gl.use_program(Some(v.program));
            gl.bind_vertex_array(Some(v.vao));
            let [center, radius, angle, cover, alpha, overlay, ridges, refraction] = v.loc.each_ref();
            gl.uniform_2_f32(center.as_ref(), p.center.x * ppp, sh - p.center.y * ppp);
            gl.uniform_1_f32(radius.as_ref(), p.radius * ppp);
            gl.uniform_1_f32(angle.as_ref(), p.angle);
            gl.uniform_1_f32(cover.as_ref(), p.cover_frac);
            gl.uniform_1_f32(alpha.as_ref(), p.alpha);
            gl.uniform_1_f32(overlay.as_ref(), if p.overlay { 1.0 } else { 0.0 });
            gl.uniform_1_f32(ridges.as_ref(), p.ridges);
            gl.uniform_1_f32(refraction.as_ref(), p.refraction);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
        }
    });
    painter.add(egui::PaintCallback { rect: clipped, callback: Arc::new(cb) });
    true
}
