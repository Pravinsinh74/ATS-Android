package com.example.opentrucksim

import android.annotation.SuppressLint
import android.graphics.BitmapFactory
import android.graphics.Color
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.MotionEvent
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.View
import android.view.WindowManager
import android.widget.Button
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.SeekBar
import android.widget.Switch
import android.widget.TextView
import android.widget.Toast
import androidx.appcompat.app.AppCompatActivity
import java.io.File
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.math.roundToInt

class WorldActivity : AppCompatActivity(), SurfaceHolder.Callback {

    private val bridge = OtsNativeBridge()
    private val prefs by lazy { GamePrefs(this) }
    private val uiHandler = Handler(Looper.getMainLooper())
    private val menuWorker = Executors.newSingleThreadExecutor()

    private lateinit var surfaceView: SurfaceView
    private lateinit var hudText: TextView
    private lateinit var adviserPanel: View
    private lateinit var adviserMap: RouteAdvisorMapView
    private lateinit var adviserSpeed: TextView
    private lateinit var adviserGear: TextView
    private lateinit var adviserRpm: ProgressBar
    private lateinit var adviserNav: TextView
    private lateinit var adviserJob: TextView
    private var adviserVisible: Boolean = true
    private var adviserMode: Int = 0 // 0 = Full Adviser, 1 = Compact Strip, 2 = Hidden
    private lateinit var errorBanner: TextView
    private lateinit var loadingOverlay: View
    private lateinit var loadingBgImage: ImageView
    private lateinit var loadingProgress: ProgressBar
    private lateinit var loadingStage: TextView
    private lateinit var pauseOverlay: View
    private lateinit var pauseTitle: TextView
    private lateinit var pauseBody: LinearLayout

    private val running = AtomicBoolean(false)
    private var renderThread: Thread? = null

    @Volatile private var gameDir: String = ""
    @Volatile private var surfaceW: Int = 1280
    @Volatile private var surfaceH: Int = 720
    @Volatile private var pendingResize: Boolean = false
    @Volatile private var activeHandle: Long = 0L

    @Volatile private var moveFwd: Float = 0f
    @Volatile private var moveStrafe: Float = 0f
    @Volatile private var moveLift: Float = 0f
    @Volatile private var speedMult: Float = 1f

    @Volatile private var camMode: Int = 1 // 0=FREE, 1=CHASE, 2=CAB
    @Volatile private var driveThrottle: Float = 0f
    @Volatile private var driveBrake: Float = 0f
    @Volatile private var driveSteerLeft: Boolean = false
    @Volatile private var driveSteerRight: Boolean = false
    @Volatile private var hasTruck: Boolean = false
    @Volatile private var audioMuted: Boolean = false
    @Volatile private var engineVolume: Float = 0.75f
    @Volatile private var fpsTarget: Int = 60
    @Volatile private var showDebugHud: Boolean = false
    @Volatile private var pendingCityName: String? = null
    @Volatile private var pendingJobIdx: Int? = null
    @Volatile private var pendingApplySettings: Boolean = false
    private var initialJobIdx: Int = -1
    private var engineAudio: EngineAudioLoop? = null

    private lateinit var camModeBtn: Button
    private lateinit var cycleJobBtn: Button
    private lateinit var audioBtn: Button
    private lateinit var freeMovePad: View
    private lateinit var freeHeightPad: View
    private lateinit var driveSteerPad: View
    private lateinit var drivePedalPad: View

    private val lookLock = Any()
    private var pendingYaw: Float = 0f
    private var pendingPitch: Float = 0f
    private var lastTouchX: Float = 0f
    private var lastTouchY: Float = 0f
    private var lookPointerId: Int = MotionEvent.INVALID_POINTER_ID

    @SuppressLint("ClickableViewAccessibility")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        setContentView(R.layout.activity_world)

        @Suppress("DEPRECATION")
        window.decorView.systemUiVisibility = (
            View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                or View.SYSTEM_UI_FLAG_FULLSCREEN
                or View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                or View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                or View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                or View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
            )

        gameDir = intent.getStringExtra(EXTRA_GAME_DIR)?.trim().orEmpty()
        if (gameDir.isEmpty()) gameDir = prefs.gameDir
        initialJobIdx = intent.getIntExtra(EXTRA_JOB_IDX, -1)

        audioMuted = prefs.audioMuted
        engineVolume = prefs.engineVolume
        fpsTarget = prefs.fpsTarget
        showDebugHud = prefs.debugHud

        surfaceView = findViewById(R.id.worldSurface)
        hudText = findViewById(R.id.worldHud)
        adviserPanel = findViewById(R.id.adviserPanel)
        adviserMap = findViewById(R.id.adviserMap)
        adviserSpeed = findViewById(R.id.adviserSpeed)
        adviserGear = findViewById(R.id.adviserGear)
        adviserRpm = findViewById(R.id.adviserRpm)
        adviserNav = findViewById(R.id.adviserNav)
        adviserJob = findViewById(R.id.adviserJob)
        val adviserTabStrip = findViewById<View>(R.id.adviserTabStrip)
        findViewById<Button>(R.id.btnToggleGps).setOnClickListener {
            adviserMode = (adviserMode + 1) % 3
            adviserVisible = adviserMode == 0
            when (adviserMode) {
                0 -> {
                    adviserPanel.visibility = View.VISIBLE
                    adviserTabStrip.visibility = View.VISIBLE
                    adviserMap.visibility = View.VISIBLE
                }
                1 -> {
                    adviserPanel.visibility = View.VISIBLE
                    adviserTabStrip.visibility = View.GONE
                    adviserMap.visibility = View.GONE
                }
                else -> {
                    adviserPanel.visibility = View.GONE
                }
            }
        }
        errorBanner = findViewById(R.id.worldErrorBanner)
        loadingOverlay = findViewById(R.id.loadingOverlay)
        loadingBgImage = findViewById(R.id.loadingBgImage)
        loadingProgress = findViewById(R.id.loadingProgress)
        loadingStage = findViewById(R.id.loadingStage)
        pauseOverlay = findViewById(R.id.pauseOverlay)
        pauseTitle = findViewById(R.id.pauseTitle)
        pauseBody = findViewById(R.id.pauseBody)

        // Load real ATS loading.sii & adviser.sii sprites decoded from base.scs if present.
        val uiDir = File(filesDir, "ats_ui")
        val loadArt = File(uiDir, "loading_bg.png")
        if (loadArt.exists()) {
            BitmapFactory.decodeFile(loadArt.absolutePath)?.let { loadingBgImage.setImageBitmap(it) }
        }
        val loadLogo = File(uiDir, "ats_logo.png")
        if (loadLogo.exists()) {
            BitmapFactory.decodeFile(loadLogo.absolutePath)?.let {
                findViewById<ImageView>(R.id.loadingLogoImg).setImageBitmap(it)
            }
        }
        val advLogo = File(uiDir, "adviser_logo.png")
        if (advLogo.exists()) {
            BitmapFactory.decodeFile(advLogo.absolutePath)?.let { bmp ->
                val iv = findViewById<ImageView>(R.id.adviserLogoImg)
                iv.setImageBitmap(bmp)
                iv.visibility = View.VISIBLE
            }
        }
        val advBg = File(uiDir, "adviser_bg.png")
        if (advBg.exists()) {
            BitmapFactory.decodeFile(advBg.absolutePath)?.let { bmp ->
                adviserPanel.background = android.graphics.drawable.BitmapDrawable(resources, bmp).apply {
                    alpha = 232
                }
            }
        }
        val advBar = File(uiDir, "adviser_bar.png")
        if (advBar.exists()) {
            BitmapFactory.decodeFile(advBar.absolutePath)?.let { bmp ->
                adviserTabStrip.background = android.graphics.drawable.BitmapDrawable(resources, bmp).apply {
                    alpha = 240
                }
            }
        }
        val advLimit = File(uiDir, "adviser_limit.png")
        if (advLimit.exists()) {
            BitmapFactory.decodeFile(advLimit.absolutePath)?.let { bmp ->
                adviserMap.setLimitSignBitmap(AtsUiKit.cropFirstFrame(bmp))
            }
        }
        val tabIcons = listOf(
            R.id.adviserTabMap to "ico_map.png",
            R.id.adviserTabJob to "ico_job.png",
            R.id.adviserTabDmg to "ico_diag.png",
            R.id.adviserTabInfo to "ico_options.png",
        )
        for ((idx, pair) in tabIcons.withIndex()) {
            val (viewId, fileName) = pair
            val iv = findViewById<ImageView>(viewId)
            val f = File(uiDir, fileName)
            if (f.exists()) {
                BitmapFactory.decodeFile(f.absolutePath)?.let { bmp ->
                    iv.setImageBitmap(AtsUiKit.cropFirstFrame(bmp))
                    iv.alpha = if (idx == 0) 1.0f else 0.72f
                }
            }
        }
        val atsAmber = android.content.res.ColorStateList.valueOf(AtsUiKit.COLOR_ACCENT)
        loadingProgress.progressTintList = atsAmber
        adviserRpm.progressTintList = atsAmber

        hudText.visibility = if (showDebugHud) View.VISIBLE else View.GONE
        surfaceView.holder.addCallback(this)

        surfaceView.setOnTouchListener { _, event ->
            when (event.actionMasked) {
                MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> {
                    val idx = event.actionIndex
                    if (lookPointerId == MotionEvent.INVALID_POINTER_ID) {
                        lookPointerId = event.getPointerId(idx)
                        lastTouchX = event.getX(idx)
                        lastTouchY = event.getY(idx)
                    }
                }
                MotionEvent.ACTION_MOVE -> {
                    val idx = event.findPointerIndex(lookPointerId)
                    if (idx >= 0) {
                        val x = event.getX(idx)
                        val y = event.getY(idx)
                        val dx = x - lastTouchX
                        val dy = y - lastTouchY
                        lastTouchX = x
                        lastTouchY = y
                        synchronized(lookLock) {
                            pendingYaw += dx * 0.18f
                            pendingPitch += dy * 0.18f
                        }
                    }
                }
                MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP, MotionEvent.ACTION_CANCEL -> {
                    val idx = event.actionIndex
                    if (event.getPointerId(idx) == lookPointerId) {
                        lookPointerId = MotionEvent.INVALID_POINTER_ID
                    }
                }
            }
            true
        }

        bindHoldButton(R.id.btnFwd) { held -> moveFwd = if (held) 1f else 0f }
        bindHoldButton(R.id.btnBack) { held -> moveFwd = if (held) -1f else 0f }
        bindHoldButton(R.id.btnLeft) { held -> moveStrafe = if (held) -1f else 0f }
        bindHoldButton(R.id.btnRight) { held -> moveStrafe = if (held) 1f else 0f }
        bindHoldButton(R.id.btnUp) { held -> moveLift = if (held) 1f else 0f }
        bindHoldButton(R.id.btnDown) { held -> moveLift = if (held) -1f else 0f }

        freeMovePad = findViewById(R.id.freeMovePad)
        freeHeightPad = findViewById(R.id.freeHeightPad)
        driveSteerPad = findViewById(R.id.driveSteerPad)
        drivePedalPad = findViewById(R.id.drivePedalPad)

        bindHoldButton(R.id.btnSteerLeft) { held -> driveSteerLeft = held }
        bindHoldButton(R.id.btnSteerRight) { held -> driveSteerRight = held }
        bindHoldButton(R.id.btnGas) { held -> driveThrottle = if (held) 1f else 0f }
        bindHoldButton(R.id.btnBrake) { held -> driveBrake = if (held) 1f else 0f }

        camModeBtn = findViewById(R.id.btnCamMode)
        camModeBtn.setOnClickListener {
            if (hasTruck) {
                camMode = when (camMode) {
                    1 -> 2
                    2 -> 0
                    else -> 1
                }
                applyCamModeUi()
            }
        }
        cycleJobBtn = findViewById(R.id.btnCycleJob)
        cycleJobBtn.setOnClickListener { openJobsOverlay() }

        audioBtn = findViewById(R.id.btnToggleAudio)
        audioBtn.text = if (audioMuted) "✕" else "♪"
        audioBtn.setOnClickListener {
            audioMuted = !audioMuted
            prefs.audioMuted = audioMuted
            audioBtn.text = if (audioMuted) "✕" else "♪"
            engineAudio?.update(650f, 0f, audioMuted, engineVolume)
        }
        applyCamModeUi()

        val boostBtn = findViewById<Button>(R.id.btnBoost)
        boostBtn.setOnClickListener {
            speedMult = if (speedMult > 1.5f) 1f else 3f
            boostBtn.text = if (speedMult > 1.5f) "3x" else "1x"
        }

        findViewById<Button>(R.id.btnExitWorld).setOnClickListener { openPauseOverlay() }
        findViewById<Button>(R.id.btnPauseClose).setOnClickListener { pauseOverlay.visibility = View.GONE }
    }

    private fun showPausePanel(title: String) {
        pauseTitle.text = title
        pauseBody.removeAllViews()
        pauseOverlay.visibility = View.VISIBLE
    }

    private fun addPauseRow(label: String, sub: String? = null, onClick: () -> Unit) {
        pauseBody.addView(AtsUiKit.makeScsRow(this, label, sub, onClick = onClick))
    }

    private fun openPauseOverlay() {
        showPausePanel("PAUSED  •  \$${prefs.balanceUsd}")
        addPauseRow("Resume Driving", "Return to truck", onClick = { pauseOverlay.visibility = View.GONE })
        addPauseRow("World Map / Fast Travel", "Verified ATS 1.32 cities") { openCitiesOverlay() }
        addPauseRow("Job Market", "Pick cargo or uncouple trailer") { openJobsOverlay() }
        addPauseRow("Options", "Graphics, Audio, Controls, Gameplay & Diagnostics") { openOptionsOverlay() }
        addPauseRow("Main Menu", "Return to ATS desktop") {
            pauseOverlay.visibility = View.GONE
            stopEngine()
            finish()
        }
        addPauseRow("Exit Game", "Close Open Truck Sim") {
            pauseOverlay.visibility = View.GONE
            stopEngine()
            finishAffinity()
        }
    }

    private fun openCitiesOverlay() {
        val dir = gameDir
        showPausePanel("WORLD MAP")
        addPauseRow("Loading verified cities...") {}
        menuWorker.execute {
            val raw = bridge.nativeListCities(dir)
            val names = raw.lines()
                .mapNotNull { it.split("|").firstOrNull()?.takeIf { n -> n.isNotBlank() } }
            runOnUiThread {
                pauseTitle.text = "WORLD MAP  (${names.size} CITIES)"
                AtsUiKit.buildWorldMapPanel(
                    this,
                    pauseBody,
                    names,
                    prefs.selectedCity,
                    onFastTravel = { n ->
                        pauseOverlay.visibility = View.GONE
                        prefs.selectedCity = n
                        val nice = n.replace('_', ' ').split(' ').joinToString(" ") { w -> w.replaceFirstChar { it.uppercase() } }
                        showLoading("Traveling to $nice...", 45)
                        pendingCityName = n
                    },
                    onBack = { openPauseOverlay() },
                )
            }
        }
    }

    private fun openJobsOverlay() {
        val dir = gameDir
        showPausePanel("JOB MARKET")
        addPauseRow("Loading Quick Jobs...") {}
        menuWorker.execute {
            val raw = bridge.nativeListJobs(dir)
            val jobs = raw.lines().mapNotNull { line ->
                val p = line.split("|")
                if (p.size >= 4) p else null
            }
            runOnUiThread {
                pauseTitle.text = "JOB MARKET  (${jobs.size})"
                AtsUiKit.buildJobMarketPanel(
                    this,
                    pauseBody,
                    jobs,
                    includeFreeRoam = true,
                    onTakeJob = { idx ->
                        pauseOverlay.visibility = View.GONE
                        pendingJobIdx = idx
                    },
                    onBack = { openPauseOverlay() },
                )
            }
        }
    }

    private fun openOptionsOverlay() {
        showPausePanel("OPTIONS")
        AtsUiKit.buildOptionsPanel(
            this,
            pauseBody,
            prefs,
            onApply = {
                fpsTarget = prefs.fpsTarget
                engineVolume = prefs.engineVolume
                showDebugHud = prefs.debugHud
                hudText.visibility = if (showDebugHud) View.VISIBLE else View.GONE
                pendingApplySettings = true
            },
            onClose = { openPauseOverlay() },
            onCopyReport = {
                val clip = getSystemService(android.content.Context.CLIPBOARD_SERVICE) as android.content.ClipboardManager
                val ver = runCatching { packageManager.getPackageInfo(packageName, 0).versionName }.getOrDefault("0.15.0")
                val summary = "OpenATS $ver | truck=${prefs.selectedTruck} | city=${prefs.selectedCity} | dir=$gameDir"
                clip.setPrimaryClip(android.content.ClipData.newPlainText("ATS Report", summary))
                Toast.makeText(this, "Copied report to clipboard", Toast.LENGTH_SHORT).show()
            },
            onAudioChanged = {
                engineVolume = prefs.engineVolume
                audioMuted = prefs.audioMuted
                audioBtn.text = if (audioMuted) "✕" else "♪"
            },
        )
    }

    private fun showLoading(stage: String, progress: Int) {
        loadingStage.text = stage
        loadingProgress.progress = progress.coerceIn(0, 100)
        loadingOverlay.visibility = View.VISIBLE
    }

    private fun hideLoading() {
        loadingOverlay.visibility = View.GONE
    }

    private fun applyCamModeUi() {
        val showDrive = hasTruck && (camMode == 1 || camMode == 2)
        freeMovePad.visibility = if (showDrive) View.GONE else View.VISIBLE
        freeHeightPad.visibility = if (showDrive) View.GONE else View.VISIBLE
        driveSteerPad.visibility = if (showDrive) View.VISIBLE else View.GONE
        drivePedalPad.visibility = if (showDrive) View.VISIBLE else View.GONE
        camModeBtn.text = when (camMode) {
            2 -> "CAB"
            1 -> "CHASE"
            else -> "FREE"
        }
        camModeBtn.visibility = if (hasTruck) View.VISIBLE else View.GONE
        cycleJobBtn.visibility = if (hasTruck) View.VISIBLE else View.GONE
        audioBtn.visibility = if (hasTruck) View.VISIBLE else View.GONE
    }

    @SuppressLint("ClickableViewAccessibility")
    private fun bindHoldButton(id: Int, onChange: (Boolean) -> Unit) {
        val btn = findViewById<Button>(id)
        btn.setOnTouchListener { v, event ->
            when (event.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    v.isPressed = true
                    onChange(true)
                }
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                    v.isPressed = false
                    onChange(false)
                }
            }
            true
        }
    }

    override fun surfaceCreated(holder: SurfaceHolder) {
        val frame = holder.surfaceFrame
        if (frame.width() > 0 && frame.height() > 0) {
            surfaceW = frame.width()
            surfaceH = frame.height()
        }
        startEngine(holder)
    }

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
        if (width > 0 && height > 0) {
            surfaceW = width
            surfaceH = height
            pendingResize = true
        }
    }

    override fun surfaceDestroyed(holder: SurfaceHolder) {
        stopEngine()
    }

    override fun onPause() {
        super.onPause()
        stopEngine()
    }

    private fun startEngine(holder: SurfaceHolder) {
        if (running.getAndSet(true)) return
        errorBanner.visibility = View.GONE
        showLoading("Mounting ATS 1.32 archives...", 15)

        val cacheDir = File(filesDir, "ots_cache").apply { mkdirs() }.absolutePath
        val dir = gameDir
        val surface = holder.surface
        val startTruck = prefs.selectedTruck
        val startCity = prefs.selectedCity
        val resScale = prefs.resScale
        val preset = prefs.preset
        val sectorLimit = prefs.sectorLimit
        val aiCount = prefs.aiCount
        val fovDeg = prefs.fovDeg
        val steerSens = prefs.steerSens

        val stage2 = Runnable { if (running.get() && activeHandle == 0L) showLoading("Loading map sector & roads...", 45) }
        val stage3 = Runnable { if (running.get() && activeHandle == 0L) showLoading("Decoding & uploading GPU textures...", 72) }
        val stage4 = Runnable { if (running.get() && activeHandle == 0L) showLoading("Spawning truck & traffic...", 90) }
        uiHandler.postDelayed(stage2, 600)
        uiHandler.postDelayed(stage3, 1800)
        uiHandler.postDelayed(stage4, 3400)

        val thread = Thread({
            val outMsg = arrayOf("")
            val handle = bridge.nativeWorldStartEx(
                dir, cacheDir, startTruck, startCity, surface, surfaceW, surfaceH,
                resScale, preset, sectorLimit, aiCount, fovDeg, steerSens, outMsg
            )
            val initMsg = outMsg[0]
            if (handle == 0L) {
                running.set(false)
                runOnUiThread {
                    uiHandler.removeCallbacks(stage2)
                    uiHandler.removeCallbacks(stage3)
                    uiHandler.removeCallbacks(stage4)
                    hideLoading()
                    errorBanner.text = initMsg
                    errorBanner.visibility = View.VISIBLE
                }
                return@Thread
            }

            if (initialJobIdx >= 0) {
                bridge.nativeWorldSetJob(handle, initialJobIdx)
            }
            activeHandle = handle
            hasTruck = !initMsg.contains("truck=none")
            camMode = if (hasTruck) 1 else 0
            val audioPath = initMsg.split("|")
                .firstOrNull { it.startsWith("audio=") }
                ?.removePrefix("audio=")
                ?.trim()
            if (!audioPath.isNullOrEmpty()) {
                val loop = EngineAudioLoop(audioPath)
                loop.start(audioMuted)
                engineAudio = loop
            }
            val audioState = FloatArray(2)
            runOnUiThread {
                uiHandler.removeCallbacks(stage2)
                uiHandler.removeCallbacks(stage3)
                uiHandler.removeCallbacks(stage4)
                hideLoading()
                applyCamModeUi()
                if (showDebugHud) {
                    hudText.text = initMsg.replace("|", " | ")
                }
            }

            var lastNs = System.nanoTime()
            var hudAccum = 0.0
            var frames = 0
            try {
                while (running.get()) {
                    val frameStartNs = System.nanoTime()
                    if (pendingResize) {
                        pendingResize = false
                        bridge.nativeWorldResize(handle, surfaceW, surfaceH)
                    }
                    if (pendingApplySettings) {
                        pendingApplySettings = false
                        bridge.nativeWorldApplySettings(
                            handle, prefs.fovDeg, prefs.steerSens, prefs.sectorLimit, prefs.aiCount
                        )
                    }
                    val targetCity = pendingCityName
                    if (targetCity != null) {
                        pendingCityName = null
                        val cityMsg = bridge.nativeWorldTeleportCity(handle, targetCity)
                        lastNs = System.nanoTime()
                        runOnUiThread {
                            hideLoading()
                            Toast.makeText(this@WorldActivity, cityMsg, Toast.LENGTH_SHORT).show()
                        }
                    }
                    val targetJob = pendingJobIdx
                    if (targetJob != null) {
                        pendingJobIdx = null
                        val jobMsg = bridge.nativeWorldSetJob(handle, targetJob)
                        runOnUiThread {
                            Toast.makeText(this@WorldActivity, jobMsg, Toast.LENGTH_SHORT).show()
                        }
                    }

                    val nowNs = System.nanoTime()
                    val dt = ((nowNs - lastNs) / 1e9).toFloat().coerceIn(0.001f, 0.1f)
                    lastNs = nowNs

                    val dyaw: Float
                    val dpitch: Float
                    synchronized(lookLock) {
                        dyaw = pendingYaw
                        dpitch = pendingPitch
                        pendingYaw = 0f
                        pendingPitch = 0f
                    }

                    val steer = (if (driveSteerRight) 1f else 0f) - (if (driveSteerLeft) 1f else 0f)
                    bridge.nativeWorldInput(
                        handle, driveThrottle, driveBrake, steer, if (hasTruck) camMode else 0
                    )

                    val msg = bridge.nativeWorldStep(
                        handle, moveFwd * speedMult, moveStrafe * speedMult, moveLift * speedMult, dyaw, dpitch, dt
                    )
                    bridge.nativeWorldAudioState(handle, audioState)
                    engineAudio?.update(audioState[0], audioState[1], audioMuted, engineVolume)

                    val doneMatch = Regex("JOB_DONE\\|(\\d+)").find(msg)
                    if (doneMatch != null) {
                        val pay = doneMatch.groupValues[1].toIntOrNull() ?: 0
                        if (pay > 0) {
                            prefs.balanceUsd += pay
                            runOnUiThread {
                                Toast.makeText(
                                    this@WorldActivity,
                                    "Job Complete! +\$$pay (Balance: \$${prefs.balanceUsd})",
                                    Toast.LENGTH_LONG
                                ).show()
                            }
                        }
                    }

                    frames += 1
                    hudAccum += dt
                    if (hudAccum >= 0.25 || msg.startsWith("RENDER_ERR") || msg.startsWith("PRESENT_ERR")) {
                        val fps = (frames / hudAccum.coerceAtLeast(0.01))
                        frames = 0
                        hudAccum = 0.0
                        val rpmNow = audioState[0].toInt().coerceIn(650, 2100)
                        val lines = msg.lines()
                        val first = lines.firstOrNull().orEmpty()
                        val spdMatch = Regex("(\\d+)\\s*MPH").find(first)
                        val gearMatch = Regex("\\sG([A-Z0-9]+)\\s").find(first)
                        val navLine = lines.firstOrNull { it.startsWith("NAV ") }.orEmpty()
                        val navPart = navLine.substringAfter("NAV ").substringBefore(" | JOB").trim()
                        val jobPart = navLine.substringAfter("JOB ").substringBefore(" | phys=").trim()
                        val hasJob = jobPart.isNotEmpty() && jobPart != "free"
                        val mapPayload = if (adviserVisible) bridge.nativeWorldMinimap(handle) else ""
                        runOnUiThread {
                            if (mapPayload.isNotEmpty()) {
                                adviserMap.updateMap(mapPayload, hasJob)
                            }
                            adviserSpeed.text = spdMatch?.groupValues?.get(1) ?: "0"
                            adviserGear.text = gearMatch?.groupValues?.get(1) ?: "N"
                            adviserRpm.progress = rpmNow
                            adviserNav.text = if (navPart.isNotEmpty()) navPart.uppercase() else "HIGHWAY"
                            adviserJob.text = if (!hasJob) "FREE ROAM" else jobPart.uppercase()
                            if (showDebugHud) {
                                hudText.text = String.format("%.0f FPS | %s", fps, msg)
                            }
                        }
                    }

                    val target = fpsTarget
                    if (target in 15..55) {
                        val budgetMs = 1000L / target
                        val elapsedMs = (System.nanoTime() - frameStartNs) / 1_000_000L
                        val sleepMs = budgetMs - elapsedMs
                        if (sleepMs in 1..40) {
                            try {
                                Thread.sleep(sleepMs)
                            } catch (_: InterruptedException) {
                            }
                        }
                    }
                }
            } finally {
                activeHandle = 0L
                bridge.nativeWorldStop(handle)
            }
        }, "ots-world-render")
        renderThread = thread
        thread.start()
    }

    private fun stopEngine() {
        running.set(false)
        engineAudio?.stop()
        engineAudio = null
        val t = renderThread
        renderThread = null
        if (t != null && t !== Thread.currentThread()) {
            try {
                t.join(3000)
            } catch (_: InterruptedException) {
            }
        }
    }

    private fun cropFirstFrame(bmp: android.graphics.Bitmap): android.graphics.Bitmap {
        val w = bmp.width
        val h = bmp.height
        return if (h > 0 && w >= (h * 3) / 2) {
            android.graphics.Bitmap.createBitmap(bmp, 0, 0, h, h)
        } else {
            bmp
        }
    }

    override fun onDestroy() {
        super.onDestroy()
        menuWorker.shutdown()
    }

    companion object {
        const val EXTRA_GAME_DIR = "game_dir"
        const val EXTRA_JOB_IDX = "job_idx"
    }
}
