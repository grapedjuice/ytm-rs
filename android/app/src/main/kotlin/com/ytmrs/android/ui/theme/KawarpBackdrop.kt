package com.ytmrs.android.ui.theme

import android.graphics.Bitmap
import android.graphics.BitmapShader
import android.graphics.Paint
import android.graphics.RadialGradient as AndroidRadialGradient
import android.graphics.RectF
import android.graphics.RuntimeShader
import android.graphics.Shader
import android.graphics.Canvas as AndroidCanvas
import android.os.Build
import androidx.annotation.RequiresApi
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.ShaderBrush
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.ytm_android_ffi.FfiArtResult
import kotlin.math.cos
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sin

private const val ART_SIZE = 64

private fun createIdleBitmap(): Bitmap {
    val pixels = IntArray(ART_SIZE * ART_SIZE)
    for (y in 0 until ART_SIZE) {
        val fy = y.toFloat() / ART_SIZE.toFloat()
        for (x in 0 until ART_SIZE) {
            val fx = x.toFloat() / ART_SIZE.toFloat()
            val r = (40f + 70f * (1f - fy) * fx).toInt().coerceIn(0, 255)
            val g = (18f + 10f * fy).toInt().coerceIn(0, 255)
            val b = (46f + 60f * fy * (1f - fx)).toInt().coerceIn(0, 255)
            pixels[y * ART_SIZE + x] = (0xFF shl 24) or (r shl 16) or (g shl 8) or b
        }
    }
    return Bitmap.createBitmap(pixels, ART_SIZE, ART_SIZE, Bitmap.Config.ARGB_8888)
}

private fun rgbaToBitmap(rgba: ByteArray): Bitmap? {
    if (rgba.size < ART_SIZE * ART_SIZE * 4) return null
    val pixels = IntArray(ART_SIZE * ART_SIZE)
    var i = 0
    for (p in pixels.indices) {
        val r = rgba[i].toInt() and 0xFF
        val g = rgba[i + 1].toInt() and 0xFF
        val b = rgba[i + 2].toInt() and 0xFF
        val a = rgba[i + 3].toInt() and 0xFF
        pixels[p] = (a shl 24) or (r shl 16) or (g shl 8) or b
        i += 4
    }
    return Bitmap.createBitmap(pixels, ART_SIZE, ART_SIZE, Bitmap.Config.ARGB_8888)
}

/**
 * Port of `src/shader.rs` Kawarp animated album-art background.
 * Uses AGSL `RuntimeShader` on Android 13+ (API 33+) and smooth drifting crossfaded
 * `64x64` blurred covers on Android 8–12 (API 26–32).
 */
@Composable
fun KawarpBackdrop(
    art: FfiArtResult?,
    isPlaying: Boolean,
    dim: Float,
    reduceMotion: Boolean,
    modifier: Modifier = Modifier,
    animate: Boolean = true,
) {
    val idleBitmap = remember { createIdleBitmap() }
    var prevBitmap by remember { mutableStateOf(idleBitmap) }
    var currBitmap by remember { mutableStateOf(idleBitmap) }
    val blendAnim = remember { Animatable(1f) }
    // Read the crossfade in the draw phase, not in composition: the 850ms
    // fade used to recompose (and re-record) the full-screen layer every frame.
    val blend = remember(blendAnim) { blendAnim.asState() }
    var bgTime by remember { mutableFloatStateOf(0f) }

    LaunchedEffect(art) {
        val next = art?.let { rgbaToBitmap(it.rgba64x64) } ?: idleBitmap
        if (next != currBitmap) {
            prevBitmap = currBitmap
            currBitmap = next
            blendAnim.snapTo(0f)
            blendAnim.animateTo(
                targetValue = 1f,
                animationSpec = tween(durationMillis = 850, easing = LinearEasing),
            )
        }
    }

    LaunchedEffect(isPlaying, reduceMotion, animate) {
        if (!isPlaying || reduceMotion || !animate) return@LaunchedEffect
        val throttleCompat = Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU
        var lastNs = 0L
        var accumDt = 0f
        while (true) {
            withFrameNanos { ns ->
                if (lastNs != 0L) {
                    val dt = ((ns - lastNs) / 1_000_000_000f).coerceIn(0f, 0.05f)
                    if (throttleCompat) {
                        accumDt += dt
                        if (accumDt >= 0.05f) {
                            bgTime += accumDt
                            accumDt = 0f
                        }
                    } else {
                        bgTime += dt
                    }
                }
                lastNs = ns
            }
        }
    }

    Box(modifier = modifier.fillMaxSize().background(YtmTokens.Bg)) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU && !reduceMotion && animate) {
            KawarpAgslLayer(
                prevBitmap = prevBitmap,
                currBitmap = currBitmap,
                blend = blend,
                time = bgTime,
                dim = dim,
            )
        } else {
            KawarpCompatLayer(
                prevBitmap = prevBitmap,
                currBitmap = currBitmap,
                blend = blend,
                time = bgTime,
                dim = dim,
                reduceMotion = reduceMotion || !animate,
            )
        }
    }
}

@RequiresApi(Build.VERSION_CODES.TIRAMISU)
@Composable
private fun KawarpAgslLayer(
    prevBitmap: Bitmap,
    currBitmap: Bitmap,
    blend: State<Float>,
    time: Float,
    dim: Float,
) {
    val shader = remember { RuntimeShader(KAWARP_AGSL) }
    val shaderBrush = remember(shader) { ShaderBrush(shader) }
    val shaderA = remember(currBitmap) {
        BitmapShader(currBitmap, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP)
    }
    val shaderB = remember(prevBitmap) {
        BitmapShader(prevBitmap, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP)
    }

    Canvas(modifier = Modifier.fillMaxSize()) {
        shader.setInputShader("u_a", shaderA)
        shader.setInputShader("u_b", shaderB)
        shader.setFloatUniform("u_resolution", size.width.coerceAtLeast(1f), size.height.coerceAtLeast(1f))
        shader.setFloatUniform("u_blend", blend.value)
        shader.setFloatUniform("u_time", time)
        shader.setFloatUniform("u_dim", dim)
        shader.setFloatUniform("u_intensity", 0.28f)
        drawRect(brush = shaderBrush)
    }
}

private class CachedBackdrop(
    val source: Bitmap,
    val dim: Float,
    val widthPx: Int,
    val heightPx: Int,
    val image: ImageBitmap,
)

/**
 * Renders the settled static backdrop (art upscale + vignette at the given dim)
 * into a single bitmap at up to 960px wide. The art source is only 64x64, so
 * half resolution is visually indistinguishable but halves the cache render.
 */
private fun renderStaticBackdropBitmap(source: Bitmap, dim: Float, widthPx: Int, heightPx: Int): Bitmap {
    val scale = min(1f, 960f / widthPx.coerceAtLeast(1))
    val w = (widthPx * scale).roundToInt().coerceAtLeast(1)
    val h = (heightPx * scale).roundToInt().coerceAtLeast(1)
    val out = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
    val canvas = AndroidCanvas(out)
    canvas.drawColor(YtmTokens.Bg.toArgb())
    val artPaint = Paint(Paint.FILTER_BITMAP_FLAG).apply {
        alpha = (dim.coerceIn(0f, 1f) * 255f).roundToInt()
    }
    canvas.drawBitmap(source, null, RectF(0f, 0f, w.toFloat(), h.toFloat()), artPaint)
    val vignettePaint = Paint().apply {
        shader = AndroidRadialGradient(
            w * 0.5f,
            h * 0.45f,
            maxOf(w, h) * 0.78f,
            intArrayOf(android.graphics.Color.TRANSPARENT, YtmTokens.Bg.copy(alpha = 0.55f).toArgb()),
            floatArrayOf(0f, 1f),
            Shader.TileMode.CLAMP,
        )
    }
    canvas.drawRect(0f, 0f, w.toFloat(), h.toFloat(), vignettePaint)
    return out
}

@Composable
private fun KawarpCompatLayer(
    prevBitmap: Bitmap,
    currBitmap: Bitmap,
    blend: State<Float>,
    time: Float,
    dim: Float,
    reduceMotion: Boolean,
) {
    val prevImg: ImageBitmap = remember(prevBitmap) { prevBitmap.asImageBitmap() }
    val currImg: ImageBitmap = remember(currBitmap) { currBitmap.asImageBitmap() }

    // Static path (TV, where animate=false, and reduce-motion): once the
    // crossfade settles, render the backdrop once and blit the cached bitmap.
    // The live path re-runs a full-screen gradient + 64px upscale on every
    // frame, which dominates frame time on low-end TV GPUs whenever sibling
    // content (scrolling lists, focus changes) invalidates the screen.
    // Only the settled boolean is read in composition, so the 850ms fade
    // no longer recomposes this layer on every frame.
    val settled by remember { derivedStateOf { blend.value >= 0.999f } }
    val cacheable = reduceMotion && settled
    var cached by remember { mutableStateOf<CachedBackdrop?>(null) }

    BoxWithConstraints(modifier = Modifier.fillMaxSize()) {
        val widthPx = constraints.maxWidth
        val heightPx = constraints.maxHeight

        LaunchedEffect(currBitmap, dim, widthPx, heightPx, cacheable) {
            if (!cacheable || widthPx <= 0 || heightPx <= 0) return@LaunchedEffect
            val rendered = withContext(Dispatchers.Default) {
                renderStaticBackdropBitmap(currBitmap, dim, widthPx, heightPx)
            }
            cached = CachedBackdrop(currBitmap, dim, widthPx, heightPx, rendered.asImageBitmap())
        }

        Box(
            modifier = Modifier
                .fillMaxSize()
                // Own layer (alpha just below 1 forces one): scrolling content
                // invalidates its own layer only, so the backdrop texture is
                // composited instead of re-recorded every frame.
                .graphicsLayer(alpha = 0.999f)
                .drawWithCache {
                    val vignette = Brush.radialGradient(
                        colors = listOf(Color.Transparent, YtmTokens.Bg.copy(alpha = 0.55f)),
                        center = Offset(size.width * 0.5f, size.height * 0.45f),
                        radius = size.maxDimension * 0.78f,
                    )
                    onDrawBehind {
                        val blendValue = blend.value
                        val hit = cached
                        if (
                            cacheable && hit != null &&
                            hit.source === currBitmap && hit.dim == dim &&
                            hit.widthPx == size.width.roundToInt() &&
                            hit.heightPx == size.height.roundToInt()
                        ) {
                            drawImage(
                                image = hit.image,
                                dstSize = IntSize(size.width.roundToInt(), size.height.roundToInt()),
                                filterQuality = FilterQuality.Low,
                            )
                            return@onDrawBehind
                        }

                        val driftX = if (reduceMotion) 0f else sin(time * 0.25f) * size.width * 0.04f
                        val driftY = if (reduceMotion) 0f else cos(time * 0.20f) * size.height * 0.04f
                        val padW = (size.width * 0.14f).roundToInt()
                        val padH = (size.height * 0.14f).roundToInt()
                        val dstOffset = IntOffset((-padW / 2 + driftX.roundToInt()), (-padH / 2 + driftY.roundToInt()))
                        val dstSize = IntSize((size.width + padW).roundToInt(), (size.height + padH).roundToInt())

                        if (blendValue < 0.999f) {
                            drawImage(
                                image = prevImg,
                                dstOffset = dstOffset,
                                dstSize = dstSize,
                                alpha = (1f - blendValue) * dim,
                                filterQuality = FilterQuality.Medium,
                            )
                        }
                        drawImage(
                            image = currImg,
                            dstOffset = dstOffset,
                            dstSize = dstSize,
                            alpha = blendValue * dim,
                            filterQuality = FilterQuality.Medium,
                        )
                        drawRect(brush = vignette)
                    }
                },
        )
    }
}

private const val KAWARP_AGSL = """
uniform shader u_a;
uniform shader u_b;
uniform float2 u_resolution;
uniform float u_blend;
uniform float u_time;
uniform float u_dim;
uniform float u_intensity;

float3 mod289(float3 x) { return x - floor(x * (1.0 / 289.0)) * 289.0; }
float2 mod289_2(float2 x) { return x - floor(x * (1.0 / 289.0)) * 289.0; }
float3 permute(float3 x) { return mod289(((x * 34.0) + 1.0) * x); }

float snoise(float2 v) {
    const float4 C = float4(0.211324865405187, 0.366025403784439, -0.577350269189626, 0.024390243902439);
    float2 i = floor(v + dot(v, C.yy));
    float2 x0 = v - i + dot(i, C.xx);
    float2 i1 = (x0.x > x0.y) ? float2(1.0, 0.0) : float2(0.0, 1.0);
    float4 x12 = x0.xyxy + C.xxzz;
    x12.xy -= i1;
    i = mod289_2(i);
    float3 p = permute(permute(i.y + float3(0.0, i1.y, 1.0)) + i.x + float3(0.0, i1.x, 1.0));
    float3 m = max(0.5 - float3(dot(x0, x0), dot(x12.xy, x12.xy), dot(x12.zw, x12.zw)), 0.0);
    m = m * m;
    m = m * m;
    float3 x = 2.0 * fract(p * C.www) - 1.0;
    float3 h = abs(x) - 0.5;
    float3 ox = floor(x + 0.5);
    float3 a0 = x - ox;
    m *= 1.79284291400159 - 0.85373472095314 * (a0 * a0 + h * h);
    float3 g;
    g.x = a0.x * x0.x + h.x * x0.y;
    g.yz = a0.yz * x12.xz + h.yz * x12.yw;
    return 130.0 * dot(m, g);
}

float hash(float3 p) {
    p = fract(p * 0.1031);
    p += dot(p, p.zyx + 31.32);
    return fract((p.x + p.y) * p.z);
}

half4 main(float2 fragCoord) {
    float2 v_uv = fragCoord / u_resolution;
    float2 uv = (v_uv - 0.5) / 1.15 + 0.5;
    float t = u_time * 0.06;
    float centerWeight = 1.0 - smoothstep(0.0, 0.72, length(uv - 0.5));
    float n1 = snoise(uv * 0.45 + float2(t, t * 0.7));
    float n2 = snoise(uv * 0.45 + float2(-t * 0.8, t * 0.5) + float2(50.0, 50.0));
    float n3 = snoise(uv * 1.1 + float2(t * 1.2, -t) + float2(100.0, 0.0));
    float n4 = snoise(uv * 1.1 + float2(-t, t * 1.1) + float2(0.0, 100.0));
    float2 warp = float2(n1 * 0.65 + n3 * 0.35, n2 * 0.65 + n4 * 0.35) * centerWeight * u_intensity;
    float2 w = clamp(uv + warp, 0.0, 1.0) * 63.0 + 0.5;

    float3 colB = float3(u_b.eval(w).rgb);
    float3 colA = float3(u_a.eval(w).rgb);
    float3 color = mix(colB, colA, u_blend);

    float2 c = v_uv - 0.5;
    color *= 1.0 - dot(c, c) * 0.32;
    float gray = dot(color, float3(0.299, 0.587, 0.114));
    color = mix(float3(gray), color, 1.15);
    color *= u_dim;
    color += (hash(float3(floor(fragCoord), floor(u_time * 24.0))) - 0.5) * 0.012;
    color = clamp(color, 0.0, 1.0);
    return half4(color, 1.0);
}
"""
