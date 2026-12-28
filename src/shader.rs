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
uniform float u_dim_b;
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

vec3 grade(vec3 color, float vignette) {
  color *= vignette;
  float gray = dot(color, vec3(0.299, 0.587, 0.114));
  color = mix(vec3(gray), color, u_saturation);
  return (color - 0.5) * u_contrast + 0.5;
}

void main() {
  // Zoom in so warped edges never show the clamp.
  vec2 uv = (v_uv - 0.5) / u_scale + 0.5;
  if (u_rotate != 0.0) {
    float s = sin(u_rotate), k = cos(u_rotate);
    uv = mat2(k, s, -s, k) * (uv - 0.5) + 0.5;
  }
  vec2 w = clamp(uv + v_warp, 0.0, 1.0);

  vec2 c = v_uv - 0.5;
  float vignette = 1.0 - dot(c, c) * 0.3;
  // Each cover at its own brightness before they're mixed: dimmed after, a bright cover
  // fading out would show at the dark one's (much weaker) dimming.
  vec3 color = mix(grade(TEX(u_b, w).rgb, vignette) * u_dim_b, grade(TEX(u_a, w).rgb, vignette) * u_dim, u_blend);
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
  // The index buffer shares each grid vertex between adjacent cells.
  int row_width = GRID + 1;
  vec2 p = vec2(float(gl_VertexID % row_width), float(gl_VertexID / row_width)) / float(GRID);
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
const GRID_INDEX_COUNT: u32 = GRID * GRID * 6;
const _: () = assert!((GRID + 1) * (GRID + 1) - 1 <= u16::MAX as u32);

fn grid_index_bytes() -> Vec<u8> {
    let row_width = GRID + 1;
    let mut bytes = Vec::with_capacity(GRID_INDEX_COUNT as usize * 2);
    for y in 0..GRID {
        for x in 0..GRID {
            let top_left = y * row_width + x;
            let top_right = top_left + 1;
            let bottom_left = top_left + row_width;
            let bottom_right = bottom_left + 1;
            for index in [top_left, top_right, bottom_left, bottom_left, top_right, bottom_right] {
                bytes.extend_from_slice(&(index as u16).to_ne_bytes());
            }
        }
    }
    bytes
}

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
  dim_b: f32,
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
  // The index buffer shares each grid vertex between adjacent cells.
  let row_width = GRID + 1u;
  let p = vec2<f32>(f32(vi % row_width), f32(vi / row_width)) / f32(GRID);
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

fn grade(rgb: vec3<f32>, vignette: f32) -> vec3<f32> {
  let color = rgb * vignette;
  let gray = dot(color, vec3<f32>(0.299, 0.587, 0.114));
  return (mix(vec3<f32>(gray), color, u.saturation) - 0.5) * u.contrast + 0.5;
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

  let c = in.uv - 0.5;
  let vignette = 1.0 - dot(c, c) * 0.3;
  var color = mix(grade(textureSample(tex_b, samp, w).rgb, vignette) * u.dim_b, grade(textureSample(tex_a, samp, w).rgb, vignette) * u.dim, u.blend);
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
    /// `dim` for the previous art, while it fades out: each cover keeps the dimming
    /// worked out for its own brightness.
    pub dim_prev: f32,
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
    indices: glow::Buffer,
    tex: [glow::Texture; 2],
    /// Index of the texture holding the current art.
    cur: usize,
    /// Uniform locations, looked up once: u_a, u_b, u_blend, u_time, u_intensity,
    /// u_scale, u_saturation, u_dim, u_resolution, u_contrast, u_dither, u_rotate, u_alpha,
    /// u_dim_b.
    loc: [Option<glow::UniformLocation>; 14],
}

const UNIFORMS: [&str; 14] = ["u_a", "u_b", "u_blend", "u_time", "u_intensity", "u_scale", "u_saturation", "u_dim", "u_resolution", "u_contrast", "u_dither", "u_rotate", "u_alpha", "u_dim_b"];

/// The wgpu side, kept in egui-wgpu's callback resources.
struct Wgpu {
    pipeline: wgpu::RenderPipeline,
    indices: wgpu::Buffer,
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

/// The WGSL `U`: 13 floats, rounded up to its 8-byte alignment.
const UNIFORM_BYTES: usize = 56;

#[derive(Clone)]
pub struct Background {
    gl: Arc<Mutex<Option<Gl>>>,
    /// The previous art and the new one, both uploaded at the next paint.
    pending: Arc<Mutex<Option<(Art, Art)>>>,
    /// What the two slots hold, kept here too: a song skipped mid-fade hands over from
    /// the mix on screen (see [`Background::set_art`]).
    shown: Arc<Mutex<Shown>>,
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
        use wgpu::util::DeviceExt as _;
        let index_bytes = grid_index_bytes();
        let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("background warp grid indices"),
            contents: &index_bytes,
            usage: wgpu::BufferUsages::INDEX,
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
                    size: UNIFORM_BYTES as u64,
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
        rs.renderer.write().callback_resources.insert(Wgpu { pipeline, indices, tex, draws, next: 0, cur: 0 });
        Self { gl: Default::default(), pending: Default::default(), shown: Default::default(), live: Default::default(), wgpu: true }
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
            let index_bytes = grid_index_bytes();
            let indices = match gl.create_buffer() {
                Ok(indices) => indices,
                Err(error) => {
                    gl.delete_program(program);
                    gl.delete_vertex_array(vao);
                    for texture in tex {
                        gl.delete_texture(texture);
                    }
                    return Err(anyhow::Error::msg(error));
                }
            };
            let previous_vao = gl.get_parameter_vertex_array(glow::VERTEX_ARRAY_BINDING);
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(indices));
            gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, &index_bytes, glow::STATIC_DRAW);
            gl.bind_vertex_array(previous_vao);
            let loc = UNIFORMS.map(|n| gl.get_uniform_location(program, n));
            let this = Self {
                gl: Arc::new(Mutex::new(Some(Gl { program, vao, indices, tex, cur: 0, loc }))),
                pending: Default::default(),
                shown: Default::default(),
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

    /// Queue new art, to crossfade to from what shows now: `blend` (0..1) of the way from
    /// the previous art to the current. It is uploaded on the GL thread at the next paint.
    pub fn set_art(&self, art: Art, blend: f32) {
        let mut shown = self.shown.lock().unwrap();
        let prev = shown.hand_over(&art, blend);
        shown.light = art.light();
        drop(shown);
        *self.pending.lock().unwrap() = Some((prev, art));
    }

    /// The dimming the background was last drawn with, for the art fading out and the art
    /// fading in: a song skipped mid-fade hands over their mix in the proportions it showed
    /// them at. Only the full background calls this, not the tints drawn from it.
    pub fn note_dims(&self, dim_prev: f32, dim: f32) {
        self.shown.lock().unwrap().dims = (dim_prev, dim);
    }

    /// How bright the current art's lighter parts are, before any dimming (see [`Art::light`]).
    pub fn light(&self) -> f32 {
        self.shown.lock().unwrap().light
    }

    /// Show this in place of the current art right away (a video's picture).
    pub fn set_live(&self, art: Art) {
        let mut shown = self.shown.lock().unwrap();
        shown.cur = art.clone();
        shown.light = art.light();
        drop(shown);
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
                if let Some((prev, art)) = pending.lock().unwrap().take() {
                    // New art goes into the other slot; the app animates `blend` 0→1.
                    s.cur ^= 1;
                    upload(gl, s.tex[s.cur], &art);
                    upload(gl, s.tex[s.cur ^ 1], &prev);
                }
                if let Some(art) = live.lock().unwrap().take() {
                    upload(gl, s.tex[s.cur], &art);
                }
                gl.use_program(Some(s.program));
                gl.bind_vertex_array(Some(s.vao));
                let [a, b, blend, time, intensity, scale, saturation, dim, resolution, contrast, dither, rotate, alpha, dim_b] = s.loc.each_ref();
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
                gl.uniform_1_f32(dim_b.as_ref(), p.dim_prev);
                gl.uniform_1_f32(contrast.as_ref(), p.contrast);
                gl.uniform_1_f32(dither.as_ref(), p.dither);
                gl.uniform_1_f32(rotate.as_ref(), p.rotate);
                gl.uniform_1_f32(alpha.as_ref(), p.alpha);
                let vp = info.viewport_in_pixels();
                gl.uniform_2_f32(resolution.as_ref(), vp.width_px as f32, vp.height_px as f32);
                gl.draw_elements(glow::TRIANGLES, GRID_INDEX_COUNT as i32, glow::UNSIGNED_SHORT, 0);
            }
        });
        painter.add(egui::PaintCallback { rect, callback: Arc::new(cb) });
    }

    pub fn destroy(&self, gl: &glow::Context) {
        if let Some(s) = self.gl.lock().unwrap().take() {
            unsafe {
                gl.delete_program(s.program);
                gl.delete_vertex_array(s.vao);
                gl.delete_buffer(s.indices);
                for t in s.tex {
                    gl.delete_texture(t);
                }
            }
        }
    }
}

/// The art in the background's two slots: the one fading out and the one fading in.
struct Shown {
    prev: Art,
    cur: Art,
    /// What they were last drawn dimmed by (see [`Background::note_dims`]).
    dims: (f32, f32),
    /// `cur`'s [`Art::light`], worked out once.
    light: f32,
}

impl Default for Shown {
    /// Both slots start with the idle backdrop.
    fn default() -> Self {
        let idle = crate::art::idle();
        Self { prev: idle.clone(), light: idle.light(), cur: idle, dims: (1.0, 1.0) }
    }
}

impl Shown {
    /// `next` comes in with the fade from `prev` to `cur` at `blend`: what fades out is
    /// what's on screen, their mix, so a song skipped mid-fade doesn't snap back to either.
    /// Each was dimmed for itself, so they mix in the share of light each gave: drawn at
    /// their dims mixed by `blend` (what the app's `FadingArt` works out), every
    /// spot of it shows as it did. Mixed by `blend` alone, a bright cover's spots would
    /// darken in one frame and a dark one's lighten.
    fn hand_over(&mut self, next: &Art, blend: f32) -> Art {
        let (dim_prev, dim) = self.dims;
        let blend = blend.clamp(0.0, 1.0);
        let light = (1.0 - blend) * dim_prev + blend * dim;
        let blend = if light > 1e-6 { blend * dim / light } else { blend };
        let out = if blend >= 1.0 {
            self.cur.clone()
        } else if blend <= 0.0 {
            self.prev.clone()
        } else {
            let rgba = self.prev.rgba.iter().zip(&self.cur.rgba).map(|(&a, &b)| (f32::from(a) + (f32::from(b) - f32::from(a)) * blend).round() as u8).collect();
            let brightness = self.prev.brightness + (self.cur.brightness - self.prev.brightness) * blend;
            Art { rgba, accent: self.cur.accent, brightness }
        };
        self.prev = out.clone();
        self.cur = next.clone();
        out
    }
}

struct WgpuPaint {
    pending: Arc<Mutex<Option<(Art, Art)>>>,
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
        if let Some((prev, art)) = self.pending.lock().unwrap().take() {
            // New art goes into the other slot; the app animates `blend` 0→1.
            s.cur ^= 1;
            upload_wgpu(queue, &s.tex[s.cur], &art);
            upload_wgpu(queue, &s.tex[s.cur ^ 1], &prev);
        }
        if let Some(art) = self.live.lock().unwrap().take() {
            upload_wgpu(queue, &s.tex[s.cur], &art);
        }
        let p = &self.p;
        let px = self.rect.size() * screen.pixels_per_point;
        let u = [p.blend, p.time, p.intensity, p.scale, p.saturation, p.dim, px.x, px.y, p.contrast, p.dither, p.rotate, p.alpha, p.dim_prev];
        let draw = s.next;
        s.next = (s.next + 1) % s.draws.len();
        self.draw.store(draw, std::sync::atomic::Ordering::Relaxed);
        // On the stack: this runs for every draw of every frame.
        let mut bytes = [0u8; UNIFORM_BYTES];
        for (b, f) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(u) {
            *b = f.to_ne_bytes();
        }
        queue.write_buffer(&s.draws[draw].uniforms, 0, &bytes);
        Vec::new()
    }

    fn paint(&self, _info: egui::PaintCallbackInfo, pass: &mut wgpu::RenderPass<'static>, resources: &eframe::egui_wgpu::CallbackResources) {
        let Some(s) = resources.get::<Wgpu>() else { return };
        pass.set_pipeline(&s.pipeline);
        let draw = &s.draws[self.draw.load(std::sync::atomic::Ordering::Relaxed)];
        pass.set_bind_group(0, &draw.groups[s.cur], &[]);
        pass.set_index_buffer(s.indices.slice(..), wgpu::IndexFormat::Uint16);
        pass.draw_indexed(0..GRID_INDEX_COUNT, 0, 0..1);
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
uniform sampler2D u_sharp;
uniform vec4 u_lim_sharp;
uniform vec4 u_vp;
uniform vec4 u_bevel;
uniform vec4 u_optics;
uniform vec4 u_spec;
uniform vec4 u_pointer;
uniform vec4 u_press;
uniform vec2 u_size;
uniform float u_radius;
uniform float u_opacity;
uniform float u_saturate;
uniform float u_contrast;
uniform float u_fade;
uniform float u_bright;
uniform float u_feather;
uniform float u_tame;

vec4 at_sharp(vec2 uv) {
  return texture(u_sharp, clamp(uv, u_lim_sharp.xy, u_lim_sharp.zw));
}

// Continuous-curvature SDF: exact capsule when r >= 0.4 * min_dim, smooth squircle otherwise.
float sd_glass(vec2 p, vec2 b, float r) {
  float min_b = max(min(b.x, b.y), 1.0);
  float rad = clamp(r, 0.0, min_b);
  bool is_capsule = rad >= (0.8 * min_b);
  vec2 q = abs(p) - b + vec2(rad);
  vec2 o = max(q, vec2(0.0));
  float out_d;
  if (is_capsule || (o.x <= 0.0 && o.y <= 0.0)) {
    out_d = length(o);
  } else {
    float s = 3.0;
    vec2 om = max(o, vec2(1e-5));
    out_d = pow(pow(om.x, s) + pow(om.y, s), 1.0 / s);
  }
  return out_d + min(max(q.x, q.y), 0.0) - rad;
}

// True kube.io Convex Squircle bezel profile: smooth C2 transition into the flat interior
// (zero harsh inner seam). Default p = 4.0 matches pow(1 - (1 - x)^4, 0.25) exactly.
float convex_squircle(float x, float p) {
  if (x <= 0.0) return 0.0;
  if (x >= 1.0) return 1.0;
  float t = 1.0 - x;
  return pow(max(1.0 - pow(t, p), 1e-5), 1.0 / p);
}

void main() {
  vec2 half_sz = max(u_size * 0.5, vec2(1.0));
  vec2 p = (v_uv - 0.5) * u_size;
  vec2 frag_px = u_vp.xy + v_uv * u_size;
  vec2 screen_sz = max(u_vp.zw, vec2(1.0));
  float min_dim = max(min(u_size.x, u_size.y), 1.0);
  float ppp = max(u_bevel.w, 1.0);
  // In the show pass, u_step.x carries the requested logical blur radius in px.
  float blur_px = max(u_step.x, 0.0);

  float d = sd_glass(p, half_sz, u_radius);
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

  vec2 blur_uv = mix(u_src.xy, u_src.zw, v_uv);
  float liquid_on = clamp(u_spec.w, 0.0, 1.0);

  vec3 c;
  vec3 refr_bg = vec3(0.0);
  float bg_lum;
  vec3 lit_n = vec3(0.0, 0.0, 1.0);
  if (liquid_on > 0.5) {
    // True kube.io Convex Squircle bezel profile:
    // x = 0 at outer rim, x = 1 at flat interior start.
    float max_bevel = max(min_dim * 0.5, 2.0);
    float bevel_px = clamp(u_bevel.x, 2.0, max_bevel);
    float x = clamp(-d / bevel_px, 0.0, 1.0);
    float curve = clamp(u_bevel.y, 2.0, 6.0);

    // Numerical derivative slope via delta = 0.01 central difference, clamped smoothly
    // to avoid infinite slope right at x = 0 while keeping exact C2 flatness at x = 1.
    float delta = 0.01;
    float x0 = max(x - delta, 0.0);
    float x1 = min(x + delta, 1.0);
    float raw_slope = (convex_squircle(x1, curve) - convex_squircle(x0, curve)) / max(x1 - x0, 1e-4);
    float slope = clamp(raw_slope * (u_bevel.z * 0.45), 0.0, 3.2);
    float edge_mask = (x < 1.0) ? pow(max(1.0 - x, 1e-5), 1.55) : 0.0;

    // 2D outward SDF gradient via central differences.
    float gx = sd_glass(p + vec2(1.0, 0.0), half_sz, u_radius) - sd_glass(p - vec2(1.0, 0.0), half_sz, u_radius);
    float gy = sd_glass(p + vec2(0.0, 1.0), half_sz, u_radius) - sd_glass(p - vec2(0.0, 1.0), half_sz, u_radius);
    vec2 grad = vec2(gx, gy);
    float glen = length(grad);
    grad = (glen > 1e-4) ? (grad / glen) : vec2(0.0);

    // Optional radial press ripple normal perturbation for gel-like feedback.
    vec2 ripple_n = vec2(0.0);
    if (u_press.z >= 0.0 && u_press.z < 0.65 && u_press.w > 0.001) {
      vec2 rp = frag_px - u_press.xy;
      float rd = max(length(rp), 1.0);
      float life = 1.0 - u_press.z / 0.65;
      float wave = cos((rd - u_press.z * 420.0 * ppp) * 0.075 / ppp)
                 * exp(-rd / (140.0 * ppp)) * life * life * u_press.w;
      ripple_n = (rp / rd) * wave * 0.16;
    }

    // Outward dome normal for lighting & depth shadow; inverted meniscus normal so
    // Snell's law pulls outside pixels smoothly inward across the curved bezel.
    lit_n = normalize(vec3(grad * slope + ripple_n, 1.0));
    vec3 refr_n = normalize(vec3(-grad * slope + ripple_n, 1.0));
    vec3 incident = vec3(0.0, 0.0, -1.0);

    // Exact Snell's law displacement (n1 = 1.0, n2 = ior).
    float ior = clamp(u_optics.x, 1.0, 2.0);
    float eff_thick = max(u_optics.y, 0.0) * clamp((min_dim / ppp) / 48.0, 0.42, 1.0);
    vec3 refr_g = refract(incident, refr_n, 1.0 / max(ior, 1.01));
    // Strong kube.io ribbed-bezel horizontal ray shift (zero edge foldover).
    vec2 base_shift = (refr_g.xy / max(-refr_g.z, 0.35)) * (eff_thick * 1.15);
    float shift_len = length(base_shift);
    float max_shift = max(min_dim * 0.56, 2.0);
    if (shift_len > max_shift) {
      base_shift *= max_shift / shift_len;
    }
    vec2 off_g = base_shift / screen_sz;

    vec2 uv_span = max(u_size / screen_sz, vec2(1e-5));
    vec2 blur_scale = (u_src.zw - u_src.xy) / uv_span;
    vec2 sharp_uv = frag_px / screen_sz;

    // Corner-weighted 7-band spectral dispersion (clean straight edges, vivid corner prisms).
    // Pill capsules (u_radius >= 0.4 * min_dim) and circular orbs keep smooth dispersion all
    // around their semicircular ends instead of fading to zero where p.x or p.y == 0.
    float min_b = min(half_sz.x, half_sz.y);
    float rad_clamped = clamp(u_radius, 0.0, min_b);
    bool is_pill = rad_clamped >= (0.8 * min_b);
    float rect_corner = clamp(pow(max(abs(p.x * p.y) / max(1.0, half_sz.x * half_sz.y), 1e-5), 0.7), 0.12, 1.0);
    float corner_w = rect_corner;
    if (is_pill) {
      float long_axis = (half_sz.x >= half_sz.y)
        ? (abs(p.x) - (half_sz.x - min_b))
        : (abs(p.y) - (half_sz.y - min_b));
      float in_cap = smoothstep(-min_b * 0.4, min_b * 0.15, long_axis);
      float is_orb = 1.0 - smoothstep(0.05, 0.35, abs(half_sz.x - half_sz.y) / max(half_sz.x, half_sz.y));
      corner_w = max(rect_corner, max(in_cap, is_orb));
    }
    float disp_amt = clamp(u_optics.z, 0.0, 0.12) * edge_mask * corner_w;

    // Dreamy kube.io blur curve:
    // - blur = 0.0: 100% pure 0-blur hollow crystal magnification (never reads g.tex[0]).
    // - blur = 2.5-3.5: subtle dreamy blur inside + razor-crisp dramatic edge bending.
    // - blur = 7.0-9.0: buttery smooth readable wash + glowing refracted bezel.
    float interior_clear = 1.0 - smoothstep(1.2, 4.8, blur_px);
    float lens_sharp = (blur_px <= 0.01)
      ? 1.0
      : clamp(max(edge_mask * 0.90, interior_clear), 0.0, 0.96);

    vec3 b_col = vec3(0.0);
    if (lens_sharp < 0.999) {
      if (disp_amt > 0.002) {
        vec2 disp_dir = grad * (disp_amt * eff_thick * 1.65) / screen_sz;
        vec2 bd = disp_dir * blur_scale;
        vec2 bu = blur_uv + off_g * blur_scale;
        vec3 acc = vec3(0.0);
        acc += at(bu + bd * -1.00).rgb * vec3(1.00, 0.00, 0.00);
        acc += at(bu + bd * -0.66).rgb * vec3(0.90, 0.45, 0.00);
        acc += at(bu + bd * -0.33).rgb * vec3(0.45, 0.90, 0.00);
        acc += at(bu).rgb              * vec3(0.00, 1.00, 0.35);
        acc += at(bu + bd *  0.33).rgb * vec3(0.00, 0.75, 0.95);
        acc += at(bu + bd *  0.66).rgb * vec3(0.15, 0.15, 1.00);
        acc += at(bu + bd *  1.00).rgb * vec3(0.45, 0.00, 0.85);
        b_col = acc / vec3(2.95, 3.25, 3.15);
      } else {
        b_col = at(blur_uv + off_g * blur_scale).rgb;
      }
    }

    if (lens_sharp > 0.005) {
      vec3 s_col;
      if (disp_amt > 0.002) {
        vec2 sd_vec = grad * (disp_amt * eff_thick * 1.65) / screen_sz;
        vec2 su = sharp_uv + off_g;
        vec3 acc = vec3(0.0);
        acc += at_sharp(su + sd_vec * -1.00).rgb * vec3(1.00, 0.00, 0.00);
        acc += at_sharp(su + sd_vec * -0.66).rgb * vec3(0.90, 0.45, 0.00);
        acc += at_sharp(su + sd_vec * -0.33).rgb * vec3(0.45, 0.90, 0.00);
        acc += at_sharp(su).rgb                  * vec3(0.00, 1.00, 0.35);
        acc += at_sharp(su + sd_vec *  0.33).rgb * vec3(0.00, 0.75, 0.95);
        acc += at_sharp(su + sd_vec *  0.66).rgb * vec3(0.15, 0.15, 1.00);
        acc += at_sharp(su + sd_vec *  1.00).rgb * vec3(0.45, 0.00, 0.85);
        s_col = acc / vec3(2.95, 3.25, 3.15);
      } else {
        s_col = at_sharp(sharp_uv + off_g).rgb;
      }
      c = (lens_sharp >= 0.999) ? s_col : mix(b_col, s_col, lens_sharp);
    } else {
      c = b_col;
    }
    refr_bg = c;
    bg_lum = dot(c, vec3(0.2126, 0.7152, 0.0722));
  } else {
    c = at(blur_uv).rgb;
    bg_lum = dot(c, vec3(0.2126, 0.7152, 0.0722));
  }

  float gray = dot(c, vec3(0.299, 0.587, 0.114));
  c = mix(vec3(gray), c, u_saturate);
  c = clamp((c - 0.5) * u_contrast + 0.5, 0.0, 1.0);
  c = min(c * u_bright, vec3(1.0));
  // Bright spots rolled off towards mid-gray, dark ones left as they are, so light controls
  // over the glass stay readable without a dark shade over everything.
  float hi = max(max(c.r, c.g), c.b);
  if (u_tame > 0.0 && hi > 0.25) {
    float rolled = 0.25 + (hi - 0.25) / (1.0 + (hi - 0.25) / 0.35);
    c *= mix(1.0, rolled / hi, u_tame);
  }

  if (liquid_on > 0.5) {
    // Content-aware vibrancy & subtle adaptive tinting based on displaced backdrop luminance.
    float vib_lum = dot(c, vec3(0.2126, 0.7152, 0.0722));
    c = clamp(mix(vec3(vib_lum), c, clamp(u_optics.w, 0.8, 1.85)), 0.0, 1.0);

    float adapt = clamp(u_spec.z, 0.0, 1.0);
    if (adapt > 0.001) {
      float dark_lift = smoothstep(0.36, 0.04, bg_lum) * 0.05 * adapt;
      float bright_scrim = smoothstep(0.58, 0.94, bg_lum) * 0.20 * adapt;
      c = mix(c, vec3(0.94, 0.96, 1.0), dark_lift);
      c = mix(c, vec3(0.06, 0.07, 0.09), bright_scrim);
    }

    // Scale bezel rim strength by shape & size: jewel-crisp rims on pills/chips/droplets,
    // silky subtle hairline on large sheets/modals, and ZERO wireframe box on flat docked panels.
    float dock_fade = smoothstep(0.5 * ppp, 10.0 * ppp, u_radius);
    float size_soft = mix(1.0, 0.36, smoothstep(56.0 * ppp, 180.0 * ppp, min_dim));
    float rim_scale = dock_fade * size_soft;

    // 2D unit outward edge normal (GL +Y is top, -X is left, -Y is bottom).
    float n2_len = length(lit_n.xy);
    vec2 n2 = (n2_len > 1e-4) ? (lit_n.xy / n2_len) : vec2(0.0);
    float slope_vis = smoothstep(0.0, 0.18, n2_len);

    // Subtle inner thickness shadow (~0.10 near bottom curve for plump 3D glass depth).
    float inner_depth = smoothstep(-9.0 * ppp, 0.0, d);
    float shadow_dir = clamp(-n2.y * 0.80 + n2.x * 0.25, 0.0, 1.0);
    c *= (1.0 - inner_depth * shadow_dir * 0.10 * dock_fade);

    // Fresnel & subtle specular reflections.
    vec3 view_dir = vec3(0.0, 0.0, 1.0);
    float ndotv = clamp(dot(lit_n, view_dir), 0.0, 1.0);
    float f_one = 1.0 - ndotv;
    float f_sq = f_one * f_one;
    float fresnel = 0.04 + 0.96 * (f_sq * f_sq * f_one);

    // Directional -60° light angle mirrored to GL +Y-up: vec2(0.5, 0.866025).
    vec2 spec_dir = vec2(0.5, 0.866025);
    float dot_spec = dot(n2, spec_dir);
    float key_arc = (dot_spec > 0.0) ? pow(max(dot_spec, 1e-5), 2.4) : 0.0;
    float opp_arc = (dot_spec < 0.0) ? pow(max(-dot_spec, 1e-5), 3.0) * 0.65 : 0.0;
    float chroma_arc = (key_arc + opp_arc) * slope_vis;

    // Displaced background color boosted 5.0× in saturation for glowing chromatic rim
    // (purple -> magenta, blue -> electric cyan, gold -> warm amber).
    float rbg_lum = dot(refr_bg, vec3(0.2126, 0.7152, 0.0722));
    vec3 rim_chroma = clamp(mix(vec3(rbg_lum), refr_bg, 5.0), 0.0, 1.0);
    rim_chroma = mix(rim_chroma, vec3(1.0), 0.14);

    float inner_rim = smoothstep(-1.5 * ppp, -0.35 * ppp, d) * smoothstep(0.5 * ppp, -0.35 * ppp, d);
    float soft_bevel = smoothstep(-6.0 * ppp, -0.5 * ppp, d) * smoothstep(0.45 * ppp, -0.4 * ppp, d);
    vec3 chroma_rim = rim_chroma * (inner_rim * (0.28 + 0.72 * chroma_arc) + soft_bevel * chroma_arc * 0.22) * 0.62;

    // Apple layered inset specular & caustic lighting:
    // top specular (~0.45), left edge catch (~0.20), bottom caustic bounce (~0.12).
    float fine_edge = smoothstep(-1.35 * ppp, -0.25 * ppp, d) * smoothstep(0.45 * ppp, -0.25 * ppp, d);
    float bot_edge = smoothstep(-2.0 * ppp, -0.35 * ppp, d) * smoothstep(0.45 * ppp, -0.35 * ppp, d);
    float top_spec = (n2.y > 0.0) ? fine_edge * pow(max(n2.y, 1e-5), 1.4) * 0.45 : 0.0;
    float left_catch = (n2.x < 0.0) ? fine_edge * pow(max(-n2.x, 1e-5), 1.6) * 0.20 : 0.0;
    float bot_caustic = (n2.y < 0.0) ? bot_edge * pow(max(-n2.y, 1e-5), 1.8) * 0.12 : 0.0;

    vec3 l1 = normalize(vec3(0.50, 0.866, 0.42));
    vec3 h1 = normalize(l1 + view_dir);
    float nh1 = max(dot(lit_n, h1), 1e-4);
    float spec_key = pow(nh1, 64.0) * 0.36 + pow(nh1, 14.0) * 0.06;

    // Whisper of ambient pointer angle shift (no cursor flashlight spotlight).
    float ptr_spec = 0.0;
    if (u_pointer.z > 0.5 && u_spec.y > 0.005) {
      vec2 pv = u_pointer.xy - frag_px;
      float pd = max(length(pv), 1.0);
      float pr = max(u_pointer.w, 1.0);
      float pfall = exp(-(pd * pd) / (2.0 * pr * pr));
      vec3 lp = normalize(vec3((pv / pd) * 0.55, 0.84));
      vec3 hp = normalize(lp + view_dir);
      float nhp = max(dot(lit_n, hp), 1e-4);
      ptr_spec = pow(nhp, 40.0) * 0.28 * pfall * u_spec.y;
    }

    vec3 glint_col = (chroma_rim + vec3(top_spec + left_catch + bot_caustic + fresnel * 0.18)) * u_spec.x * rim_scale
                   + vec3(spec_key) * u_spec.x * (0.18 + 0.82 * dock_fade)
                   + vec3(ptr_spec * dock_fade);
    // Soft highlight roll-off so chromatic rims glow cleanly without blowing out bright art.
    c = clamp(c + glint_col * (1.0 - c * 0.25), 0.0, 1.0);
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

/// Optical parameters controlling the Apple Liquid Glass shader (OpenGL/`glow`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LiquidParams {
    /// Index of refraction for the curved glass bezel (1.0 = flat, sweet spot 1.45–1.55).
    pub ior: f32,
    /// Bezel width in logical points over which the plano-convex meniscus curves.
    pub bevel_width: f32,
    /// Superellipse exponent for the meniscus height profile (1.5–4.0; higher = flatter interior).
    pub bevel_curve: f32,
    /// Slope multiplier controlling edge lensing intensity.
    pub bevel_slope: f32,
    /// Effective glass thickness in logical points for Snell displacement scaling.
    pub thickness: f32,
    /// RGB chromatic dispersion strength strictly masked to curved bezel normals (0.0–0.12).
    pub dispersion: f32,
    /// Strength of Fresnel + directional specular + inner bevel rim reflections (0.0–2.0).
    pub specular: f32,
    /// Strength of the subtle pointer-reactive specular angle shift (0.0–1.5).
    pub glint: f32,
    /// Vibrancy/saturation multiplier applied through the refractive glass (0.8–1.8).
    pub vibrancy: f32,
    /// Strength of content-aware adaptive tinting over very dark or bright album art (0.0–1.0).
    pub adaptive_tint: f32,
    /// Subtle radial press-ripple normal perturbation strength (0.0–1.0).
    pub ripple_strength: f32,
    /// Master enable for optical lensing/dispersion (false = clean Dual Kawase frost only).
    pub enabled: bool,
}

const DEFAULT_LIQUID: LiquidParams = LiquidParams {
    ior: 1.56,
    bevel_width: 34.0,
    bevel_curve: 4.0,
    bevel_slope: 2.8,
    thickness: 52.0,
    dispersion: 0.085,
    specular: 1.15,
    glint: 0.08,
    vibrancy: 1.78,
    adaptive_tint: 0.16,
    ripple_strength: 0.75,
    enabled: true,
};

impl Default for LiquidParams {
    fn default() -> Self {
        DEFAULT_LIQUID
    }
}

#[derive(Clone, Copy)]
struct PointerState {
    pos: [f32; 2],
    win: [f32; 2],
    valid: bool,
    press_pos: [f32; 2],
    press_start: f32,
    time: f32,
    was_pressed: bool,
}

static LIQUID: Mutex<LiquidParams> = Mutex::new(DEFAULT_LIQUID);

static POINTER: Mutex<PointerState> = Mutex::new(PointerState {
    pos: [-1000.0, -1000.0],
    win: [1.0, 1.0],
    valid: false,
    press_pos: [-1000.0, -1000.0],
    press_start: -10.0,
    time: 0.0,
    was_pressed: false,
});

/// Update global Liquid Glass optical parameters (OpenGL/`glow`).
pub fn set_liquid_params(params: LiquidParams) {
    if let Ok(mut guard) = LIQUID.lock() {
        *guard = params;
    }
}

/// Read the current global Liquid Glass optical parameters.
pub fn liquid_params() -> LiquidParams {
    LIQUID.lock().map(|g| *g).unwrap_or_default()
}

/// Feed the latest pointer position and press state for the pointer-reactive glint and ripple.
/// Coordinates are in egui logical points (origin at top-left of the window).
pub fn set_pointer(pos: egui::Pos2, window_size: egui::Vec2, pressed: bool, time: f32) {
    if let Ok(mut p) = POINTER.lock() {
        p.pos = [pos.x, pos.y];
        p.win = [window_size.x.max(1.0), window_size.y.max(1.0)];
        p.valid = pos.x.is_finite() && pos.y.is_finite();
        p.time = time;
        if pressed && !p.was_pressed && p.valid {
            p.press_pos = [pos.x, pos.y];
            p.press_start = time;
        }
        p.was_pressed = pressed;
    }
}

/// How a frost differs from the usual one that blurs in what's around its panel too.
#[derive(Clone, Copy, Default)]
struct Edges {
    /// Samples only from inside the panel, its edge pixels repeated past it, so nothing
    /// outside it bleeds in.
    contained: bool,
    /// Fades out at the left and right ends over this many points.
    feather: f32,
    /// How much of its highlights it rolls off, 0 to 1.
    tame: f32,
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
    /// u_size, u_radius, u_opacity, u_saturate, u_contrast, u_fade, u_bright, u_feather, u_tame.
    show_loc: [Option<glow::UniformLocation>; 9],
    /// u_sharp, u_lim_sharp, u_vp, u_bevel, u_optics, u_spec, u_pointer, u_press.
    liquid_loc: [Option<glow::UniformLocation>; 8],
    vao: glow::VertexArray,
    fbo: glow::Framebuffer,
    tex: [glow::Texture; LEVELS],
    /// Full-resolution copy of the cropped live framebuffer for sharp Snell bezel lensing.
    sharp: glow::Texture,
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
            gl.delete_texture(g.sharp);
        }
    }
}

/// The window hidden for a while: the blur's textures shrink to a pixel. The next frosted
/// frame makes them again at the window's size.
pub fn shrink_glass(gl: &glow::Context) {
    let Some(glass) = GLASS.get() else { return };
    let mut guard = glass.lock().unwrap();
    let Some(g) = guard.as_mut().filter(|g| g.size != [0, 0]) else { return };
    g.size = [0, 0];
    unsafe {
        for t in g.tex {
            gl.bind_texture(glow::TEXTURE_2D, Some(t));
            gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, 1, 1, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
        }
        gl.bind_texture(glow::TEXTURE_2D, Some(g.sharp));
        gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, 1, 1, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
        gl.bind_texture(glow::TEXTURE_2D, None);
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
        let show_loc = ["u_size", "u_radius", "u_opacity", "u_saturate", "u_contrast", "u_fade", "u_bright", "u_feather", "u_tame"].map(|n| gl.get_uniform_location(show.program, n));
        let liquid_loc = ["u_sharp", "u_lim_sharp", "u_vp", "u_bevel", "u_optics", "u_spec", "u_pointer", "u_press"].map(|n| gl.get_uniform_location(show.program, n));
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
        let sharp = gl.create_texture().map_err(anyhow::Error::msg)?;
        gl.bind_texture(glow::TEXTURE_2D, Some(sharp));
        for (p, v) in [(glow::TEXTURE_MIN_FILTER, glow::LINEAR), (glow::TEXTURE_MAG_FILTER, glow::LINEAR), (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE)] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, p, v as i32);
        }
        Ok(GlassGl { down, up, show, show_loc, liquid_loc, vao, fbo, tex: tex.try_into().map_err(|_| anyhow::anyhow!("textures"))?, sharp, size: [0, 0] })
    }
}

/// Frost what's already been drawn behind `rect`. Does nothing when glass isn't available.
pub fn frost(painter: &egui::Painter, rect: egui::Rect, f: Frost) {
    frost_bright(painter, rect, f, 1.0);
}

/// Pure zero-blur magnifying optical glass droplet for hollow kube.io toggle/slider lenses.
/// Uses true 0.0 px blur and punchy 1.95x saturation so refracted tracks glow like ribbons
/// wrapped straight around the curved glass capsule walls.
pub fn frost_droplet(painter: &egui::Painter, rect: egui::Rect, radius: f32, opacity: f32) {
    let opacity = opacity.clamp(0.0, 1.0);
    if opacity <= 0.0 {
        return;
    }
    frost(painter, rect, Frost { look: [0.0, 1.95, 1.10], radius, opacity, fade: 0.0 });
}

/// Pure zero-blur hollow crystal lens with slightly higher contrast (`[0.0, 1.95, 1.12]`)
/// for emphasized magnifying orbs and draggable lenses.
#[allow(dead_code)]
pub fn frost_lens(painter: &egui::Painter, rect: egui::Rect, radius: f32, opacity: f32) {
    let opacity = opacity.clamp(0.0, 1.0);
    if opacity <= 0.0 {
        return;
    }
    frost(painter, rect, Frost { look: [0.0, 1.95, 1.12], radius, opacity, fade: 0.0 });
}

/// `frost` that blurs only what's inside `rect`, its edge pixels repeated past it, so what's
/// beside the panel doesn't smear in. With `feather` points, it also fades out at its left
/// and right ends.
pub fn frost_contained(painter: &egui::Painter, rect: egui::Rect, f: Frost, feather: f32) {
    frost_with(painter, rect, f, 1.0, Edges { contained: true, feather, tame: 0.0 });
}

/// `frost_contained` for glass with controls on it: its highlights rolled off by `tame` (0 to
/// 1) so bright art blurred under them doesn't wash them out, while dark parts stay as dark.
pub fn frost_under_controls(painter: &egui::Painter, rect: egui::Rect, f: Frost, feather: f32, tame: f32) {
    frost_with(painter, rect, f, 1.0, Edges { contained: true, feather, tame });
}

/// `frost`, with `brightness()` in the filter too.
pub fn frost_bright(painter: &egui::Painter, rect: egui::Rect, f: Frost, bright: f32) {
    frost_with(painter, rect, f, bright, Edges::default());
}

fn frost_with(painter: &egui::Painter, rect: egui::Rect, f: Frost, bright: f32, edges: Edges) {
    let allow_zero = liquid_params().enabled && f.look[0] >= 0.0;
    if f.opacity <= 0.0 || (f.look[0] <= 0.0 && !allow_zero) || !glass_ready() {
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

/// The part of `vp` inside `clip` and the screen, as left, bottom, right, top pixels (GL's,
/// from the bottom); `None` if nothing of it is left.
fn visible_px(vp: &egui::epaint::ViewportInPixels, clip: &egui::epaint::ViewportInPixels, [sw, sh]: [i32; 2]) -> Option<[i32; 4]> {
    let l = vp.left_px.max(clip.left_px).max(0);
    let b = vp.from_bottom_px.max(clip.from_bottom_px).max(0);
    let r = (vp.left_px + vp.width_px).min(clip.left_px + clip.width_px).min(sw);
    let t = (vp.from_bottom_px + vp.height_px).min(clip.from_bottom_px + clip.height_px).min(sh);
    (r > l && t > b).then_some([l, b, r, t])
}

/// How far, in screen pixels, a shown pixel's blur reaches back into the copied frame: the
/// outermost taps of every pass of the `n`-level pyramid with sample distance `offset`, each
/// widened by a texel for linear filtering, plus the copy and the show pass.
fn blur_reach(n: usize, offset: f32) -> i32 {
    // Level `i`'s texels are 2^(i+1) screen pixels wide.
    let unit = |i: usize| (2u32 << i) as f32;
    // The copy into level 0 and the show pass reading it, a texel each.
    let mut reach = 2.0 * unit(0);
    // Down: level `i` from `i - 1`, taps `offset` of its texels out.
    for i in 1..n {
        reach += (offset + 1.0) * unit(i - 1);
    }
    // Up: level `i` from `i + 1`, taps twice half `offset` out.
    for i in 0..n.saturating_sub(1) {
        reach += (offset + 1.0) * unit(i + 1);
    }
    reach.ceil() as i32
}

/// The screen region to copy and blur, as left, bottom, right, top pixels: `show` (what
/// must come out right) with `pad` around it, on the `snap` grid so every level lines up.
/// Where the crop `full` (the whole panel) would take ends on the screen's edge off the
/// grid, the last texel of each level covers fewer pixels, and how much fewer hangs on
/// where the other end is; so on that axis it takes that crop, even when the clip hides
/// the edge, and the pixels sample the same as uncut.
fn crop_px(show: [i32; 4], full: [i32; 4], pad: i32, snap: i32, [sw, sh]: [i32; 2]) -> Option<[i32; 4]> {
    let axis = |lo: i32, hi: i32, len: i32| {
        let a = ((lo - pad).max(0) / snap) * snap;
        let b = (((hi + pad).min(len) + snap - 1) / snap * snap).min(len);
        (a, b)
    };
    let pick = |lo: i32, hi: i32, flo: i32, fhi: i32, len: i32| {
        let whole = axis(flo, fhi, len);
        if whole.1 == len && len % snap != 0 { whole } else { axis(lo, hi, len) }
    };
    let (x0, x1) = pick(show[0], show[2], full[0], full[2], sw);
    let (y0, y1) = pick(show[1], show[3], full[1], full[3], sh);
    (x1 > x0 && y1 > y0).then_some([x0, y0, x1, y1])
}

unsafe fn draw_frost(gl: &glow::Context, g: &mut GlassGl, info: &egui::PaintCallbackInfo, f: Frost, bright: f32, edges: Edges) {
    unsafe {
        let [sw, sh] = info.screen_size_px.map(|v| v as i32);
        if sw <= 0 || sh <= 0 {
            return;
        }
        gl.active_texture(glow::TEXTURE0);
        if g.size != [sw, sh] {
            // Textures follow the window: half, a quarter, ... of it. Under 2 MB at 1080p.
            g.size = [sw, sh];
            for (i, t) in g.tex.iter().enumerate() {
                gl.bind_texture(glow::TEXTURE_2D, Some(*t));
                gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, (sw >> (i + 1)).max(1), (sh >> (i + 1)).max(1), 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
            }
            gl.bind_texture(glow::TEXTURE_2D, Some(g.sharp));
            gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, sw, sh, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
        }
        let liquid = liquid_params();
        let vp = info.viewport_in_pixels();
        // What of the panel can show: inside its clip and on the screen. egui hands every
        // callback over, scrolled out of sight or not, and the show pass below is scissored to
        // the clip, so with nothing of it left there is nothing to draw.
        let clip = info.clip_rect_in_pixels();
        let Some([cl, cb, cr, ct]) = visible_px(&vp, &clip, [sw, sh]) else { return };
        let ppp = info.pixels_per_point;
        let blur_px = f.look[0].max(0.0);
        let do_blur = blur_px > 0.01 || !liquid.enabled;
        let sigma = (blur_px * ppp).max(1.0);
        // Each level about doubles the blur; the sample distance covers what's in between.
        let n = if do_blur { ((sigma / 1.5).log2().ceil() as i32).clamp(1, LEVELS as i32 - 1) as usize } else { 1 };
        let offset = if do_blur { (sigma / (1.5 * (1u32 << (n - 1)) as f32)).clamp(0.6, 2.0) } else { 1.0 };
        let sharp_pad = if liquid.enabled { (liquid.thickness * ppp * 1.35).ceil() as i32 } else { 0 };
        let pad = if edges.contained {
            0
        } else if do_blur {
            blur_reach(n, offset).max(sharp_pad)
        } else {
            sharp_pad
        };
        // The region to read, with room around it so its edges have something to blur with,
        // on a grid so every level lines up. Only around what can show: a panel half
        // scrolled out of its list blurs only its visible half (the grid is the screen's, so
        // the pixels that show come out the same). Contained, the panel's own edges are what
        // it repeats, so all of it is read.
        let full = [vp.left_px, vp.from_bottom_px, vp.left_px + vp.width_px, vp.from_bottom_px + vp.height_px];
        let Some([x0, y0, x1, y1]) = crop_px(if edges.contained { full } else { [cl, cb, cr, ct] }, full, pad, 1 << n, [sw, sh]) else { return };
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
                // The middle of the region's edge texels: what's past them is last frame's.
                let (a, b, c, d) = lv(i);
                let (w, h) = tex_size(i);
                return [(a as f32 + 0.5) / w, (b as f32 + 0.5) / h, (c as f32 - 0.5).max(a as f32 + 0.5) / w, (d as f32 - 0.5).max(b as f32 + 0.5) / h];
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
        gl.bind_framebuffer(glow::READ_FRAMEBUFFER, None);
        gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(g.fbo));
        if do_blur {
            gl.framebuffer_texture_2d(glow::DRAW_FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(g.tex[0]), 0);
            let (a, b, c, d) = lv(0);
            gl.blit_framebuffer(x0, y0, x1, y1, a, b, c, d, glow::COLOR_BUFFER_BIT, glow::LINEAR);
        }
        // Full-res copy of the cropped live framebuffer for sharp Snell bezel lensing & zero-blur droplets.
        if liquid.enabled {
            gl.framebuffer_texture_2d(glow::DRAW_FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(g.sharp), 0);
            gl.blit_framebuffer(x0, y0, x1, y1, x0, y0, x1, y1, glow::COLOR_BUFFER_BIT, glow::NEAREST);
        }
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(g.fbo));
        let set = |p: &GlassProgram, src: [f32; 4], lim: [f32; 4], step: [f32; 2]| {
            gl.use_program(Some(p.program));
            gl.uniform_1_i32(p.tex.as_ref(), 0);
            gl.uniform_4_f32(p.src.as_ref(), src[0], src[1], src[2], src[3]);
            gl.uniform_4_f32(p.lim.as_ref(), lim[0], lim[1], lim[2], lim[3]);
            gl.uniform_2_f32(p.step.as_ref(), step[0], step[1]);
        };
        if do_blur {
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
        }
        // Onto the frame, in the panel's shape.
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        gl.enable(glow::BLEND);
        gl.enable(glow::SCISSOR_TEST);
        gl.scissor(clip.left_px, clip.from_bottom_px, clip.width_px, clip.height_px);
        gl.viewport(vp.left_px, vp.from_bottom_px, vp.width_px, vp.height_px);
        gl.bind_texture(glow::TEXTURE_2D, Some(g.tex[0]));
        // The part of level 0 that's under the panel.
        let (w, h) = tex_size(0);
        let src = [vp.left_px as f32 * 0.5 / w, vp.from_bottom_px as f32 * 0.5 / h, (vp.left_px + vp.width_px) as f32 * 0.5 / w, (vp.from_bottom_px + vp.height_px) as f32 * 0.5 / h];
        // Clamp to the full valid padded blur region (or panel box when contained) so meniscus
        // refraction can pull real outside blurred pixels cleanly inward around the rim.
        // Pass logical blur px in u_step.x for smoothstep clarity blending in GLASS_SHOW.
        set(&g.show, src, lim(0), [blur_px, 0.0]);
        let [size, radius, opacity, saturate, contrast, fade, brightness, feather, tame] = g.show_loc.each_ref();
        gl.uniform_2_f32(size.as_ref(), vp.width_px as f32, vp.height_px as f32);
        gl.uniform_1_f32(radius.as_ref(), (f.radius * ppp).min(vp.width_px.min(vp.height_px) as f32 / 2.0));
        gl.uniform_1_f32(opacity.as_ref(), f.opacity.clamp(0.0, 1.0));
        gl.uniform_1_f32(saturate.as_ref(), f.look[1]);
        gl.uniform_1_f32(contrast.as_ref(), f.look[2]);
        gl.uniform_1_f32(fade.as_ref(), f.fade * ppp);
        gl.uniform_1_f32(brightness.as_ref(), bright);
        gl.uniform_1_f32(feather.as_ref(), edges.feather * ppp);
        gl.uniform_1_f32(tame.as_ref(), edges.tame.clamp(0.0, 1.0));
        // Liquid Glass optical uniforms (bound gracefully if present).
        let [u_sharp, u_lim_sharp, u_vp, u_bevel, u_optics, u_spec, u_pointer, u_press] = g.liquid_loc.each_ref();
        gl.active_texture(glow::TEXTURE1);
        gl.bind_texture(glow::TEXTURE_2D, Some(g.sharp));
        gl.uniform_1_i32(u_sharp.as_ref(), 1);
        let (swf, shf) = (sw as f32, sh as f32);
        let sharp_bounds = if edges.contained {
            let sl = (vp.left_px.max(0) as f32 + 0.5).min(swf - 0.5);
            let sb = (vp.from_bottom_px.max(0) as f32 + 0.5).min(shf - 0.5);
            let sr = ((vp.left_px + vp.width_px).min(sw) as f32 - 0.5).max(sl);
            let st = ((vp.from_bottom_px + vp.height_px).min(sh) as f32 - 0.5).max(sb);
            [sl / swf, sb / shf, sr / swf, st / shf]
        } else {
            let sl = (x0 as f32 + 0.5).min(swf - 0.5);
            let sb = (y0 as f32 + 0.5).min(shf - 0.5);
            let sr = (x1 as f32 - 0.5).max(sl);
            let st = (y1 as f32 - 0.5).max(sb);
            [sl / swf, sb / shf, sr / swf, st / shf]
        };
        gl.uniform_4_f32(u_lim_sharp.as_ref(), sharp_bounds[0], sharp_bounds[1], sharp_bounds[2], sharp_bounds[3]);
        gl.uniform_4_f32(u_vp.as_ref(), vp.left_px as f32, vp.from_bottom_px as f32, swf, shf);
        gl.uniform_4_f32(u_bevel.as_ref(), liquid.bevel_width * ppp, liquid.bevel_curve, liquid.bevel_slope, ppp);
        gl.uniform_4_f32(u_optics.as_ref(), liquid.ior, liquid.thickness * ppp, liquid.dispersion, liquid.vibrancy);
        gl.uniform_4_f32(u_spec.as_ref(), liquid.specular, liquid.glint, liquid.adaptive_tint, if liquid.enabled { 1.0 } else { 0.0 });
        if let Ok(ptr) = POINTER.lock() {
            let ptr_x = ptr.pos[0] * ppp;
            let ptr_y = shf - ptr.pos[1] * ppp;
            let press_x = ptr.press_pos[0] * ppp;
            let press_y = shf - ptr.press_pos[1] * ppp;
            let age = (ptr.time - ptr.press_start).max(0.0);
            let glint_radius = 150.0 * ppp;
            gl.uniform_4_f32(u_pointer.as_ref(), ptr_x, ptr_y, if ptr.valid { 1.0 } else { 0.0 }, glint_radius);
            gl.uniform_4_f32(u_press.as_ref(), press_x, press_y, if age < 0.65 { age } else { -1.0 }, liquid.ripple_strength);
        } else {
            gl.uniform_4_f32(u_pointer.as_ref(), 0.0, 0.0, 0.0, 150.0 * ppp);
            gl.uniform_4_f32(u_press.as_ref(), 0.0, 0.0, -1.0, 0.0);
        }
        gl.draw_arrays(glow::TRIANGLES, 0, 3);
        gl.active_texture(glow::TEXTURE0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(v: u8, brightness: f32) -> Art {
        Art { rgba: vec![v; (SIZE * SIZE * 4) as usize], accent: egui::Color32::WHITE, brightness }
    }

    /// Now playing's dimming in the default theme: its `np_dim`, darker for bright art.
    fn np_dim(brightness: f32) -> f32 {
        0.85 * crate::art::readable_dim(brightness * 0.85)
    }

    /// How bright the background shows `t` of the way through a fade, as the shader mixes it.
    fn shown(prev: f32, cur: f32, dim_prev: f32, dim: f32, t: f32) -> f32 {
        prev * dim_prev + (cur * dim - prev * dim_prev) * t
    }

    /// A bright cover giving way to a dark one: each dimmed for its own brightness before
    /// the mix, the fade starts exactly where the bright cover was and never gets brighter
    /// on the way. Dimmed after the mix for the dark (new) cover, it starts at well over
    /// twice that, the white flash; even easing one dim across the fade bumps up midway.
    #[test]
    fn bright_to_dark_fade_never_flashes() {
        let (bright, dark) = (0.9, 0.1);
        let before = bright * np_dim(bright);
        let (dim_prev, dim) = (np_dim(bright), np_dim(dark));
        assert!((shown(bright, dark, dim_prev, dim, 0.0) - before).abs() < 1e-6);
        for i in 0..=20 {
            let t = i as f32 / 20.0;
            assert!(shown(bright, dark, dim_prev, dim, t) <= before + 1e-6, "at {t}");
        }
        // The old way: the mix dimmed with the dark cover's.
        assert!(bright * np_dim(dark) > 2.0 * before);
        let eased = |t: f32| (bright + (dark - bright) * t) * (dim_prev + (dim - dim_prev) * t);
        assert!(eased(0.3) > before, "one dim eased across the fade still bumps: {} > {before}", eased(0.3));
    }

    /// New art over a finished fade hands over the current art, over one just begun the
    /// previous art, and over one partway the mix on screen, brightness and all.
    #[test]
    fn hand_over_starts_from_what_shows() {
        let mut s = Shown { prev: flat(0, 0.0), cur: flat(200, 0.8), dims: (1.0, 1.0), light: 0.0 };
        let out = s.hand_over(&flat(100, 0.4), 1.0);
        assert_eq!((out.rgba[0], out.brightness), (200, 0.8));
        assert_eq!(s.cur.rgba[0], 100);

        let mut s = Shown { prev: flat(0, 0.0), cur: flat(200, 0.8), dims: (1.0, 1.0), light: 0.0 };
        assert_eq!(s.hand_over(&flat(100, 0.4), 0.0).rgba[0], 0);

        let mut s = Shown { prev: flat(0, 0.0), cur: flat(200, 0.8), dims: (1.0, 1.0), light: 0.0 };
        let out = s.hand_over(&flat(100, 0.4), 0.25);
        assert_eq!(out.rgba[0], 50);
        assert!((out.brightness - 0.2).abs() < 1e-6);
        assert_eq!((s.prev.rgba[0], s.cur.rgba[0]), (50, 100));
    }

    /// Skips faster than any fade: each new cover takes over from the last mix, so the
    /// picture fading out is always the one that was on screen.
    #[test]
    fn rapid_skips_hand_over_in_turn() {
        let mut s = Shown { prev: flat(0, 0.0), cur: flat(200, 0.8), dims: (1.0, 1.0), light: 0.0 };
        s.hand_over(&flat(100, 0.4), 0.5);
        assert_eq!(s.prev.rgba[0], 100);
        // Again before anything was drawn: blend still 0, so what fades out stays the same.
        let out = s.hand_over(&flat(40, 0.1), 0.0);
        assert_eq!(out.rgba[0], 100);
        assert_eq!(s.cur.rgba[0], 40);
    }

    /// A bright cover dimmed hard going to a dark one dimmed little, skipped partway: the
    /// mix handed over, drawn at the two dims mixed by `blend`, shows every spot as it was.
    /// Mixed by `blend` alone, the bright cover's spots darken at once (the jump on skips).
    #[test]
    fn hand_over_keeps_every_spot() {
        let (dim_prev, dim, t) = (0.3, 0.9, 0.4);
        // The shader's grade is affine; any will do.
        let grade = |x: f32| 0.8 * x + 0.05;
        let spot = |rgba: &Art, i: usize| f32::from(rgba.rgba[i]) / 255.0;
        let mut prev = flat(230, 0.9);
        prev.rgba[4] = 40;
        let mut cur = flat(30, 0.1);
        cur.rgba[4] = 200;
        let mut s = Shown { prev: prev.clone(), cur: cur.clone(), dims: (dim_prev, dim), light: 0.0 };
        let out = s.hand_over(&flat(0, 0.0), t);
        let after_dim = (1.0 - t) * dim_prev + t * dim;
        for i in [0, 4] {
            let before = (1.0 - t) * dim_prev * grade(spot(&prev, i)) + t * dim * grade(spot(&cur, i));
            let after = after_dim * grade(spot(&out, i));
            assert!((after - before).abs() < 0.003, "spot {i}: {after} vs {before}");
            let plain = after_dim * grade((1.0 - t) * spot(&prev, i) + t * spot(&cur, i));
            assert!((plain - before).abs() > 0.05, "spot {i}: mixing by blend alone jumps too");
        }
    }

    #[test]
    fn indexed_grid_vertices_match_the_original_corner_order() {
        let bytes = grid_index_bytes();
        assert_eq!(bytes.len(), GRID_INDEX_COUNT as usize * 2);
        let indices = bytes.as_chunks::<2>().0;
        let row_width = GRID + 1;
        let vertex = |index: u16| (u32::from(index) % row_width, u32::from(index) / row_width);

        for y in 0..GRID {
            for x in 0..GRID {
                let start = ((y * GRID + x) * 6) as usize;
                let actual: [(u32, u32); 6] = std::array::from_fn(|slot| {
                    vertex(u16::from_ne_bytes(indices[start + slot]))
                });
                let expected = [
                    (x, y),
                    (x + 1, y),
                    (x, y + 1),
                    (x, y + 1),
                    (x + 1, y),
                    (x + 1, y + 1),
                ];
                assert_eq!(actual, expected);
            }
        }
    }

    #[test]
    fn crop_at_odd_screen_edge_keeps_full_crop() {
        // 1007 px wide, 4 levels' grid (16): a panel running off the right edge, cut to
        // its right half by a clip.
        let full = [600, 100, 1100, 300];
        let show = [850, 100, 1007, 300];
        let (pad, snap) = (40, 16);
        let uncut = crop_px(full, full, pad, snap, [1007, 800]).unwrap();
        let cut = crop_px(show, full, pad, snap, [1007, 800]).unwrap();
        // x ends on the odd edge: the same crop as uncut, so the same pixel-to-texel mapping.
        assert_eq!([cut[0], cut[2]], [uncut[0], uncut[2]]);
        assert_eq!(cut[2], 1007);
        // y doesn't reach an edge: cut and on the grid.
        assert_eq!([cut[1], cut[3]], [48, 352]);
        // Away from the edge, the cut crop is smaller and on the grid.
        let mid = crop_px([300, 100, 400, 300], [200, 100, 700, 300], pad, snap, [1007, 800]).unwrap();
        assert_eq!([mid[0], mid[2]], [256, 448]);
        assert!(mid.iter().all(|v| v % snap == 0));
        // An even, aligned edge keeps the cut crop.
        let even = crop_px(show, full, pad, snap, [1024, 800]).unwrap();
        assert_eq!([even[0], even[2]], [800, 1024]);
        // The clip hides the odd edge, but the whole panel's crop still ends there: keep it.
        let hidden = crop_px([650, 100, 750, 300], full, pad, snap, [1007, 800]).unwrap();
        assert_eq!([hidden[0], hidden[2]], [uncut[0], uncut[2]]);
        assert_eq!([hidden[1], hidden[3]], [48, 352]);
    }

    #[test]
    fn blur_reach_covers_every_pass() {
        // One level: copy and show only.
        assert_eq!(blur_reach(1, 1.0), 4);
        // Two levels, offset 1: down from level 0 (2 px texels) and up from level 1 (4 px).
        assert_eq!(blur_reach(2, 1.0), 4 + 2 * 2 + 2 * 4);
        // Five levels, offset 2: 4 + 3*(2+4+8+16) + 3*(4+8+16+32).
        assert_eq!(blur_reach(5, 2.0), 4 + 90 + 180);
        // Grows with every level and with the sample distance.
        for n in 1..LEVELS {
            assert!(blur_reach(n + 1, 1.0) > blur_reach(n, 1.0));
            assert!(blur_reach(n, 2.0) >= blur_reach(n, 0.6));
        }
    }
}
