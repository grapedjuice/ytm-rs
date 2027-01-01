//! The Sing worker: `ytm-rs --sing-worker <runtime dir> <model file> <model id> <ep> <threads>`.
//! A child process of the app's own binary, so ONNX Runtime (and DirectML, and the model's
//! memory) is only ever loaded here, and all of it goes back to the system when the app
//! stops it. It reads segments from stdin and writes their vocals to stdout (`proto`).

use std::ffi::OsString;
use std::io::{BufReader, BufWriter};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, anyhow, bail};
use half::f16;
use half::slice::HalfFloatSliceExt;
use half::vec::HalfFloatVecExt;
use ort::environment::Environment;
use ort::session::Session;
use ort::value::Tensor;
use realfft::num_complex::Complex32;
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};

use super::client::Ep;
use super::{MODEL_RATE, Model, proto};

pub const FLAG: &str = "--sing-worker";

/// Run the worker if the app was started as one. Never returns then.
pub fn run_if_asked() {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    if args.first().is_none_or(|a| a != FLAG) {
        return;
    }
    let code = match main(&args[1..]) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("sing worker: {e:#}");
            let _ = proto::write_failed(&mut std::io::stdout().lock(), &format!("{e:#}"));
            1
        }
    };
    std::process::exit(code);
}

fn main(args: &[OsString]) -> anyhow::Result<()> {
    let [runtime, model_file, model_id, ep, threads] = args else { bail!("usage: {FLAG} <runtime> <model> <id> <ep> <threads>") };
    let runtime = PathBuf::from(runtime);
    let model = super::model(&model_id.to_string_lossy()).ok_or_else(|| anyhow!("unknown model {model_id:?}"))?;
    let ep = Ep::from_arg(&ep.to_string_lossy()).ok_or_else(|| anyhow!("unknown ep {ep:?}"))?;
    let threads: usize = threads.to_string_lossy().parse().unwrap_or(2);
    lower_priority();
    end_with_app();

    let env = environment(&runtime, ep)?;
    let load = |half| Mdx::load(&env, Path::new(model_file), model, ep, threads, half);
    // On DirectML in 16-bit floats, half the memory. Not every GPU has them, and some get
    // them wrong: the model as it is then.
    let mut half = ep == Ep::DirectMl;
    let mut sep = match load(half) {
        Err(e) if half => {
            eprintln!("sing worker: no 16-bit floats: {e:#}");
            half = false;
            load(half)?
        }
        r => r?,
    };
    let mut out = BufWriter::with_capacity(1 << 20, std::io::stdout().lock());
    proto::write_ready(&mut out, ep.code())?;
    let mut input = BufReader::with_capacity(1 << 20, std::io::stdin().lock());
    while let Some((rate, l, r)) = proto::read_request(&mut input)? {
        let mut vocal = separate(&mut sep, rate, &l, &r);
        if half && let Err(e) = &vocal {
            eprintln!("sing worker: 16-bit floats failed: {e:#}");
            half = false;
            // Its memory goes back before the other takes its own.
            drop(sep);
            sep = load(half)?;
            vocal = separate(&mut sep, rate, &l, &r);
        }
        match vocal {
            Ok((vl, vr)) => proto::write_vocal(&mut out, &vl, &vr)?,
            // Unrecoverable for this session (DirectML's device lost, say): the app
            // starts another worker, on the CPU if this one was on the GPU.
            Err(e) => bail!(e),
        }
    }
    Ok(())
}

/// Nice the worker on Linux and macOS (on Windows the app starts it below normal).
fn lower_priority() {
    #[cfg(unix)]
    // SAFETY: setpriority on this process only.
    unsafe {
        libc::setpriority(libc::PRIO_PROCESS, 0, 10);
    }
}

/// A worker hung in the model (a GPU reset, say) ends when the app does, even one killed or
/// crashed: its stdin closing only ends a worker waiting for a segment. On Windows the
/// app's job object does this.
fn end_with_app() {
    #[cfg(unix)]
    {
        let parent = std::os::unix::process::parent_id();
        let _ = std::thread::Builder::new().name("sing-parent".into()).spawn(move || {
            while std::os::unix::process::parent_id() == parent {
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
            // SAFETY: ends this process at once, running nothing else.
            unsafe { libc::_exit(1) };
        });
    }
}

/// One segment at the song's `rate` in, its vocal at the same rate out.
fn separate(sep: &mut Mdx, rate: u32, l: &[f32], r: &[f32]) -> anyhow::Result<(Vec<f32>, Vec<f32>)> {
    let n = l.len();
    if n == 0 {
        return Ok((Vec::new(), Vec::new()));
    }
    let seg = sep.seg_len();
    let (mut ml, mut mr) = if rate == MODEL_RATE { (l.to_vec(), r.to_vec()) } else { resample(l, r, rate, MODEL_RATE)? };
    ml.resize(seg, 0.0);
    mr.resize(seg, 0.0);
    let (mut vl, mut vr) = sep.run(&ml, &mr)?;
    if rate != MODEL_RATE {
        // Only what the segment had, back at its rate.
        let used = ((n as u64 * MODEL_RATE as u64).div_ceil(rate as u64) as usize + 64).min(seg);
        (vl, vr) = resample(&vl[..used], &vr[..used], MODEL_RATE, rate)?;
    }
    vl.resize(n, 0.0);
    vr.resize(n, 0.0);
    Ok((vl, vr))
}

/// Stereo from `from` to `to` Hz, delay-compensated (rubato's `process_all`).
pub fn resample(l: &[f32], r: &[f32], from: u32, to: u32) -> anyhow::Result<(Vec<f32>, Vec<f32>)> {
    use rubato::Resampler;
    let frames = l.len();
    let inter: Vec<f32> = l.iter().zip(r).flat_map(|(a, b)| [*a, *b]).collect();
    let mut fft = rubato::Fft::<f32>::new(from as usize, to as usize, 1024, 2, rubato::FixedSync::Both)?;
    let input = rubato::audioadapter_buffers::direct::InterleavedSlice::new(&inter, 2, frames)?;
    let mut out = fft.process_all(&input, frames, None)?.take_data();
    // Its length rounds up in floating point, one frame over where the ratio is exact.
    out.truncate((frames as u64 * to as u64).div_ceil(from as u64) as usize * 2);
    Ok((out.iter().step_by(2).copied().collect(), out.iter().skip(1).step_by(2).copied().collect()))
}

/// ONNX Runtime, loaded from `runtime`: once in a process.
fn environment(runtime: &Path, ep: Ep) -> anyhow::Result<Environment> {
    let lib = runtime.join(super::install::RUNTIME_LIB);
    if ep == Ep::DirectMl {
        ort::util::preload_dylib(runtime.join("DirectML.dll")).map_err(|e| anyhow!("{e}")).context("load DirectML.dll")?;
    }
    ort::init_from(&lib).map_err(|e| anyhow!("load {}: {e}", lib.display()))?.with_name("ytm-rs-sing").build().map_err(|e| anyhow!("{e}"))
}

/// MDX-Net: the STFT is outside the graph. Input and output `[1, 4, dim_f, dim_t]` with
/// channels (L re, L im, R re, R im), periodic Hann, hop 1024, centered (reflect pad).
struct Mdx {
    s: Session,
    m: &'static Model,
    /// The model runs in 16-bit floats.
    half: bool,
    fwd: Arc<dyn RealToComplex<f32>>,
    inv: Arc<dyn ComplexToReal<f32>>,
    win: Vec<f32>,
    inp: String,
    out: String,
}

impl Mdx {
    fn load(env: &Environment, model_file: &Path, m: &'static Model, ep: Ep, threads: usize, half: bool) -> anyhow::Result<Self> {
        let e = |e: ort::Error<ort::session::builder::SessionBuilder>| anyhow!("{e}");
        let mut b = Session::builder(env)
            .map_err(|e| anyhow!("{e}"))?
            .with_optimization_level(ort::session::builder::GraphOptimizationLevel::Level3)
            .map_err(e)?
            .with_dimension_override("batch_size", 1)
            .map_err(e)?;
        b = match ep {
            #[cfg(windows)]
            Ep::DirectMl => b
                .with_memory_pattern(false)
                .map_err(e)?
                .with_parallel_execution(false)
                .map_err(e)?
                .with_execution_providers([ort::ep::DirectML::default().build().error_on_failure()])
                .map_err(e)?,
            #[cfg(target_os = "macos")]
            Ep::CoreMl => b.with_intra_threads(threads).map_err(e)?.with_execution_providers([ort::ep::CoreML::default().build().error_on_failure()]).map_err(e)?,
            // Without the memory arena and the pattern laid out in it: they take more than the
            // model works in, and keep it all between segments, 2.6 GB with All vocals.
            _ => b
                .with_intra_threads(threads)
                .map_err(e)?
                .with_inter_threads(1)
                .map_err(e)?
                .with_intra_op_spinning(false)
                .map_err(e)?
                .with_memory_pattern(false)
                .map_err(e)?
                .with_execution_providers([ort::ep::CPU::default().with_arena_allocator(false).build()])
                .map_err(e)?,
        };
        let s = if half {
            // An operation the GPU can't do in 16 bits would go to the CPU, far slower:
            // the session fails instead.
            b = b.with_disable_cpu_fallback().map_err(e)?;
            let model = std::fs::read(model_file).with_context(|| format!("read {}", model_file.display()))?;
            b.commit_from_memory(&super::fp16::from_f32(&model)?)
        } else {
            b.commit_from_file(model_file)
        }
        .map_err(|e| anyhow!("{e}"))?;
        let inp = s.inputs().first().ok_or_else(|| anyhow!("model without inputs"))?.name().to_string();
        let out = s.outputs().first().ok_or_else(|| anyhow!("model without outputs"))?.name().to_string();
        let mut p = RealFftPlanner::<f32>::new();
        let n = m.n_fft;
        let win = (0..n).map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / n as f32).cos()).collect();
        Ok(Self { fwd: p.plan_fft_forward(n), inv: p.plan_fft_inverse(n), s, m, half, win, inp, out })
    }

    fn seg_len(&self) -> usize {
        self.m.seg_len()
    }

    /// Spectrogram of one channel, cut to dim_f bins, bins 0..3 zeroed (as UVR does).
    fn stft(&self, x: &[f32]) -> Vec<Vec<Complex32>> {
        let (n_fft, hop) = (self.m.n_fft, super::HOP);
        let pad = n_fft / 2;
        let l = x.len() as i64;
        let p: Vec<f32> = (0..x.len() + 2 * pad)
            .map(|i| {
                let j = i as i64 - pad as i64;
                let j = if j < 0 { -j } else if j >= l { 2 * (l - 1) - j } else { j };
                x[j.clamp(0, l - 1) as usize]
            })
            .collect();
        let mut frame = self.fwd.make_input_vec();
        let mut spec = self.fwd.make_output_vec();
        (0..self.m.dim_t)
            .map(|t| {
                let o = t * hop;
                for (i, f) in frame.iter_mut().enumerate() {
                    *f = p[o + i] * self.win[i];
                }
                let _ = self.fwd.process(&mut frame, &mut spec);
                let mut s = spec[..self.m.dim_f].to_vec();
                for v in s.iter_mut().take(3) {
                    *v = Complex32::new(0.0, 0.0);
                }
                s
            })
            .collect()
    }

    fn istft(&self, frames: &[Vec<Complex32>], len: usize) -> Vec<f32> {
        let (n_fft, hop) = (self.m.n_fft, super::HOP);
        let pad = n_fft / 2;
        let mut y = vec![0f32; len + 2 * pad + n_fft];
        let mut wss = vec![0f32; y.len()];
        let mut spec = self.inv.make_input_vec();
        let mut out = self.inv.make_output_vec();
        let scale = 1.0 / n_fft as f32;
        for (t, f) in frames.iter().enumerate() {
            spec.iter_mut().for_each(|v| *v = Complex32::new(0.0, 0.0));
            spec[..self.m.dim_f].copy_from_slice(f);
            spec[0].im = 0.0;
            let _ = self.inv.process(&mut spec, &mut out);
            let o = t * hop;
            for i in 0..n_fft {
                y[o + i] += out[i] * scale * self.win[i];
                wss[o + i] += self.win[i] * self.win[i];
            }
        }
        (0..len).map(|i| y[i + pad] / wss[i + pad].max(1e-8)).collect()
    }

    fn run(&mut self, l: &[f32], r: &[f32]) -> anyhow::Result<(Vec<f32>, Vec<f32>)> {
        let (df, dt) = (self.m.dim_f, self.m.dim_t);
        let specs = [self.stft(l), self.stft(r)];
        let mut data = vec![0f32; 4 * df * dt];
        for (c, spec) in specs.iter().enumerate() {
            for (t, frame) in spec.iter().enumerate() {
                for (f, v) in frame.iter().enumerate() {
                    data[((2 * c) * df + f) * dt + t] = v.re;
                    data[((2 * c + 1) * df + f) * dt + t] = v.im;
                }
            }
        }
        let shape = [1usize, 4, df, dt];
        let tensor = if self.half {
            Tensor::from_array((shape, Vec::<f16>::from_f32_slice(&data))).map(Tensor::into_dyn)
        } else {
            Tensor::from_array((shape, data)).map(Tensor::into_dyn)
        }
        .map_err(|e| anyhow!("{e}"))?;
        let outs = self.s.run(ort::inputs![self.inp.as_str() => tensor]).map_err(|e| anyhow!("{e}"))?;
        let out = &outs[self.out.as_str()];
        let y = if self.half { out.try_extract_tensor::<f16>().map(|(_, y)| y.to_f32_vec()) } else { out.try_extract_tensor::<f32>().map(|(_, y)| y.to_vec()) }.map_err(|e| anyhow!("{e}"))?;
        drop(outs);
        if self.half && !y.iter().all(|v| v.is_finite()) {
            bail!("model output that isn't numbers");
        }
        if y.len() != 4 * df * dt {
            bail!("model output of {} values, not {}", y.len(), 4 * df * dt);
        }
        let comp = self.m.compensate;
        let len = l.len();
        let mut res = specs.iter().enumerate().map(|(c, spec)| {
            let frames: Vec<Vec<Complex32>> = (0..dt)
                .map(|t| {
                    (0..df)
                        .map(|f| {
                            let p = Complex32::new(y[((2 * c) * df + f) * dt + t], y[((2 * c + 1) * df + f) * dt + t]) * comp;
                            // Karaoke models give the instrumental (with backing vocals): the
                            // lead vocal is the input spectrum minus it.
                            if self.m.primary_vocals { p } else { spec[t][f] - p }
                        })
                        .collect()
                })
                .collect();
            self.istft(&frames, len)
        });
        let vl = res.next().unwrap_or_default();
        let vr = res.next().unwrap_or_default();
        Ok((vl, vr))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Resampling there and back keeps a segment where it was: no lag the vocal would then
    /// carry against the song.
    #[test]
    fn resampling_keeps_the_timing() {
        let n = 48_000;
        let tone: Vec<f32> = (0..n).map(|i| (i as f32 * 2.0 * std::f32::consts::PI * 440.0 / 48_000.0).sin() * 0.5).collect();
        let (l, r) = resample(&tone, &tone, 48_000, MODEL_RATE).unwrap();
        assert_eq!(l.len(), 44_100);
        assert_eq!(l, r);
        let (back, _) = resample(&l, &r, MODEL_RATE, 48_000).unwrap();
        assert_eq!(back.len(), n);
        // Best lag within ±20 samples is 0.
        let err = |lag: i64| -> f32 { (1000..n - 1000).map(|i| (back[i] - tone[(i as i64 + lag) as usize]).abs()).sum() };
        let best = (-20..=20).min_by(|a, b| err(*a).total_cmp(&err(*b))).unwrap();
        assert_eq!(best, 0);
        assert!(err(0) / ((n - 2000) as f32) < 1e-3, "{}", err(0));
    }
}
