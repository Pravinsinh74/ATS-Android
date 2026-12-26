package com.example.opentrucksim

import android.annotation.SuppressLint
import android.graphics.Color
import android.graphics.Typeface
import android.os.Bundle
import android.view.Gravity
import android.view.MotionEvent
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.WindowManager
import android.widget.Button
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import android.widget.Toast
import androidx.appcompat.app.AppCompatActivity
import java.io.File
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.math.roundToInt

/**
 * Dedicated interactive 3D Vulkan Truck Showroom (Vehicle Browser), separate from Truck Manager.
 * Features touch-drag 360-degree orbit, zoom buttons, truck switcher tabs, compact spec card,
 * and pinned SELECT / BACK footer.
 */
class VehicleBrowserActivity : AppCompatActivity(), SurfaceHolder.Callback {

    private val bridge = OtsNativeBridge()
    private val prefs by lazy { GamePrefs(this) }

    private lateinit var surfaceView: SurfaceView
    private lateinit var statusTv: TextView
    private lateinit var specTitle: TextView
    private lateinit var specBody: LinearLayout
    private lateinit var tabBar: LinearLayout

    private val trucks = listOf(
        "kenworth_w900" to "Kenworth W900",
        "kenworth_t680" to "Kenworth T680",
        "peterbilt_389" to "Peterbilt 389",
        "peterbilt_579" to "Peterbilt 579",
    )
    private var selectedTruckId: String = "kenworth_w900"

    private val running = AtomicBoolean(false)
    private var renderThread: Thread? = null
    @Volatile private var activeHandle: Long = 0L
    @Volatile private var surfaceW: Int = 854
    @Volatile private var surfaceH: Int = 480
    @Volatile private var camYaw: Float = 42f
    @Volatile private var camPitch: Float = 12f
    @Volatile private var camDist: Float = 12.2f
    @Volatile private var pendingSwitchId: String? = null

    private var lastX = 0f
    private var lastY = 0f
    private val tabViews = mutableListOf<TextView>()

    @SuppressLint("ClickableViewAccessibility")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        @Suppress("DEPRECATION")
        window.decorView.systemUiVisibility = (
            View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                or View.SYSTEM_UI_FLAG_FULLSCREEN
                or View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                or View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                or View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                or View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
            )

        selectedTruckId = intent.getStringExtra(EXTRA_TRUCK_ID) ?: prefs.selectedTruck

        val dp = { v: Int -> AtsUiKit.dp(this, v) }
        val root = FrameLayout(this).apply { setBackgroundColor(Color.parseColor("#181C24")) }

        // 3D Vulkan viewport
        surfaceView = SurfaceView(this)
        surfaceView.holder.addCallback(this)
        surfaceView.setOnTouchListener { _, ev ->
            when (ev.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    lastX = ev.x; lastY = ev.y
                }
                MotionEvent.ACTION_MOVE -> {
                    val dx = ev.x - lastX
                    val dy = ev.y - lastY
                    lastX = ev.x; lastY = ev.y
                    camYaw = (camYaw - dx * 0.35f) % 360f
                    camPitch = (camPitch + dy * 0.22f).coerceIn(4f, 48f)
                }
            }
            true
        }
        root.addView(surfaceView, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))

        // Top header strip with truck switcher tabs
        val topBar = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setBackgroundColor(Color.parseColor("#D914171A"))
            setPadding(dp(12), dp(6), dp(12), dp(6))
        }
        topBar.addView(TextView(this).apply {
            text = "VEHICLE BROWSER"
            setTextColor(AtsUiKit.COLOR_ACCENT)
            textSize = 12f
            letterSpacing = 0.08f
            typeface = Typeface.create("sans-serif-medium", Typeface.BOLD)
            setPadding(0, 0, dp(12), 0)
        })
        tabBar = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            layoutParams = LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f)
        }
        for ((id, label) in trucks) {
            val short = label.replace("Kenworth ", "KW ").replace("Peterbilt ", "PB ")
            val tv = TextView(this).apply {
                text = short
                textSize = 10.5f
                gravity = Gravity.CENTER
                typeface = Typeface.create("sans-serif-medium", Typeface.BOLD)
                setPadding(dp(10), dp(6), dp(10), dp(6))
                layoutParams = LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginEnd = dp(6) }
                setOnClickListener { switchTruck(id) }
            }
            tabViews.add(tv)
            tabBar.addView(tv)
        }
        topBar.addView(tabBar)
        root.addView(topBar, FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT, Gravity.TOP))

        // Loading / drag hint pill bottom-left
        statusTv = TextView(this).apply {
            text = "Drag to orbit 360° • Loading 3D showroom..."
            setTextColor(AtsUiKit.COLOR_TEXT)
            textSize = 10f
            setBackgroundColor(Color.parseColor("#B314171A"))
            setPadding(dp(10), dp(5), dp(10), dp(5))
        }
        root.addView(statusTv, FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.BOTTOM or Gravity.START).apply {
            leftMargin = dp(12); bottomMargin = dp(12)
        })

        // Zoom + Reset controls (bottom-left above hint)
        val zoomRow = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        fun zBtn(txt: String, onClick: () -> Unit) = Button(this).apply {
            text = txt
            setTextColor(AtsUiKit.COLOR_TEXT)
            textSize = 12f
            setPadding(0, 0, 0, 0)
            setBackgroundResource(R.drawable.ats_btn_glass)
            layoutParams = LinearLayout.LayoutParams(dp(36), dp(32)).apply { marginEnd = dp(6) }
            setOnClickListener { onClick() }
        }
        zoomRow.addView(zBtn("+") { camDist = (camDist - 1.8f).coerceIn(6.5f, 22f) })
        zoomRow.addView(zBtn("−") { camDist = (camDist + 1.8f).coerceIn(6.5f, 22f) })
        zoomRow.addView(zBtn("↺") { camYaw = 42f; camPitch = 12f; camDist = 12.2f })
        root.addView(zoomRow, FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.BOTTOM or Gravity.START).apply {
            leftMargin = dp(12); bottomMargin = dp(46)
        })

        // Right-side compact spec card with pinned footer
        val sideCard = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundResource(R.drawable.ats_panel_bg)
            setPadding(dp(10), dp(10), dp(10), dp(8))
        }
        specTitle = TextView(this).apply {
            setTextColor(AtsUiKit.COLOR_TEXT)
            textSize = 13f
            typeface = Typeface.create("sans-serif-medium", Typeface.BOLD)
            setPadding(0, 0, 0, dp(4))
        }
        sideCard.addView(specTitle)
        sideCard.addView(AtsUiKit.makeDivider(this))
        specBody = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(0, dp(6), 0, dp(4))
        }
        sideCard.addView(ScrollView(this).apply {
            layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f)
            addView(specBody)
        })
        sideCard.addView(AtsUiKit.makeDivider(this))
        val footer = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.END or Gravity.CENTER_VERTICAL
            setPadding(0, dp(6), 0, 0)
        }
        footer.addView(Button(this).apply {
            text = "BACK"
            setTextColor(AtsUiKit.COLOR_TEXT)
            textSize = 10.5f
            setBackgroundResource(R.drawable.ats_btn_glass)
            setPadding(dp(12), 0, dp(12), 0)
            layoutParams = LinearLayout.LayoutParams(WRAP_CONTENT, dp(32)).apply { marginEnd = dp(6) }
            setOnClickListener { finish() }
        })
        footer.addView(Button(this).apply {
            text = "SELECT TRUCK"
            setTextColor(AtsUiKit.COLOR_DARK_TEXT)
            textSize = 10.5f
            typeface = Typeface.create("sans-serif-medium", Typeface.BOLD)
            setBackgroundResource(R.drawable.ats_btn_amber)
            setPadding(dp(12), 0, dp(12), 0)
            layoutParams = LinearLayout.LayoutParams(WRAP_CONTENT, dp(32))
            setOnClickListener {
                prefs.selectedTruck = selectedTruckId
                Toast.makeText(this@VehicleBrowserActivity, "Active truck: ${labelOf(selectedTruckId)}", Toast.LENGTH_SHORT).show()
                finish()
            }
        })
        sideCard.addView(footer)

        root.addView(sideCard, FrameLayout.LayoutParams(dp(230), MATCH_PARENT, Gravity.END).apply {
            topMargin = dp(48); bottomMargin = dp(10); rightMargin = dp(10)
        })

        setContentView(root)
        updateSpecCard()
    }

    private fun labelOf(id: String) = trucks.firstOrNull { it.first == id }?.second ?: id.replace('_', ' ').uppercase()

    private fun switchTruck(id: String) {
        if (id == selectedTruckId) return
        selectedTruckId = id
        pendingSwitchId = id
        updateSpecCard()
    }

    private fun updateSpecCard() {
        tabViews.forEachIndexed { i, tv ->
            val active = trucks[i].first == selectedTruckId
            tv.setTextColor(if (active) AtsUiKit.COLOR_DARK_TEXT else AtsUiKit.COLOR_TEXT)
            tv.setBackgroundResource(if (active) R.drawable.ats_btn_amber else R.drawable.ats_btn_glass)
        }
        specTitle.text = labelOf(selectedTruckId).uppercase()
        specBody.removeAllViews()
        val specs = when (selectedTruckId) {
            "kenworth_t680" -> listOf("Style" to "Aero Highway", "Cab" to "Hi-Rise Sleeper", "Engine" to "${prefs.truckEngineHp} HP", "Gearbox" to prefs.truckTransmission, "Fuel Tank" to "200 gal", "Paint" to prefs.truckPaint)
            "peterbilt_389" -> listOf("Style" to "Classic Long Nose", "Cab" to "70\" Sleeper", "Engine" to "${prefs.truckEngineHp} HP", "Gearbox" to prefs.truckTransmission, "Fuel Tank" to "260 gal", "Paint" to prefs.truckPaint)
            "peterbilt_579" -> listOf("Style" to "Modern Aero", "Cab" to "Hi-Rise Sleeper", "Engine" to "${prefs.truckEngineHp} HP", "Gearbox" to prefs.truckTransmission, "Fuel Tank" to "220 gal", "Paint" to prefs.truckPaint)
            else -> listOf("Style" to "Classic Heavy", "Cab" to "Studio Sleeper", "Engine" to "${prefs.truckEngineHp} HP", "Gearbox" to prefs.truckTransmission, "Fuel Tank" to "300 gal", "Paint" to prefs.truckPaint)
        }
        val dp = { v: Int -> AtsUiKit.dp(this, v) }
        for ((k, v) in specs) {
            specBody.addView(LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                setPadding(0, dp(4), 0, dp(4))
                addView(TextView(context).apply {
                    text = k
                    setTextColor(AtsUiKit.COLOR_MUTED)
                    textSize = 11f
                    layoutParams = LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f)
                })
                addView(TextView(context).apply {
                    text = v
                    setTextColor(AtsUiKit.COLOR_TEXT)
                    textSize = 11f
                    typeface = Typeface.create("sans-serif-medium", Typeface.BOLD)
                })
            })
        }
    }

    override fun surfaceCreated(holder: SurfaceHolder) {}

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
        if (width > 0 && height > 0) {
            surfaceW = width
            surfaceH = height
            startShowroom(holder)
        }
    }

    override fun surfaceDestroyed(holder: SurfaceHolder) {
        stopShowroom()
    }

    override fun onPause() {
        super.onPause()
        stopShowroom()
    }

    private fun startShowroom(holder: SurfaceHolder) {
        if (running.getAndSet(true)) return
        val gameDir = prefs.gameDir.trim()
        if (gameDir.isEmpty()) {
            running.set(false)
            statusTv.text = "Set Game Archive Directory in Options -> Diagnostics first"
            return
        }
        val cacheDir = File(filesDir, "ots_cache").apply { mkdirs() }.absolutePath
        val surface = holder.surface
        val rw = surfaceW.coerceAtMost(854)
        val rh = surfaceH.coerceAtMost(480)
        val startId = selectedTruckId

        renderThread = Thread({
            val startStatus = arrayOf("")
            var handle = bridge.nativeMenuStart(gameDir, cacheDir, startId, prefs.truckPaint, surface, rw, rh, startStatus)
            activeHandle = handle
            runOnUiThread {
                statusTv.text = showroomStatus(startStatus[0], handle != 0L)
            }
            if (handle == 0L) {
                running.set(false)
                return@Thread
            }
            try {
                while (running.get()) {
                    val sw = pendingSwitchId
                    if (sw != null) {
                        pendingSwitchId = null
                        runOnUiThread { statusTv.text = "Loading ${labelOf(sw)}..." }
                        bridge.nativeMenuStop(handle)
                        val switchStatus = arrayOf("")
                        handle = bridge.nativeMenuStart(gameDir, cacheDir, sw, prefs.truckPaint, surface, rw, rh, switchStatus)
                        activeHandle = handle
                        runOnUiThread {
                            statusTv.text = showroomStatus(switchStatus[0], handle != 0L)
                        }
                        if (handle == 0L) break
                    }
                    bridge.nativeMenuSetCamera(handle, camYaw, camPitch, camDist)
                    bridge.nativeMenuStep(handle, 0.016f)
                    try {
                        Thread.sleep(16)
                    } catch (_: InterruptedException) {
                        break
                    }
                }
            } finally {
                if (handle != 0L) bridge.nativeMenuStop(handle)
                activeHandle = 0L
            }
        }, "ots-vehicle-browser").also { it.start() }
    }

    private fun showroomStatus(raw: String, rendererStarted: Boolean): String {
        val status = raw.substringBefore("|model=").replace('|', ' ')
        return if (rendererStarted) {
            "$status\nDrag to orbit 360° • +/− Zoom"
        } else {
            status.ifBlank { "3D preview failed to start" }
        }
    }

    private fun stopShowroom() {
        running.set(false)
        val t = renderThread
        renderThread = null
        if (t != null && t !== Thread.currentThread()) {
            t.interrupt()
            try { t.join(2500) } catch (_: InterruptedException) {}
        }
    }

    companion object {
        const val EXTRA_TRUCK_ID = "truck_id"
    }
}
