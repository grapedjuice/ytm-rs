package com.ytmrs.android.ui

import android.app.UiModeManager
import android.content.Context
import android.content.res.Configuration
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext

enum class DeviceFormFactor(val label: String) {
    Phone("Phone"),
    Tv("Android TV"),
    CarBox("Car Box / Head Unit"),
}

data class DeviceDisplayProfile(
    val formFactor: DeviceFormFactor,
    val isUltraWideShort: Boolean,
    val widthDp: Int,
    val heightDp: Int,
)

@Composable
fun rememberDeviceDisplayProfile(): DeviceDisplayProfile {
    val context = LocalContext.current
    val config = LocalConfiguration.current
    val widthDp = config.screenWidthDp
    val heightDp = config.screenHeightDp

    return remember(context, widthDp, heightDp) {
        val uiModeManager = context.getSystemService(Context.UI_MODE_SERVICE) as? UiModeManager
        val isTv = uiModeManager?.currentModeType == Configuration.UI_MODE_TYPE_TELEVISION
        val formFactor = when {
            isTv -> DeviceFormFactor.Tv
            widthDp < 600 -> DeviceFormFactor.Phone
            else -> DeviceFormFactor.CarBox
        }
        val isUltraWideShort = formFactor == DeviceFormFactor.CarBox && heightDp < 520 && widthDp >= 600
        DeviceDisplayProfile(
            formFactor = formFactor,
            isUltraWideShort = isUltraWideShort,
            widthDp = widthDp,
            heightDp = heightDp,
        )
    }
}
