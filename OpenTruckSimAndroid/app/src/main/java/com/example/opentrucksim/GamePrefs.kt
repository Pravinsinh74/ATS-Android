package com.example.opentrucksim

import android.content.Context

/**
 * Persistent player profile and Graphics/Audio/Controls settings stored in SharedPreferences.
 */
class GamePrefs(context: Context) {
    private val prefs = context.getSharedPreferences("ots_prefs", Context.MODE_PRIVATE)

    var gameDir: String
        get() = prefs.getString("game_dir", "") ?: ""
        set(v) = prefs.edit().putString("game_dir", v).apply()

    var balanceUsd: Int
        get() = prefs.getInt("balance_usd", 12500)
        set(v) = prefs.edit().putInt("balance_usd", v.coerceAtLeast(0)).apply()

    var selectedTruck: String
        get() = prefs.getString("selected_truck", "kenworth_w900") ?: "kenworth_w900"
        set(v) = prefs.edit().putString("selected_truck", v).apply()

    var selectedCity: String
        get() = prefs.getString("selected_city", "") ?: ""
        set(v) = prefs.edit().putString("selected_city", v).apply()

    var preset: Int // 0=Low, 1=Medium, 2=High
        get() = prefs.getInt("gfx_preset", 1).coerceIn(0, 2)
        set(v) = prefs.edit().putInt("gfx_preset", v.coerceIn(0, 2)).apply()

    var resScale: Int // 75, 85, 100
        get() = prefs.getInt("gfx_res_scale", 100).coerceIn(60, 100)
        set(v) = prefs.edit().putInt("gfx_res_scale", v.coerceIn(60, 100)).apply()

    var sectorLimit: Int // 1, 2, 4
        get() = prefs.getInt("gfx_sector_limit", 4).coerceIn(1, 4)
        set(v) = prefs.edit().putInt("gfx_sector_limit", v.coerceIn(1, 4)).apply()

    var fpsTarget: Int // 30, 45, 60
        get() = prefs.getInt("gfx_fps_target", 60).coerceIn(30, 60)
        set(v) = prefs.edit().putInt("gfx_fps_target", v.coerceIn(30, 60)).apply()

    var aiCount: Int // 0, 4, 6, 10
        get() = prefs.getInt("gfx_ai_count", 6).coerceIn(0, 10)
        set(v) = prefs.edit().putInt("gfx_ai_count", v.coerceIn(0, 10)).apply()

    var debugHud: Boolean
        get() = prefs.getBoolean("ui_debug_hud_v3", false)
        set(v) = prefs.edit().putBoolean("ui_debug_hud_v3", v).apply()

    var engineVolume: Float // 0..1
        get() = prefs.getFloat("audio_volume", 0.75f).coerceIn(0f, 1f)
        set(v) = prefs.edit().putFloat("audio_volume", v.coerceIn(0f, 1f)).apply()

    var audioMuted: Boolean
        get() = prefs.getBoolean("audio_muted", false)
        set(v) = prefs.edit().putBoolean("audio_muted", v).apply()

    var steerSens: Float // 0.4..1.8
        get() = prefs.getFloat("ctrl_steer_sens", 1.0f).coerceIn(0.4f, 1.8f)
        set(v) = prefs.edit().putFloat("ctrl_steer_sens", v.coerceIn(0.4f, 1.8f)).apply()

    var fovDeg: Float // 50..85
        get() = prefs.getFloat("cam_fov_deg", 60f).coerceIn(50f, 85f)
        set(v) = prefs.edit().putFloat("cam_fov_deg", v.coerceIn(50f, 85f)).apply()

    fun presetLabel(): String = when (preset) {
        0 -> "Low"
        2 -> "High"
        else -> "Medium"
    }
}
