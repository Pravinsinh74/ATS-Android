package com.example.opentrucksim

import android.view.Surface

class OtsNativeBridge {
    @Volatile
    var isLoaded: Boolean = false
        private set

    @Volatile
    var loadError: String? = null
        private set

    fun ensureLoaded(): Boolean {
        if (isLoaded) return true
        return synchronized(this) {
            if (isLoaded) return@synchronized true
            try {
                System.loadLibrary("ots_android_jni")
                isLoaded = true
                loadError = null
                true
            } catch (t: Throwable) {
                loadError = "${t.javaClass.name}: ${t.message ?: "unknown error"}\n${t.stackTraceToString()}"
                false
            }
        }
    }

    external fun nativeProbeVulkan(surface: Surface?): String
    external fun nativeProbeGameDir(path: String): String
    external fun nativeBcSelfTest(): String
    external fun nativeInspectFormats(path: String): String
    external fun nativeExportFixture(path: String, fallbackDir: String): String
    external fun nativeExportTruckFixture(path: String, fallbackDir: String): String
    external fun nativeTestFullRenderer(surface: Surface?, width: Int, height: Int): String

    external fun nativeWorldStart(
        gameDir: String,
        cacheDir: String,
        surface: Surface?,
        width: Int,
        height: Int,
        outMsg: Array<String>
    ): Long

    external fun nativeWorldStartEx(
        gameDir: String,
        cacheDir: String,
        truckId: String,
        startCity: String,
        surface: Surface?,
        width: Int,
        height: Int,
        resScale: Int,
        preset: Int,
        sectorLimit: Int,
        aiCount: Int,
        fovDeg: Float,
        steerSens: Float,
        outMsg: Array<String>
    ): Long

    external fun nativeDiscoverTrucks(gameDir: String): String
    external fun nativeExtractUiAssets(gameDir: String, outDir: String): String
    external fun nativeExportUiFixture(path: String, fallbackDir: String): String
    external fun nativeListCities(gameDir: String): String
    external fun nativeListJobs(gameDir: String): String

    external fun nativeWorldStep(
        handle: Long,
        fwd: Float,
        strafe: Float,
        lift: Float,
        dyaw: Float,
        dpitch: Float,
        dt: Float
    ): String

    external fun nativeWorldInput(
        handle: Long,
        throttle: Float,
        brake: Float,
        steer: Float,
        camMode: Int
    )

    external fun nativeWorldAudioState(handle: Long, outState: FloatArray)
    external fun nativeWorldCycleJob(handle: Long): String
    external fun nativeWorldSetJob(handle: Long, jobIdx: Int): String
    external fun nativeWorldCycleCity(handle: Long): String
    external fun nativeWorldMinimap(handle: Long): String
    external fun nativeWorldTeleportCity(handle: Long, cityName: String): String
    external fun nativeWorldApplySettings(
        handle: Long,
        fovDeg: Float,
        steerSens: Float,
        sectorLimit: Int,
        aiCount: Int
    )
    external fun nativeWorldResize(handle: Long, width: Int, height: Int)
    external fun nativeWorldStop(handle: Long)
    external fun nativeMenuStart(gameDir: String, cacheDir: String, truckId: String, surface: Surface?, width: Int, height: Int): Long
    external fun nativeMenuStep(handle: Long, dt: Float): Int
    external fun nativeMenuStop(handle: Long)
}
