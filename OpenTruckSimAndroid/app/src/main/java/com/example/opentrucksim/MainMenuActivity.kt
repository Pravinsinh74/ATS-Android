package com.example.opentrucksim

import android.content.Intent
import android.graphics.BitmapFactory
import android.graphics.Color
import android.media.MediaPlayer
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.View
import android.view.WindowManager
import android.widget.Button
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.SeekBar
import android.widget.Switch
import android.widget.TextView
import android.widget.Toast
import androidx.appcompat.app.AppCompatActivity
import java.io.File
import java.text.NumberFormat
import java.util.Locale
import java.util.concurrent.Executors
import kotlin.math.roundToInt

class MainMenuActivity : AppCompatActivity(), SurfaceHolder.Callback {

    private val bridge = OtsNativeBridge()
    private val prefs by lazy { GamePrefs(this) }
    private val worker = Executors.newSingleThreadExecutor()
    private val uiHandler = Handler(Looper.getMainLooper())

    private lateinit var menuSurface: SurfaceView
    private lateinit var desktopUiRoot: android.widget.FrameLayout
    private lateinit var splashOverlay: View
    private lateinit var splashLogoImg: ImageView
    private lateinit var splashLogoText: TextView
    private lateinit var splashSubText: TextView
    private lateinit var drawerOverlay: View
    private lateinit var drawerTitle: TextView
    private lateinit var drawerBody: LinearLayout
    private lateinit var drawerFooter: LinearLayout

    private var menuMusic: MediaPlayer? = null
    private var splashSkipped = false
    @Volatile private var showcaseRunning = false
    private var showcaseThread: Thread? = null
    private var surfaceWidth = 0
    private var surfaceHeight = 0
    private val uiDir by lazy { File(filesDir, "ats_ui").apply { mkdirs() } }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        setContentView(R.layout.activity_main_menu)

        @Suppress("DEPRECATION")
        window.decorView.systemUiVisibility = (
            View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                or View.SYSTEM_UI_FLAG_FULLSCREEN
                or View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                or View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                or View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                or View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
            )

        menuSurface = findViewById(R.id.menuSurface)
        menuSurface.holder.addCallback(this)
        desktopUiRoot = findViewById(R.id.desktopUiRoot)
        splashOverlay = findViewById(R.id.splashOverlay)
        splashLogoImg = findViewById(R.id.splashLogoImg)
        splashLogoText = findViewById(R.id.splashLogoText)
        splashSubText = findViewById(R.id.splashSubText)
        drawerOverlay = findViewById(R.id.drawerOverlay)
        drawerTitle = findViewById(R.id.drawerTitle)
        drawerBody = findViewById(R.id.drawerBody)
        drawerFooter = findViewById(R.id.drawerFooter)

        findViewById<Button>(R.id.btnDrawerClose).setOnClickListener {
            drawerFooter.removeAllViews()
            drawerFooter.visibility = View.GONE
            drawerOverlay.visibility = View.GONE
        }
        onBackPressedDispatcher.addCallback(this, object : androidx.activity.OnBackPressedCallback(true) {
            override fun handleOnBackPressed() {
                if (splashOverlay.visibility == View.VISIBLE) {
                    dismissSplash()
                } else if (drawerOverlay.visibility == View.VISIBLE) {
                    if (drawerTitle.text.toString().startsWith("OPTIONS  •")) {
                        openOptionsDrawer()
                    } else {
                        closeDrawer()
                    }
                } else {
                    isEnabled = false
                    onBackPressedDispatcher.onBackPressed()
                }
            }
        })
        splashOverlay.setOnClickListener { dismissSplash() }

        desktopUiRoot.addOnLayoutChangeListener { _, l, t, r, b, ol, ot, or_, ob ->
            if ((r - l) != (or_ - ol) || (b - t) != (ob - ot)) {
                buildDesktopUiLayout()
            }
        }

        applyCachedUiArt()
        extractRealAtsAssets()
        runSplashSequence()
    }

    override fun surfaceCreated(holder: SurfaceHolder) {}

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
        surfaceWidth = width
        surfaceHeight = height
        startMenuShowcase(holder)
    }

    override fun surfaceDestroyed(holder: SurfaceHolder) {
        stopMenuShowcase()
    }

    @Volatile private var menuBgLoadedFromScs: Boolean = false
    @Volatile private var menuBgLoading: Boolean = false

    private fun loadMenuBackdrop() {
        val iv = findViewById<ImageView>(R.id.menuBgImage) ?: return
        if (menuBgLoadedFromScs) return
        val dir = prefs.gameDir.trim()
        if (dir.isNotEmpty() && !menuBgLoading) {
            menuBgLoading = true
            worker.execute {
                val packed = runCatching { bridge.nativeLoadMenuBgRgba(dir) }.getOrNull()
                if (packed != null && packed.size >= 12) {
                    val bb = java.nio.ByteBuffer.wrap(packed).order(java.nio.ByteOrder.LITTLE_ENDIAN)
                    val w = bb.int
                    val h = bb.int
                    val expected = w.toLong() * h.toLong() * 4L
                    if (w in 1..2048 && h in 1..2048 && expected > 0L && (packed.size - 8).toLong() >= expected) {
                        val bmp = runCatching {
                            val b = android.graphics.Bitmap.createBitmap(w, h, android.graphics.Bitmap.Config.ARGB_8888)
                            b.copyPixelsFromBuffer(java.nio.ByteBuffer.wrap(packed, 8, expected.toInt()))
                            b
                        }.getOrNull()
                        if (bmp != null) {
                            menuBgLoadedFromScs = true
                            runOnUiThread {
                                iv.scaleType = ImageView.ScaleType.CENTER_CROP
                                iv.setImageBitmap(bmp)
                            }
                            menuBgLoading = false
                            return@execute
                        }
                    }
                }
                val bg = listOf("menu_bg.png", "loading_bg.png")
                    .map { File(uiDir, it) }
                    .firstOrNull { it.exists() }
                if (bg != null) {
                    val bmp = BitmapFactory.decodeFile(bg.absolutePath)
                    if (bmp != null) {
                        menuBgLoadedFromScs = true
                        runOnUiThread {
                            iv.scaleType = ImageView.ScaleType.CENTER_CROP
                            iv.setImageBitmap(bmp)
                        }
                    }
                }
                menuBgLoading = false
            }
        } else if (!menuBgLoadedFromScs) {
            iv.scaleType = ImageView.ScaleType.CENTER_CROP
            iv.setImageResource(R.drawable.ats_menu_highway_bg)
        }
    }

    private fun startMenuShowcase(holder: SurfaceHolder) {
        // 3D empty-void truck showcase replaced by authentic 2D ATS scenic artwork (menuBgImage).
        loadMenuBackdrop()
    }

    private fun stopMenuShowcase() {
        showcaseRunning = false
        val t = showcaseThread
        showcaseThread = null
        if (t != null && t != Thread.currentThread()) {
            t.interrupt()
            try {
                t.join(1200)
            } catch (_: InterruptedException) {
            }
        }
    }

    private var storagePromptShown: Boolean = false

    private fun checkStorageAndAutoFind() {
        if (prefs.gameDir.trim().isNotEmpty()) return
        if (!AtsUiKit.hasAllFilesAccess()) {
            if (!storagePromptShown) {
                storagePromptShown = true
                AtsUiKit.showStorageAccessModal(this)
            }
            return
        }
        val found = AtsUiKit.autoFindBaseScsDir()
        if (found != null) {
            prefs.gameDir = found
            Toast.makeText(this, "Found ATS archives:\n$found", Toast.LENGTH_SHORT).show()
            extractRealAtsAssets()
            refreshHeader()
            stopMenuShowcase()
            if (menuSurface.holder.surface.isValid && surfaceWidth > 0 && surfaceHeight > 0) {
                startMenuShowcase(menuSurface.holder)
            }
        }
    }

    override fun onResume() {
        super.onResume()
        checkStorageAndAutoFind()
        loadMenuBackdrop()
        refreshHeader()
        if (menuSurface.holder.surface.isValid && surfaceWidth > 0 && surfaceHeight > 0) {
            startMenuShowcase(menuSurface.holder)
        }
        if (!prefs.audioMuted && menuMusic == null && File(uiDir, "menu_music.ogg").exists()) {
            startMenuMusic()
        }
    }

    override fun onPause() {
        super.onPause()
        stopMenuShowcase()
        stopMenuMusic()
    }

    private fun extractRealAtsAssets() {
        val dir = prefs.gameDir.trim()
        if (dir.isEmpty()) return
        worker.execute {
            bridge.nativeExtractUiAssets(dir, uiDir.absolutePath)
            runOnUiThread {
                applyCachedUiArt()
                if (!prefs.audioMuted && menuMusic == null) {
                    startMenuMusic()
                }
            }
        }
    }

    private fun applyCachedUiArt() {
        buildDesktopUiLayout()
    }

    private fun loadSingleIconBitmap(fileName: String, fallback: String? = null): android.graphics.Bitmap? {
        val candidates = if (fallback != null) listOf(fileName, fallback) else listOf(fileName)
        for (name in candidates) {
            val f = File(uiDir, name)
            if (!f.exists()) continue
            val bmp = BitmapFactory.decodeFile(f.absolutePath) ?: continue
            // Slice multi-state horizontal sprite strips (e.g. 2:1 red/yellow state icons) to frame 0.
            return if (bmp.width >= bmp.height * 3 / 2 && bmp.height > 0) {
                android.graphics.Bitmap.createBitmap(bmp, 0, 0, bmp.height, bmp.height)
            } else {
                bmp
            }
        }
        return null
    }

    private fun scsCardDrawable(radPx: Float, bgColor: Int, strokeColor: Int): android.graphics.drawable.GradientDrawable {
        return android.graphics.drawable.GradientDrawable().apply {
            shape = android.graphics.drawable.GradientDrawable.RECTANGLE
            cornerRadius = radPx
            setColor(bgColor)
            setStroke(2, strokeColor)
        }
    }

    private fun scsDriveCircleDrawable(): android.graphics.drawable.GradientDrawable {
        return android.graphics.drawable.GradientDrawable().apply {
            shape = android.graphics.drawable.GradientDrawable.OVAL
            setColor(Color.rgb(235, 245, 220))
            setStroke(16, Color.rgb(135, 195, 58))
        }
    }

    /**
     * Full authentic ATS 1.32 1440x900 desktop composition matching parsed .sii files:
     * - Top-left: local clock bar + active rig/diagnostics cards
     * - Top-right: PLAYER card (truck thumbnail + driver portrait + Level/XP/Rating + 8 unique icons)
     * - Bottom-right: COMPANY card (company emblem + stacked stats + 6 unique icons)
     * - Bottom-left: true 1:1 circular DRIVE button using real decoded base.scs drive_1.png
     * - Bottom-center: translucent 10-icon double dock in 2 groups of 5 (all unique icons)
     */
    private fun buildDesktopUiLayout() {
        val vw = desktopUiRoot.width.takeIf { it > 0 } ?: resources.displayMetrics.widthPixels
        val vh = desktopUiRoot.height.takeIf { it > 0 } ?: resources.displayMetrics.heightPixels
        if (vw <= 0 || vh <= 0) return
        val sx = vw / 1440f
        val sy = vh / 900f
        desktopUiRoot.removeAllViews()

        val panelBg = Color.argb(224, 22, 24, 28)
        val panelEdge = Color.argb(185, 110, 114, 122)
        val headerBg = Color.argb(232, 44, 46, 52)
        val money = NumberFormat.getCurrencyInstance(Locale.US).apply {
            maximumFractionDigits = 0
        }.format(prefs.balanceUsd)
        val truckLabel = prefs.selectedTruck.replace('_', ' ').split(' ')
            .joinToString(" ") { w -> w.replaceFirstChar { it.uppercase() } }

        fun place(view: View, l: Float, r: Float, t: Float, b: Float) {
            val lp = android.widget.FrameLayout.LayoutParams(
                ((r - l) * sx).roundToInt().coerceAtLeast(1),
                ((t - b) * sy).roundToInt().coerceAtLeast(1)
            )
            lp.leftMargin = (l * sx).roundToInt()
            lp.topMargin = ((900f - t) * sy).roundToInt()
            desktopUiRoot.addView(view, lp)
        }

        fun iconTile(label: String, iconFile: String, fallbackFile: String, iconPx: Int, action: () -> Unit): LinearLayout {
            return LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                gravity = android.view.Gravity.CENTER
                setPadding(2, 2, 2, 2)
                isClickable = true
                isFocusable = true
                setOnClickListener { action() }
                val bmp = loadSingleIconBitmap(iconFile, fallbackFile)
                if (bmp != null) {
                    addView(ImageView(context).apply {
                        setImageBitmap(bmp)
                        scaleType = ImageView.ScaleType.FIT_CENTER
                    }, LinearLayout.LayoutParams(iconPx, iconPx))
                }
                addView(TextView(context).apply {
                    text = label
                    typeface = android.graphics.Typeface.SANS_SERIF
                    setTextColor(Color.rgb(242, 244, 248))
                    textSize = if (label.contains("Recruitment") || label.contains("Adjustments")) 6.5f else 7.5f
                    gravity = android.view.Gravity.CENTER
                    maxLines = 2
                    setLineSpacing(0f, 0.90f)
                })
            }
        }

        // 1. Top-left live clock bar + active rig/route & diagnostics cards
        val liveClock = java.text.SimpleDateFormat("EEE HH:mm", Locale.US).format(java.util.Date())
        val cityLabel = if (prefs.selectedCity.isBlank()) {
            "Default Hwy"
        } else {
            prefs.selectedCity.replace('_', ' ').split(' ').joinToString(" ") { w -> w.replaceFirstChar { it.uppercase() } }
        }
        val timeBar = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = android.view.Gravity.CENTER_VERTICAL
            background = scsCardDrawable(6f, panelBg, panelEdge)
            setPadding(16, 4, 16, 4)
            addView(TextView(context).apply {
                text = "Local Time: "
                typeface = android.graphics.Typeface.SANS_SERIF
                setTextColor(Color.rgb(215, 218, 224))
                textSize = 10f
            })
            addView(TextView(context).apply {
                text = liveClock
                typeface = android.graphics.Typeface.create(android.graphics.Typeface.SANS_SERIF, android.graphics.Typeface.BOLD)
                setTextColor(Color.rgb(240, 198, 42))
                textSize = 10f
            })
        }
        place(timeBar, 16f, 276f, 886f, 846f)

        listOf(
            Triple(836f to 766f, "ico_truckmgr.png" to "ico_truck.png", "$truckLabel\n$cityLabel"),
            Triple(756f to 686f, "ico_diag.png" to "ico_options.png", "Diagnostics\nATS 1.32 • Ready")
        ).forEach { (tb, icoPair, msg) ->
            val card = LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = android.view.Gravity.CENTER_VERTICAL
                background = scsCardDrawable(6f, panelBg, panelEdge)
                setPadding(12, 6, 12, 6)
                loadSingleIconBitmap(icoPair.first, icoPair.second)?.let { b ->
                    addView(ImageView(context).apply {
                        setImageBitmap(b)
                        scaleType = ImageView.ScaleType.FIT_CENTER
                    }, LinearLayout.LayoutParams((38f * sy).roundToInt(), (38f * sy).roundToInt()).apply {
                        rightMargin = 10
                    })
                }
                addView(TextView(context).apply {
                    text = msg
                    typeface = android.graphics.Typeface.SANS_SERIF
                    setTextColor(Color.rgb(235, 238, 244))
                    textSize = 9.5f
                })
            }
            place(card, 16f, 276f, tb.first, tb.second)
        }

        // 2. Top-right PLAYER card (truck thumbnail + driver portrait + Level/XP/Rating + 8 unique icons)
        val pIconPx = (48f * sy).roundToInt().coerceAtLeast(34)
        val pCard = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = scsCardDrawable(8f, panelBg, panelEdge)
            setPadding(8, 6, 8, 6)
            addView(TextView(context).apply {
                text = "PLAYER"
                gravity = android.view.Gravity.CENTER
                setTextColor(Color.WHITE)
                textSize = 10.5f
                typeface = android.graphics.Typeface.create(android.graphics.Typeface.SANS_SERIF, android.graphics.Typeface.BOLD)
                background = scsCardDrawable(5f, headerBg, headerBg)
                setPadding(0, 4, 0, 4)
            })
            // Truck thumbnail + driver portrait row
            val thumbRow = LinearLayout(context).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = android.view.Gravity.CENTER_VERTICAL
                setPadding(2, 6, 2, 4)
                val thumbH = (58f * sy).roundToInt().coerceAtLeast(40)
                addView(android.widget.FrameLayout(context).apply {
                    background = scsCardDrawable(4f, Color.argb(235, 38, 42, 48), Color.argb(200, 75, 80, 90))
                    loadSingleIconBitmap("ico_truck.png")?.let { b ->
                        addView(ImageView(context).apply {
                            setImageBitmap(b)
                            scaleType = ImageView.ScaleType.FIT_CENTER
                            setPadding(8, 6, 8, 6)
                        }, android.widget.FrameLayout.LayoutParams(
                            android.widget.FrameLayout.LayoutParams.MATCH_PARENT,
                            android.widget.FrameLayout.LayoutParams.MATCH_PARENT
                        ))
                    }
                }, LinearLayout.LayoutParams(0, thumbH, 1.75f).apply { rightMargin = 6 })
                addView(android.widget.FrameLayout(context).apply {
                    background = scsCardDrawable(4f, Color.argb(235, 48, 52, 60), Color.argb(200, 88, 94, 104))
                    loadSingleIconBitmap("driver_portrait.png", "ico_profiles.png")?.let { b ->
                        addView(ImageView(context).apply {
                            setImageBitmap(b)
                            scaleType = ImageView.ScaleType.CENTER_CROP
                            setPadding(2, 2, 2, 2)
                        }, android.widget.FrameLayout.LayoutParams(
                            android.widget.FrameLayout.LayoutParams.MATCH_PARENT,
                            android.widget.FrameLayout.LayoutParams.MATCH_PARENT
                        ))
                    }
                }, LinearLayout.LayoutParams(0, thumbH, 1f))
            }
            addView(thumbRow)
            // Level / XP / Rating strip
            addView(LinearLayout(context).apply {
                orientation = LinearLayout.HORIZONTAL
                setPadding(4, 2, 4, 4)
                addView(TextView(context).apply {
                    text = "Level 12 (24,500 XP)"
                    typeface = android.graphics.Typeface.SANS_SERIF
                    setTextColor(Color.rgb(235, 238, 244))
                    textSize = 8f
                }, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
                addView(TextView(context).apply {
                    text = "Rating: 8.5"
                    typeface = android.graphics.Typeface.create(android.graphics.Typeface.SANS_SERIF, android.graphics.Typeface.BOLD)
                    setTextColor(Color.rgb(240, 198, 42))
                    textSize = 8f
                })
            })
            val grid = listOf(
                Triple("Progress\nHistory", "ico_progress.png" to "ico_job.png") { openProgressDrawer() },
                Triple("Skills", "ico_skills.png" to "ico_cargo.png") { openSkillsDrawer() },
                Triple("Truck\nDealers", "ico_tdealer.png" to "ico_truck.png") { openTrucksDrawer() },
                Triple("Trailer\nDealer", "ico_trdealer.png" to "ico_trailer.png") { openTrailerDealerDrawer() },
                Triple("Truck\nUpgrades", "ico_tupgrade.png" to "ico_options.png") { openTruckUpgradesDrawer() },
                Triple("Trailer\nUpgrades", "ico_trupgrade.png" to "ico_cargo.png") { openTrailerUpgradesDrawer() },
                Triple("Cabin\nAdjustments", "ico_cabin.png" to "ico_map.png") { openCabinAdjustDrawer() },
                Triple("Diagnostics", "ico_diag.png" to "ico_options.png") { openOptionsDrawer() }
            )
            for (rowIdx in 0..1) {
                addView(LinearLayout(context).apply {
                    orientation = LinearLayout.HORIZONTAL
                    gravity = android.view.Gravity.CENTER_VERTICAL
                    for (c in 0..3) {
                        val (lbl, icoPair, act) = grid[rowIdx * 4 + c]
                        addView(iconTile(lbl, icoPair.first, icoPair.second, pIconPx, act),
                            LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
                    }
                }, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f))
            }
        }
        place(pCard, 1086f, 1424f, 886f, 444f)

        // 3. Bottom-right COMPANY card (emblem + clean stacked stats + 6 unique icons)
        val cCard = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = scsCardDrawable(8f, panelBg, panelEdge)
            setPadding(8, 6, 8, 6)
            addView(TextView(context).apply {
                text = "OPEN ATS CORP"
                gravity = android.view.Gravity.CENTER
                setTextColor(Color.WHITE)
                textSize = 10.5f
                typeface = android.graphics.Typeface.create(android.graphics.Typeface.SANS_SERIF, android.graphics.Typeface.BOLD)
                background = scsCardDrawable(5f, headerBg, headerBg)
                setPadding(0, 4, 0, 4)
            })
            val statsRow = LinearLayout(context).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = android.view.Gravity.CENTER_VERTICAL
                setPadding(4, 6, 4, 4)
                val emblemSize = (64f * sy).roundToInt().coerceAtLeast(46)
                addView(android.widget.FrameLayout(context).apply {
                    background = scsCardDrawable(6f, Color.argb(235, 40, 44, 52), Color.argb(200, 90, 96, 108))
                    loadSingleIconBitmap("company_emblem.png", "ico_bank.png")?.let { b ->
                        addView(ImageView(context).apply {
                            setImageBitmap(b)
                            scaleType = ImageView.ScaleType.FIT_CENTER
                            setPadding(6, 6, 6, 6)
                        }, android.widget.FrameLayout.LayoutParams(
                            android.widget.FrameLayout.LayoutParams.MATCH_PARENT,
                            android.widget.FrameLayout.LayoutParams.MATCH_PARENT
                        ))
                    }
                }, LinearLayout.LayoutParams(emblemSize, emblemSize).apply { rightMargin = 10 })
                addView(LinearLayout(context).apply {
                    orientation = LinearLayout.VERTICAL
                    addView(TextView(context).apply {
                        text = "Your money: $money"
                        typeface = android.graphics.Typeface.create(android.graphics.Typeface.SANS_SERIF, android.graphics.Typeface.BOLD)
                        setTextColor(Color.rgb(240, 198, 42))
                        textSize = 8.5f
                        maxLines = 1
                    })
                    listOf("Garages: 1", "Trucks: 4", "Trailers: 1", "Drivers: 1").forEach { line ->
                        addView(TextView(context).apply {
                            text = line
                            typeface = android.graphics.Typeface.SANS_SERIF
                            setTextColor(Color.rgb(225, 228, 235))
                            textSize = 8f
                            maxLines = 1
                        })
                    }
                }, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
            }
            addView(statsRow)
            val grid = listOf(
                Triple("Truck\nManager", "ico_truckmgr.png" to "ico_truck.png") { openTrucksDrawer() },
                Triple("Trailer\nManager", "ico_trailermgr.png" to "ico_trailer.png") { openTrailerManagerDrawer() },
                Triple("Driver\nManager", "ico_drivermgr.png" to "ico_job.png") { openDriverManagerDrawer() },
                Triple("Garage\nManager", "ico_garagemgr.png" to "ico_map.png") { openGarageManagerDrawer() },
                Triple("Bank", "ico_bank.png" to "ico_cargo.png") { openBankDrawer() },
                Triple("Recruitment\nAgency", "ico_recruit.png" to "ico_options.png") { openRecruitmentDrawer() }
            )
            for (rowIdx in 0..1) {
                addView(LinearLayout(context).apply {
                    orientation = LinearLayout.HORIZONTAL
                    gravity = android.view.Gravity.CENTER_VERTICAL
                    for (c in 0..3) {
                        val idx = rowIdx * 4 + c
                        if (idx < grid.size) {
                            val (lbl, icoPair, act) = grid[idx]
                            addView(iconTile(lbl, icoPair.first, icoPair.second, pIconPx, act),
                                LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
                        } else {
                            addView(View(context), LinearLayout.LayoutParams(0, 1, 1f))
                        }
                    }
                }, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f))
            }
        }
        place(cCard, 1086f, 1424f, 428f, 14f)

        // 4. Bottom-left authentic PC ATS labeled "DRIVE" button (amber/gold accent, TextView avoids Button padding clipping)
        val driveW = (168f * sx).roundToInt().coerceAtLeast(124)
        val driveH = (58f * sy).roundToInt().coerceAtLeast(44)
        val driveBtn = TextView(this).apply {
            text = "DRIVE"
            gravity = android.view.Gravity.CENTER
            includeFontPadding = false
            setPadding(0, 0, 0, 0)
            setTextColor(Color.parseColor("#0E1012"))
            textSize = 16f
            letterSpacing = 0.14f
            typeface = android.graphics.Typeface.create("sans-serif-black", android.graphics.Typeface.BOLD)
            setBackgroundResource(R.drawable.ats_btn_amber)
            isClickable = true
            isFocusable = true
            setOnClickListener { launchDrive() }
        }
        val driveLp = android.widget.FrameLayout.LayoutParams(driveW, driveH).apply {
            leftMargin = (20f * sx).roundToInt()
            topMargin = ((900f - 18f) * sy - driveH).roundToInt()
        }
        desktopUiRoot.addView(driveBtn, driveLp)

        // 5. Bottom-center 10-icon translucent dark dock in 2 groups of 5 (all unique icons)
        val dockIconPx = (46f * sy).roundToInt().coerceAtLeast(32)
        val dockBar = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = android.view.Gravity.CENTER_VERTICAL
            background = scsCardDrawable(10f, Color.argb(218, 18, 20, 24), Color.argb(180, 98, 102, 110))
            setPadding(10, 4, 10, 4)
            val g1 = listOf(
                Triple("Job\nMarket", "ico_job_market.png" to "ico_job.png") { openJobsDrawer() },
                Triple("World\nMap", "ico_world_map.png" to "ico_map.png") { openCitiesDrawer() },
                Triple("Radio", "ico_radio.png" to "ico_options.png") { openRadioDrawer() },
                Triple("E-mail", "ico_email.png" to "ico_job.png") { openEmailDrawer() },
                Triple("Photo\nStudio", "ico_photo.png" to "ico_options.png") { openPhotoStudioDrawer() }
            )
            val g2 = listOf(
                Triple("Vehicle\nBrowser", "ico_browser.png" to "ico_truck.png") { openVehicleBrowser() },
                Triple("Save &\nLoad", "ico_saveload.png" to "ico_cargo.png") { openSaveLoadDrawer() },
                Triple("Options", "ico_dock_opts.png" to "ico_options.png") { openOptionsDrawer() },
                Triple("Profiles", "ico_profiles.png" to "ico_job.png") { openProfilesDrawer() },
                Triple("Quit", "ico_quit.png" to "ico_exit.png") {
                    stopMenuShowcase()
                    finishAffinity()
                }
            )
            g1.forEach { (lbl, icoPair, act) ->
                addView(iconTile(lbl, icoPair.first, icoPair.second, dockIconPx, act),
                    LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.MATCH_PARENT, 1f))
            }
            addView(View(context).apply {
                setBackgroundColor(Color.argb(165, 88, 92, 102))
            }, LinearLayout.LayoutParams(2, LinearLayout.LayoutParams.MATCH_PARENT).apply {
                setMargins(6, 10, 6, 10)
            })
            g2.forEach { (lbl, icoPair, act) ->
                addView(iconTile(lbl, icoPair.first, icoPair.second, dockIconPx, act),
                    LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.MATCH_PARENT, 1f))
            }
        }
        place(dockBar, 200f, 1066f, 134f, 10f)
    }

    private fun startMenuMusic() {
        val f = File(uiDir, "menu_music.ogg")
        if (!f.exists() || prefs.audioMuted) return
        try {
            val mp = MediaPlayer()
            mp.setDataSource(f.absolutePath)
            mp.isLooping = true
            val v = (0.35f * prefs.engineVolume).coerceIn(0f, 1f)
            mp.setVolume(v, v)
            mp.prepare()
            mp.start()
            menuMusic = mp
        } catch (_: Throwable) {
            menuMusic = null
        }
    }

    private fun stopMenuMusic() {
        val mp = menuMusic
        menuMusic = null
        try {
            mp?.stop()
            mp?.release()
        } catch (_: Throwable) {
        }
    }

    private fun runSplashSequence() {
        if (splashShown) {
            splashOverlay.visibility = View.GONE
            return
        }
        splashShown = true
        showSplashStage(
            File(uiDir, "scs_logo.png"),
            "SCS SOFTWARE",
            "PRESENTS"
        )
        uiHandler.postDelayed({
            if (!splashSkipped) {
                showSplashStage(
                    File(uiDir, "ats_logo.png"),
                    "AMERICAN TRUCK SIMULATOR",
                    "ATS 1.32 • NATIVE VULKAN"
                )
            }
        }, 1600)
        uiHandler.postDelayed({ dismissSplash() }, 3400)
    }

    private fun showSplashStage(logoFile: File, fallbackTitle: String, sub: String) {
        if (logoFile.exists()) {
            val bmp = BitmapFactory.decodeFile(logoFile.absolutePath)
            if (bmp != null) {
                splashLogoImg.setImageBitmap(bmp)
                splashLogoImg.visibility = View.VISIBLE
                splashLogoText.visibility = View.GONE
            } else {
                splashLogoImg.visibility = View.GONE
                splashLogoText.text = fallbackTitle
                splashLogoText.visibility = View.VISIBLE
            }
        } else {
            splashLogoImg.visibility = View.GONE
            splashLogoText.text = fallbackTitle
            splashLogoText.visibility = View.VISIBLE
        }
        splashSubText.text = sub
    }

    private fun dismissSplash() {
        if (splashSkipped) return
        splashSkipped = true
        splashOverlay.animate().alpha(0f).setDuration(260).withEndAction {
            splashOverlay.visibility = View.GONE
            splashOverlay.alpha = 1f
        }.start()
    }

    private fun refreshHeader() {
        buildDesktopUiLayout()
    }

    private fun requireGameDir(): String? {
        val dir = prefs.gameDir.trim()
        if (dir.isEmpty()) {
            openOptionsDrawer()
            Toast.makeText(this, "Open Diagnostics to select your ATS folder", Toast.LENGTH_LONG).show()
            return null
        }
        return dir
    }

    private fun launchDrive(jobIdx: Int = -1) {
        val dir = requireGameDir() ?: return
        stopMenuMusic()
        val intent = Intent(this, WorldActivity::class.java).apply {
            putExtra(WorldActivity.EXTRA_GAME_DIR, dir)
            putExtra(WorldActivity.EXTRA_JOB_IDX, jobIdx)
        }
        startActivity(intent)
    }

    private fun showDrawer(title: String) {
        drawerTitle.text = title
        drawerBody.removeAllViews()
        drawerFooter.removeAllViews()
        drawerFooter.visibility = View.GONE
        drawerOverlay.visibility = View.VISIBLE
    }

    private fun closeDrawer() {
        drawerFooter.removeAllViews()
        drawerFooter.visibility = View.GONE
        drawerOverlay.visibility = View.GONE
    }

    private fun openVehicleBrowser(truckId: String = prefs.selectedTruck) {
        closeDrawer()
        val intent = Intent(this, VehicleBrowserActivity::class.java).apply {
            putExtra(VehicleBrowserActivity.EXTRA_TRUCK_ID, truckId)
        }
        startActivity(intent)
    }

    private fun addDrawerRow(label: String, sub: String? = null, onClick: () -> Unit) {
        drawerBody.addView(AtsUiKit.makeScsRow(this, label, sub, onClick = onClick))
    }

    private fun openTrucksDrawer() {
        val dir = requireGameDir() ?: return
        showDrawer("TRUCK MANAGER")
        addDrawerRow("Scanning installed trucks...") {}
        worker.execute {
            val raw = bridge.nativeDiscoverTrucks(dir)
            val items = raw.lines()
                .mapNotNull { line ->
                    val p = line.split("|")
                    if (p.size >= 2 && p[0].isNotBlank()) p[0] to p[1] else null
                }
                .ifEmpty { listOf("kenworth_w900" to "Kenworth W900") }
            runOnUiThread {
                AtsUiKit.buildTruckManagerPanel(
                    this,
                    drawerBody,
                    items,
                    prefs.selectedTruck,
                    prefs.homeGarage,
                    onSelectTruck = { id ->
                        prefs.selectedTruck = id
                        refreshHeader()
                        closeDrawer()
                        launchDrive()
                    },
                    onBack = { closeDrawer() },
                    footer = drawerFooter,
                    onRelocate = { id ->
                        prefs.selectedTruck = id
                        refreshHeader()
                        openCitiesDrawer()
                    },
                    onOpenShowroom = { id -> openVehicleBrowser(id) },
                )
            }
        }
    }

    private fun openCitiesDrawer() {
        val dir = requireGameDir() ?: return
        showDrawer("WORLD MAP")
        addDrawerRow("Scanning verified ATS 1.32 cities...") {}
        worker.execute {
            val raw = bridge.nativeListCities(dir)
            val points = AtsUiKit.parseCityPoints(raw)
            val names = points.map { it.name }
            val mapBackground = AtsUiKit.loadCachedWorldMapBackground(dir) { bridge.nativeLoadWorldMapRgba(it) }
            runOnUiThread {
                drawerTitle.text = "WORLD MAP  (${names.size} CITIES)"
                AtsUiKit.buildWorldMapPanel(
                    this,
                    drawerBody,
                    names,
                    prefs.selectedCity,
                    onFastTravel = { n ->
                        prefs.selectedCity = n
                        refreshHeader()
                        closeDrawer()
                        launchDrive()
                    },
                    onBack = { closeDrawer() },
                    footer = drawerFooter,
                    cityPoints = points,
                    mapBackground = mapBackground,
                )
            }
        }
    }

    private fun openJobsDrawer() {
        val dir = requireGameDir() ?: return
        showDrawer("JOB MARKET")
        addDrawerRow("Loading Quick Jobs...") {}
        worker.execute {
            val raw = bridge.nativeListJobs(dir)
            val jobs = raw.lines().mapNotNull { l ->
                val p = l.split("|")
                if (p.size >= 4) p else null
            }
            runOnUiThread {
                drawerTitle.text = "JOB MARKET  (${jobs.size})"
                AtsUiKit.buildJobMarketPanel(
                    this,
                    drawerBody,
                    jobs,
                    includeFreeRoam = false,
                    onTakeJob = { idx ->
                        closeDrawer()
                        launchDrive(jobIdx = idx)
                    },
                    onBack = { closeDrawer() },
                    footer = drawerFooter,
                )
            }
        }
    }

    private fun openOptionsDrawer() {
        showDrawer("OPTIONS")
        AtsUiKit.buildOptionsPanel(
            this,
            drawerBody,
            prefs,
            onApply = { refreshHeader() },
            onClose = { closeDrawer() },
            footer = drawerFooter,
            onMissingTexturePaths = { bridge.nativeMissingTexturePaths() },
            onCopyReport = {
                val clip = getSystemService(android.content.Context.CLIPBOARD_SERVICE) as android.content.ClipboardManager
                val ver = runCatching { packageManager.getPackageInfo(packageName, 0).versionName }.getOrDefault("0.23.0-android-port")
                val extra = if (prefs.lastGfxReport.isNotBlank()) "\n${prefs.lastGfxReport}" else ""
                val summary = "OpenATS $ver | preset=${prefs.presetLabel()} | truck=${prefs.selectedTruck} | city=${prefs.selectedCity} | dir=${prefs.gameDir}$extra"
                clip.setPrimaryClip(android.content.ClipData.newPlainText("ATS Report", summary))
                Toast.makeText(this, "Copied report to clipboard", Toast.LENGTH_SHORT).show()
            },
            onOpenDiagnostics = {
                closeDrawer()
                startActivity(Intent(this, MainActivity::class.java))
            },
            onAudioChanged = {
                if (prefs.audioMuted) stopMenuMusic() else startMenuMusic()
                menuMusic?.setVolume(0.35f * prefs.engineVolume, 0.35f * prefs.engineVolume)
            },
            onGameDirChanged = { newDir ->
                Toast.makeText(this, "Archive folder set:\n$newDir", Toast.LENGTH_SHORT).show()
                extractRealAtsAssets()
                refreshHeader()
                stopMenuShowcase()
                if (menuSurface.holder.surface.isValid && surfaceWidth > 0 && surfaceHeight > 0) {
                    startMenuShowcase(menuSurface.holder)
                }
            },
            onTitleChanged = { drawerTitle.text = it },
        )
    }

    private fun openCabinAdjustDrawer() {
        showDrawer("CABIN ADJUSTMENTS")
        AtsUiKit.buildCabinAdjustPanel(this, drawerBody, drawerFooter, prefs) {
            Toast.makeText(this, "Cabin settings saved", Toast.LENGTH_SHORT).show()
            closeDrawer()
        }
    }

    private fun openTruckUpgradesDrawer() {
        showDrawer("TRUCK UPGRADES")
        AtsUiKit.buildTruckUpgradesPanel(this, drawerBody, drawerFooter, prefs) {
            refreshHeader()
            Toast.makeText(this, "Truck configuration saved", Toast.LENGTH_SHORT).show()
            closeDrawer()
        }
    }

    private fun openRadioDrawer() {
        showDrawer("RADIO & AUDIO")
        AtsUiKit.buildRadioPanel(this, drawerBody, drawerFooter, prefs, onAudioChanged = {
            if (prefs.audioMuted) stopMenuMusic() else startMenuMusic()
        }) { closeDrawer() }
    }

    private fun openBankDrawer() {
        showDrawer("BANK")
        AtsUiKit.buildBankPanel(this, drawerBody, drawerFooter, prefs, onChanged = { refreshHeader() }) {
            closeDrawer()
        }
    }

    private fun openSaveLoadDrawer() {
        showDrawer("SAVE & LOAD")
        AtsUiKit.buildSaveLoadPanel(this, drawerBody, drawerFooter, prefs, onChanged = { refreshHeader() }) {
            closeDrawer()
        }
    }

    private fun openProfilesDrawer() {
        showDrawer("PROFILES")
        AtsUiKit.buildProfilesPanel(this, drawerBody, drawerFooter, prefs, onChanged = { refreshHeader() }) {
            closeDrawer()
        }
    }

    private fun openProgressDrawer() {
        showDrawer("PROGRESS HISTORY")
        AtsUiKit.buildSimpleInfoPanel(
            this, drawerBody, drawerFooter,
            listOf(
                Triple("Driver Profile", "Active company owner", prefs.profileName),
                Triple("Completed Deliveries", "Quick jobs & freight", "${prefs.deliveriesCount} jobs"),
                Triple("Total Distance", "Logged highway miles", "${prefs.totalMiles} mi"),
                Triple("Current Balance", "Cash on hand", "\$${prefs.balanceUsd}"),
                Triple("Active Rig", "Assigned truck", prefs.selectedTruck.replace('_', ' ').uppercase()),
            ),
            onPrimary = { closeDrawer() },
        )
    }

    private fun openSkillsDrawer() {
        showDrawer("SKILLS")
        AtsUiKit.buildSimpleInfoPanel(
            this, drawerBody, drawerFooter,
            listOf(
                Triple("ADR / Hazmat", "Class 1–6 dangerous cargo unlocked", "LVL 3"),
                Triple("Long Distance", "Cross-state interstate routes", "LVL 4"),
                Triple("High Value Cargo", "Bonus payout on fragile/machinery", "LVL 2"),
                Triple("Fragile Cargo", "Careful braking & cornering bonus", "LVL 2"),
                Triple("Just-in-Time Delivery", "Urgent dispatch contracts", "LVL 3"),
                Triple("Eco-Driving", "Fuel efficiency optimization", "LVL 2"),
            ),
            onPrimary = { closeDrawer() },
        )
    }

    private fun openTrailerDealerDrawer() {
        showDrawer("TRAILER DEALER")
        AtsUiKit.buildSimpleInfoPanel(
            this, drawerBody, drawerFooter,
            listOf(
                Triple("53' Dry Van", "Standard enclosed box trailer", "\$32,500"),
                Triple("53' Reefer", "Refrigerated food & produce", "\$44,000"),
                Triple("Chemical Tanker", "Industrial & acid tanker", "\$56,500"),
                Triple("48' Flatbed", "Steel coils, lumber & pipes", "\$29,800"),
            ),
            secondaryText = "TAKE JOB",
            onSecondary = { openJobsDrawer() },
            onPrimary = { closeDrawer() },
        )
    }

    private fun openTrailerUpgradesDrawer() {
        showDrawer("TRAILER UPGRADES")
        AtsUiKit.buildSimpleInfoPanel(
            this, drawerBody, drawerFooter,
            listOf(
                Triple("Chassis Configuration", "Tandem slide axle layout", "STANDARD"),
                Triple("Body Finish", "Matches active paint preset", prefs.truckPaint.uppercase()),
                Triple("Lighting Package", "LED marker & rear brake strip", "INSTALLED"),
                Triple("Wheel Set", "Polished aluminum 22.5\"", "INSTALLED"),
            ),
            onPrimary = { closeDrawer() },
        )
    }

    private fun openTrailerManagerDrawer() {
        showDrawer("TRAILER MANAGER")
        AtsUiKit.buildSimpleInfoPanel(
            this, drawerBody, drawerFooter,
            listOf(
                Triple("Owned Acid Tanker", "Parked at ${prefs.homeGarage.replace('_', ' ').uppercase()}", "READY"),
                Triple("Active Load", "Use Job Market to dispatch", prefs.activeJobLabel.ifBlank { "FREE ROAM" }),
            ),
            secondaryText = "JOB MARKET",
            onSecondary = { openJobsDrawer() },
            onPrimary = { closeDrawer() },
        )
    }

    private fun openDriverManagerDrawer() {
        showDrawer("DRIVER MANAGER")
        AtsUiKit.buildSimpleInfoPanel(
            this, drawerBody, drawerFooter,
            listOf(
                Triple(prefs.profileName, "Owner-Operator • ${prefs.selectedTruck.replace('_', ' ').uppercase()}", "ACTIVE"),
                Triple("AI Drivers", "Recruit more drivers at Recruitment Agency", "0 HIRED"),
            ),
            secondaryText = "RECRUITMENT",
            onSecondary = { openRecruitmentDrawer() },
            onPrimary = { closeDrawer() },
        )
    }

    private fun openGarageManagerDrawer() {
        showDrawer("GARAGE MANAGER")
        AtsUiKit.buildSimpleInfoPanel(
            this, drawerBody, drawerFooter,
            listOf(
                Triple("Home Garage: ${prefs.homeGarage.replace('_', ' ').uppercase()}", "1/3 bays occupied • Fuel & rest available", "OWNED"),
                Triple("Current City: ${prefs.selectedCity.ifBlank { "nogales" }.replace('_', ' ').uppercase()}", "Tap World Map to relocate or fast travel", "ACTIVE"),
            ),
            secondaryText = "WORLD MAP",
            onSecondary = { openCitiesDrawer() },
            onPrimary = { closeDrawer() },
        )
    }

    private fun openRecruitmentDrawer() {
        showDrawer("RECRUITMENT AGENCY")
        AtsUiKit.buildSimpleInfoPanel(
            this, drawerBody, drawerFooter,
            listOf(
                Triple("Alex M.", "Rating 3.3 • Long Distance 2, ADR 1", "\$1,500"),
                Triple("Jordan R.", "Rating 2.8 • High Value 1, Eco 2", "\$1,500"),
                Triple("Samira K.", "Rating 4.1 • Just-in-Time 2, Fragile 2", "\$1,500"),
            ),
            onPrimary = { closeDrawer() },
        )
    }

    private fun openEmailDrawer() {
        showDrawer("E-MAIL")
        AtsUiKit.buildSimpleInfoPanel(
            this, drawerBody, drawerFooter,
            listOf(
                Triple("Welcome to Open ATS Corp", "Your Kenworth rig is fueled and ready in ${prefs.homeGarage.replace('_', ' ').uppercase()}.", "TODAY"),
                Triple("Dispatch Notice", "New Quick Jobs are available on the Job Market across CA, NV, AZ & NM.", "NEW"),
                Triple("Bank Statement", "Balance: \$${prefs.balanceUsd} • Outstanding loan: \$${prefs.loanUsd}.", "INFO"),
            ),
            onPrimary = { closeDrawer() },
        )
    }

    private fun openPhotoStudioDrawer() {
        showDrawer("PHOTO STUDIO")
        AtsUiKit.buildSimpleInfoPanel(
            this, drawerBody, drawerFooter,
            listOf(
                Triple("Interactive 3D Showroom", "Orbit 360° around W900, T680, 389 & 579 in full screen.", "OPEN"),
                Triple("Free Camera Mode", "While driving, tap camera button to switch to FREE cam.", "TIP"),
            ),
            secondaryText = "OPEN 3D VIEW",
            onSecondary = { openVehicleBrowser() },
            onPrimary = { closeDrawer() },
        )
    }

    override fun onDestroy() {
        super.onDestroy()
        stopMenuMusic()
        worker.shutdown()
    }

    companion object {
        private var splashShown = false
    }
}
