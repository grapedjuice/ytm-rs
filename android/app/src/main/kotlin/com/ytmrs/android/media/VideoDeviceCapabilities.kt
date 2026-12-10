package com.ytmrs.android.media

import android.app.ActivityManager
import android.content.Context
import android.os.Build

data class VideoHardwareProfile(
    val isLegacyOrLowRam: Boolean,
    val autoMaxHeight: Int,
    val autoMaxFps: Int,
)

internal fun computeVideoHardwareProfile(
    sdkInt: Int,
    isLowRamDevice: Boolean,
    cpuCores: Int,
    maxDisplayShortSidePx: Int,
): VideoHardwareProfile {
    val legacy = isLowRamDevice || sdkInt < 29 || cpuCores <= 4
    var maxHeight = if (legacy) 720 else 1080
    if (maxDisplayShortSidePx in 1..720) {
        maxHeight = minOf(maxHeight, 720)
    }
    val maxFps = if (legacy) 30 else 60
    return VideoHardwareProfile(
        isLegacyOrLowRam = legacy,
        autoMaxHeight = maxHeight,
        autoMaxFps = maxFps,
    )
}

fun detectVideoHardwareProfile(context: Context): VideoHardwareProfile {
    val am = context.getSystemService(Context.ACTIVITY_SERVICE) as? ActivityManager
    val isLowRam = am?.isLowRamDevice ?: false
    val cores = Runtime.getRuntime().availableProcessors().coerceAtLeast(1)
    val metrics = context.resources.displayMetrics
    val shortSide = minOf(metrics.widthPixels, metrics.heightPixels)
    return computeVideoHardwareProfile(
        sdkInt = Build.VERSION.SDK_INT,
        isLowRamDevice = isLowRam,
        cpuCores = cores,
        maxDisplayShortSidePx = shortSide,
    )
}
