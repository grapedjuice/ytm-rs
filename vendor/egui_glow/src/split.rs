//! ytm-rs: uploads in small pieces, for AMD's OpenGL driver on Windows.
//!
//! That driver sends an upload of more than 16 KB through a 16 MB ring buffer, which it writes
//! from end to end. After some seconds of drawing all of the ring is in memory, and it stays
//! there. Uploads of 16 KB or less don't use it, so on that driver vertices, indices and pixels
//! go up in pieces of at most 16 KB. On every other driver these are single calls, as in the
//! original crate.

#![expect(unsafe_code)]

use std::sync::OnceLock;

use glow::HasContext as _;

/// The biggest upload that stays out of the ring buffer, in bytes.
const PIECE: usize = 16 * 1024;

/// Is this AMD's own driver for Windows? Asked once: every context here is on the same driver.
fn has_ring(gl: &glow::Context) -> bool {
    static HAS_RING: OnceLock<bool> = OnceLock::new();
    *HAS_RING.get_or_init(|| {
        cfg!(target_os = "windows")
            && unsafe { gl.get_parameter_string(glow::VENDOR) } == "ATI Technologies Inc."
    })
}

/// Do these pixels go up in bands of rows? Not when one row alone is too big for a piece: it
/// would go through the ring buffer either way.
fn in_bands(gl: &glow::Context, width: usize, data: &[u8]) -> bool {
    data.len() > PIECE && width * 4 <= PIECE && has_ring(gl)
}

/// Fills the bound buffer, with new storage each time (`GL_STREAM_DRAW`).
///
/// # Safety
/// The context is current and a buffer is bound to `target`.
pub unsafe fn buffer(gl: &glow::Context, target: u32, data: &[u8]) {
    unsafe {
        if data.len() <= PIECE || !has_ring(gl) {
            gl.buffer_data_u8_slice(target, data, glow::STREAM_DRAW);
            return;
        }
        // New storage first, as the single call gives: draws still in flight keep the old one.
        gl.buffer_data_size(target, data.len() as i32, glow::STREAM_DRAW);
        for (i, piece) in data.chunks(PIECE).enumerate() {
            gl.buffer_sub_data_u8_slice(target, (i * PIECE) as i32, piece);
        }
    }
}

/// Makes new storage for the bound 2D texture and fills it with `data`, four bytes a pixel.
///
/// # Safety
/// As for [`sub_image`], but the texture needs no storage yet.
pub unsafe fn image(
    gl: &glow::Context,
    internal_format: i32,
    [w, h]: [usize; 2],
    format: u32,
    data: &[u8],
) {
    let in_bands = in_bands(gl, w, data);
    unsafe {
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            internal_format,
            w as i32,
            h as i32,
            0,
            format,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice((!in_bands).then_some(data)),
        );
        if in_bands {
            sub_image(gl, [0, 0], [w, h], format, data);
        }
    }
}

/// Fills a part of the bound 2D texture with `data`, four bytes a pixel.
///
/// # Safety
/// The context is current, the part is inside the texture's storage, `data` is `w * h * 4`
/// bytes, and no unpack buffer or row length is set.
pub unsafe fn sub_image(
    gl: &glow::Context,
    [x, y]: [usize; 2],
    [w, h]: [usize; 2],
    format: u32,
    data: &[u8],
) {
    let upload = |y: usize, h: usize, data: &[u8]| unsafe {
        gl.tex_sub_image_2d(
            glow::TEXTURE_2D,
            0,
            x as i32,
            y as i32,
            w as i32,
            h as i32,
            format,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(Some(data)),
        );
    };
    if !in_bands(gl, w, data) {
        upload(y, h, data);
        return;
    }
    let row = w * 4;
    let rows = PIECE / row;
    for (i, band) in data.chunks(rows * row).enumerate() {
        upload(y + i * rows, band.len() / row, band);
    }
}
