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

    var preset: Int // 0=Low, 1=Medium, 2=High, 3=Ultra
        get() = prefs.getInt("gfx_preset", 2).coerceIn(0, 3)
        set(v) = prefs.edit().putInt("gfx_preset", v.coerceIn(0, 3)).apply()

    var resScale: Int // 75, 85, 100
        get() = prefs.getInt("gfx_res_scale", 100).coerceIn(60, 100)
        set(v) = prefs.edit().putInt("gfx_res_scale", v.coerceIn(60, 100)).apply()

    var sectorLimit: Int // 1, 2, 4, 6
        get() = prefs.getInt("gfx_sector_limit", 4).coerceIn(1, 6)
        set(v) = prefs.edit().putInt("gfx_sector_limit", v.coerceIn(1, 6)).apply()

    var fpsTarget: Int // 30, 45, 60
        get() = prefs.getInt("gfx_fps_target", 60).coerceIn(30, 60)
        set(v) = prefs.edit().putInt("gfx_fps_target", v.coerceIn(30, 60)).apply()

    var aiCount: Int // 0, 4, 6, 10
        get() = prefs.getInt("gfx_ai_count", 6).coerceIn(0, 10)
        set(v) = prefs.edit().putInt("gfx_ai_count", v.coerceIn(0, 10)).apply()

    var debugHud: Boolean
        get() = prefs.getBoolean("ui_debug_hud_v4", false)
        set(v) = prefs.edit().putBoolean("ui_debug_hud_v4", v).apply()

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

    var lastGfxReport: String
        get() = prefs.getString("last_gfx_report", "") ?: ""
        set(v) = prefs.edit().putString("last_gfx_report", v).apply()

    // --- Cabin Adjustments ---
    var cabSeatHeight: Float // -0.25 .. +0.25 m
        get() = prefs.getFloat("cab_seat_height", 0f).coerceIn(-0.25f, 0.25f)
        set(v) = prefs.edit().putFloat("cab_seat_height", v.coerceIn(-0.25f, 0.25f)).apply()

    var cabSeatPitch: Float // -12 .. +12 deg
        get() = prefs.getFloat("cab_seat_pitch", 0f).coerceIn(-12f, 12f)
        set(v) = prefs.edit().putFloat("cab_seat_pitch", v.coerceIn(-12f, 12f)).apply()

    // --- Truck Upgrades ---
    var truckPaint: String
        get() = prefs.getString("truck_paint", "Crimson Red") ?: "Crimson Red"
        set(v) = prefs.edit().putString("truck_paint", v).apply()

    var truckEngineHp: Int
        get() = prefs.getInt("truck_engine_hp", 500)
        set(v) = prefs.edit().putInt("truck_engine_hp", v).apply()

    var truckTransmission: String
        get() = prefs.getString("truck_transmission", "12-Speed Auto") ?: "12-Speed Auto"
        set(v) = prefs.edit().putString("truck_transmission", v).apply()

    // --- Radio / Audio ---
    var ambientVolume: Float
        get() = prefs.getFloat("audio_ambient_vol", 0.55f).coerceIn(0f, 1f)
        set(v) = prefs.edit().putFloat("audio_ambient_vol", v.coerceIn(0f, 1f)).apply()

    var radioStation: String
        get() = prefs.getString("radio_station", "Southwest Country") ?: "Southwest Country"
        set(v) = prefs.edit().putString("radio_station", v).apply()

    var radioEnabled: Boolean
        get() = prefs.getBoolean("radio_enabled", true)
        set(v) = prefs.edit().putBoolean("radio_enabled", v).apply()

    // --- Economy / Progress / Profile / Save Slots ---
    var loanUsd: Int
        get() = prefs.getInt("bank_loan_usd", 0).coerceAtLeast(0)
        set(v) = prefs.edit().putInt("bank_loan_usd", v.coerceAtLeast(0)).apply()

    var deliveriesCount: Int
        get() = prefs.getInt("stat_deliveries", 3).coerceAtLeast(0)
        set(v) = prefs.edit().putInt("stat_deliveries", v.coerceAtLeast(0)).apply()

    var totalMiles: Int
        get() = prefs.getInt("stat_miles", 412).coerceAtLeast(0)
        set(v) = prefs.edit().putInt("stat_miles", v.coerceAtLeast(0)).apply()

    var profileName: String
        get() = prefs.getString("profile_name", "Driver 1") ?: "Driver 1"
        set(v) = prefs.edit().putString("profile_name", v.ifBlank { "Driver 1" }).apply()

    var homeGarage: String
        get() = prefs.getString("home_garage", selectedCity.ifBlank { "nogales" }) ?: "nogales"
        set(v) = prefs.edit().putString("home_garage", v).apply()

    var activeJobLabel: String
        get() = prefs.getString("active_job_label", "") ?: ""
        set(v) = prefs.edit().putString("active_job_label", v).apply()

    var driverNote: String
        get() = prefs.getString("driver_note", "") ?: ""
        set(v) = prefs.edit().putString("driver_note", v).apply()

    fun saveSlot(slot: Int) {
        val ts = java.text.SimpleDateFormat("MMM dd HH:mm", java.util.Locale.US).format(java.util.Date())
        prefs.edit()
            .putString("slot_${slot}_ts", ts)
            .putString("slot_${slot}_city", selectedCity.ifBlank { "nogales" })
            .putString("slot_${slot}_truck", selectedTruck)
            .putInt("slot_${slot}_bal", balanceUsd)
            .putInt("slot_${slot}_loan", loanUsd)
            .putInt("slot_${slot}_miles", totalMiles)
            .putInt("slot_${slot}_deliv", deliveriesCount)
            .apply()
    }

    fun slotSummary(slot: Int): String? {
        val ts = prefs.getString("slot_${slot}_ts", null) ?: return null
        val city = prefs.getString("slot_${slot}_city", "nogales") ?: "nogales"
        val bal = prefs.getInt("slot_${slot}_bal", balanceUsd)
        return "$ts • ${city.replace('_', ' ').uppercase()} • \$$bal"
    }

    fun loadSlot(slot: Int): Boolean {
        if (prefs.getString("slot_${slot}_ts", null) == null) return false
        selectedCity = prefs.getString("slot_${slot}_city", selectedCity) ?: selectedCity
        selectedTruck = prefs.getString("slot_${slot}_truck", selectedTruck) ?: selectedTruck
        balanceUsd = prefs.getInt("slot_${slot}_bal", balanceUsd)
        loanUsd = prefs.getInt("slot_${slot}_loan", loanUsd)
        totalMiles = prefs.getInt("slot_${slot}_miles", totalMiles)
        deliveriesCount = prefs.getInt("slot_${slot}_deliv", deliveriesCount)
        return true
    }

    fun presetLabel(): String = when (preset) {
        0 -> "Low"
        2 -> "High"
        3 -> "Ultra"
        else -> "Medium"
    }
}
