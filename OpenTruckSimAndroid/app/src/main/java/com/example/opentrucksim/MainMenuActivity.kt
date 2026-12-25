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

    private var menuMusic: MediaPlayer? = null
    private var splashSkipped = false
    private var waitingForStoragePerm = false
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

        findViewById<Button>(R.id.btnDrawerClose).setOnClickListener { drawerOverlay.visibility = View.GONE }
        splashOverlay.setOnClickListener { dismissSplash() }

        desktopUiRoot.addOnLayoutChangeListener { _, l, t, r, b, ol, ot, or_, ob ->
            if ((r - l) != (or_ - ol) || (b - t) != (ob - ot)) {
                buildDesktopUiLayout()
            }
        }

        val hasGameDir = prefs.gameDir.trim().isNotEmpty()
        menuSurface.visibility = if (hasGameDir) View.VISIBLE else View.GONE
        applyCachedUiArt()

        if (!hasGameDir) {
            // Fresh install: skip splash/Vulkan and immediately show visible ATS folder setup UI.
            splashSkipped = true
            splashShown = true
            splashOverlay.visibility = View.GONE
            showFirstRunSetupDialog()
            return
        }

        if (!bridge.ensureLoaded()) {
            splashSkipped = true
            splashShown = true
            splashOverlay.visibility = View.GONE
            showFatalErrorDialog(
                "Native Library Load Failed",
                bridge.loadError ?: "Failed to load libots_android_jni.so"
            )
            return
        }

        extractRealAtsAssets()
        runSplashSequence()
    }

    private fun showFatalErrorDialog(title: String, details: String) {
        if (isFinishing || isDestroyed) return
        val body = details.take(4000)
        androidx.appcompat.app.AlertDialog.Builder(this)
            .setTitle(title)
            .setMessage(body)
            .setCancelable(false)
            .setPositiveButton("Copy") { _, _ ->
                val clip = getSystemService(android.content.Context.CLIPBOARD_SERVICE) as android.content.ClipboardManager
                clip.setPrimaryClip(android.content.ClipData.newPlainText("OTS Error", body))
                Toast.makeText(this, "Error copied to clipboard", Toast.LENGTH_SHORT).show()
            }
            .setNeutralButton("Setup / Diagnostics") { _, _ ->
                startActivity(Intent(this, MainActivity::class.java))
            }
            .setNegativeButton("Dismiss", null)
            .show()
    }

    private fun hasStorageAccess(): Boolean {
        return android.os.Build.VERSION.SDK_INT < android.os.Build.VERSION_CODES.R ||
            android.os.Environment.isExternalStorageManager()
    }

    private fun autoFindAtsBaseScsDir(): File? {
        val root = File("/storage/emulated/0")
        if (!root.exists() || !root.canRead()) return null
        val priorityNames = listOf(
            "ATS", "ats", "American Truck Simulator", "Download", "Downloads",
            "Documents", "Games", "OTS", "ETS2"
        )
        // Quick direct check on common folders first.
        for (name in priorityNames) {
            val d = File(root, name)
            if (d.isDirectory && File(d, "base.scs").isFile) return d
        }
        // Depth-limited BFS (max 3 levels deep) across /storage/emulated/0.
        val queue = ArrayDeque<Pair<File, Int>>()
        queue.add(root to 0)
        val skip = setOf("Android", "DCIM", "Pictures", "Movies", "Music", "Alarms", "Ringtones", "Notifications")
        while (queue.isNotEmpty()) {
            val (dir, depth) = queue.removeFirst()
            if (File(dir, "base.scs").isFile) return dir
            if (depth >= 3) continue
            val children = try {
                dir.listFiles { f -> f.isDirectory && !f.name.startsWith(".") && f.name !in skip }
            } catch (_: Throwable) {
                null
            } ?: continue
            for (child in children) {
                queue.add(child to (depth + 1))
            }
        }
        return null
    }

    private fun applyGameDirAndReload(dirPath: String) {
        val clean = dirPath.trim()
        if (clean.isEmpty()) return
        prefs.gameDir = clean
        Toast.makeText(this, "ATS folder saved: $clean", Toast.LENGTH_SHORT).show()
        refreshHeader()
        drawerOverlay.visibility = View.GONE
        menuSurface.visibility = View.VISIBLE
        if (bridge.ensureLoaded()) {
            extractRealAtsAssets()
            if (menuSurface.holder.surface.isValid && surfaceWidth > 0 && surfaceHeight > 0) {
                stopMenuShowcase()
                startMenuShowcase(menuSurface.holder)
            }
        } else {
            showFatalErrorDialog(
                "Native Library Load Failed",
                bridge.loadError ?: "Failed to load libots_android_jni.so"
            )
        }
    }

    private fun showInAppFolderBrowser(startDir: File = File("/storage/emulated/0")) {
        if (isFinishing || isDestroyed) return
        var currentDir = if (startDir.exists() && startDir.isDirectory) startDir else File("/storage/emulated/0")

        val rootLayout = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            val p = (14 * resources.displayMetrics.density).roundToInt()
            setPadding(p, p / 2, p, p / 2)
        }

        val pathEdit = android.widget.EditText(this).apply {
            setText(currentDir.absolutePath)
            hint = "/storage/emulated/0/..."
            isSingleLine = true
            textSize = 12f
        }
        rootLayout.addView(pathEdit)

        val statusTv = TextView(this).apply {
            textSize = 11f
            setTextColor(Color.rgb(220, 175, 65))
            val p = (4 * resources.displayMetrics.density).roundToInt()
            setPadding(0, p, 0, p)
        }
        rootLayout.addView(statusTv)

        val listView = android.widget.ListView(this).apply {
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                (220 * resources.displayMetrics.density).roundToInt()
            )
        }
        rootLayout.addView(listView)

        val entries = mutableListOf<File>()
        val labels = mutableListOf<String>()
        val adapter = android.widget.ArrayAdapter(this, android.R.layout.simple_list_item_1, labels)
        listView.adapter = adapter

        fun refreshDir(dir: File) {
            currentDir = dir
            pathEdit.setText(dir.absolutePath)
            val hasBase = File(dir, "base.scs").isFile
            statusTv.text = if (hasBase) {
                "Found base.scs in this folder!"
            } else {
                "Select a folder containing base.scs"
            }
            entries.clear()
            labels.clear()
            val parent = dir.parentFile
            if (parent != null && parent.canRead()) {
                entries.add(parent)
                labels.add("..  (Parent Folder)")
            }
            val subdirs = try {
                dir.listFiles { f -> f.isDirectory && !f.name.startsWith(".") }
                    ?.sortedBy { it.name.lowercase(Locale.US) }
                    .orEmpty()
            } catch (_: Throwable) {
                emptyList()
            }
            for (d in subdirs) {
                entries.add(d)
                val mark = if (File(d, "base.scs").isFile) "  [base.scs]" else ""
                labels.add("${d.name}/$mark")
            }
            adapter.notifyDataSetChanged()
        }

        listView.setOnItemClickListener { _, _, pos, _ ->
            if (pos in entries.indices) {
                refreshDir(entries[pos])
            }
        }
        refreshDir(currentDir)

        androidx.appcompat.app.AlertDialog.Builder(this)
            .setTitle("Select ATS Folder (base.scs)")
            .setView(rootLayout)
            .setPositiveButton("Use This Folder") { _, _ ->
                val chosen = pathEdit.text.toString().trim()
                if (chosen.isNotEmpty() && File(chosen).isDirectory) {
                    applyGameDirAndReload(chosen)
                } else {
                    Toast.makeText(this, "Folder does not exist: $chosen", Toast.LENGTH_LONG).show()
                }
            }
            .setNeutralButton("Auto-Find") { _, _ ->
                val found = autoFindAtsBaseScsDir()
                if (found != null) {
                    applyGameDirAndReload(found.absolutePath)
                } else {
                    Toast.makeText(this, "base.scs not found in shared storage", Toast.LENGTH_LONG).show()
                    showInAppFolderBrowser(currentDir)
                }
            }
            .setNegativeButton("Cancel", null)
            .show()
    }

    private fun showFirstRunSetupDialog() {
        if (isFinishing || isDestroyed) return
        val needAllFiles = !hasStorageAccess()
        val msg = buildString {
            append("No American Truck Simulator (.scs) folder is selected yet.\n\n")
            if (needAllFiles) {
                append("On Android 11+, grant \"All files access\" (Special app access), then the app will auto-find base.scs.")
            } else {
                append("Tap \"Choose ATS Folder\" to browse or paste the folder containing base.scs.")
            }
        }
        val b = androidx.appcompat.app.AlertDialog.Builder(this)
            .setTitle("ATS First-Time Setup")
            .setMessage(msg)
            .setCancelable(true)
            .setPositiveButton("Choose ATS Folder") { _, _ ->
                showInAppFolderBrowser()
            }
        if (needAllFiles) {
            b.setNeutralButton("Grant Storage Access") { _, _ ->
                waitingForStoragePerm = true
                try {
                    val intent = Intent(
                        android.provider.Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION,
                        android.net.Uri.parse("package:$packageName")
                    )
                    startActivity(intent)
                } catch (_: Throwable) {
                    try {
                        startActivity(Intent(android.provider.Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION))
                    } catch (_: Throwable) {
                        waitingForStoragePerm = false
                        showInAppFolderBrowser()
                    }
                }
            }
        }
        b.setNegativeButton("Stay on Menu", null)
        b.show()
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

    private fun startMenuShowcase(holder: SurfaceHolder) {
        val dir = prefs.gameDir.trim()
        if (dir.isEmpty() || showcaseRunning || surfaceWidth <= 0 || surfaceHeight <= 0) return
        if (!bridge.ensureLoaded()) {
            uiHandler.post {
                showFatalErrorDialog(
                    "Native Library Load Failed",
                    bridge.loadError ?: "Failed to load libots_android_jni.so"
                )
            }
            return
        }
        showcaseRunning = true
        val w = surfaceWidth
        val h = surfaceHeight
        val truckId = prefs.selectedTruck
        val cacheDir = File(cacheDir, "ots_menu_cache").apply { mkdirs() }.absolutePath
        val surface = holder.surface
        showcaseThread = Thread {
            var handle = 0L
            try {
                handle = bridge.nativeMenuStart(dir, cacheDir, truckId, surface, w, h)
                var lastNs = System.nanoTime()
                while (showcaseRunning && handle != 0L) {
                    val now = System.nanoTime()
                    val dt = ((now - lastNs) / 1_000_000_000.0).toFloat().coerceIn(0.001f, 0.1f)
                    lastNs = now
                    val rc = bridge.nativeMenuStep(handle, dt)
                    if (rc != 0) break
                    try {
                        Thread.sleep(24)
                    } catch (_: InterruptedException) {
                        break
                    }
                }
            } catch (t: Throwable) {
                val err = "${t.javaClass.name}: ${t.message}\n${t.stackTraceToString()}"
                uiHandler.post { showFatalErrorDialog("Menu Renderer Error", err) }
            } finally {
                if (handle != 0L) {
                    try {
                        bridge.nativeMenuStop(handle)
                    } catch (_: Throwable) {
                    }
                }
            }
        }.apply {
            name = "ots-menu-showcase"
            start()
        }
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

    override fun onResume() {
        super.onResume()
        refreshHeader()
        if (prefs.gameDir.trim().isEmpty() && waitingForStoragePerm && hasStorageAccess()) {
            waitingForStoragePerm = false
            val found = autoFindAtsBaseScsDir()
            if (found != null) {
                applyGameDirAndReload(found.absolutePath)
                return
            } else {
                Toast.makeText(this, "Storage granted! Browse or paste your ATS folder.", Toast.LENGTH_LONG).show()
                showInAppFolderBrowser()
            }
        }
        val hasGameDir = prefs.gameDir.trim().isNotEmpty()
        menuSurface.visibility = if (hasGameDir) View.VISIBLE else View.GONE
        if (hasGameDir && menuSurface.holder.surface.isValid && surfaceWidth > 0 && surfaceHeight > 0) {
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
        if (dir.isEmpty() || !bridge.ensureLoaded()) return
        worker.execute {
            try {
                bridge.nativeExtractUiAssets(dir, uiDir.absolutePath)
                runOnUiThread {
                    applyCachedUiArt()
                    if (!prefs.audioMuted && menuMusic == null) {
                        startMenuMusic()
                    }
                }
            } catch (t: Throwable) {
                val err = "${t.javaClass.name}: ${t.message}\n${t.stackTraceToString()}"
                uiHandler.post { showFatalErrorDialog("UI Asset Extraction Error", err) }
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

    private fun soon(name: String) {
        Toast.makeText(this, "$name (coming soon)", Toast.LENGTH_SHORT).show()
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
                Triple("Progress\nHistory", "ico_progress.png" to "ico_job.png") { soon("Progress History") },
                Triple("Skills", "ico_skills.png" to "ico_cargo.png") { soon("Skills") },
                Triple("Truck\nDealers", "ico_tdealer.png" to "ico_truck.png") { openTrucksDrawer() },
                Triple("Trailer\nDealer", "ico_trdealer.png" to "ico_trailer.png") { soon("Trailer Dealer") },
                Triple("Truck\nUpgrades", "ico_tupgrade.png" to "ico_options.png") { soon("Truck Upgrades") },
                Triple("Trailer\nUpgrades", "ico_trupgrade.png" to "ico_cargo.png") { soon("Trailer Upgrades") },
                Triple("Cabin\nAdjustments", "ico_cabin.png" to "ico_map.png") { soon("Cabin Adjustments") },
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
                Triple("Trailer\nManager", "ico_trailermgr.png" to "ico_trailer.png") { soon("Trailer Manager") },
                Triple("Driver\nManager", "ico_drivermgr.png" to "ico_job.png") { soon("Driver Manager") },
                Triple("Garage\nManager", "ico_garagemgr.png" to "ico_map.png") { soon("Garage Manager") },
                Triple("Bank", "ico_bank.png" to "ico_cargo.png") { soon("Bank") },
                Triple("Recruitment\nAgency", "ico_recruit.png" to "ico_options.png") { soon("Recruitment Agency") }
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

        // 4. Bottom-left true 1:1 circular DRIVE button using real decoded base.scs drive_1.png
        val driveSize = (128f * sx.coerceAtMost(sy)).roundToInt().coerceAtLeast(64)
        val driveBmp = loadSingleIconBitmap("drive_1.png")
        val driveContainer = android.widget.FrameLayout(this).apply {
            isClickable = true
            isFocusable = true
            setOnClickListener {
                stopMenuShowcase()
                launchDrive()
            }
            if (driveBmp != null) {
                addView(ImageView(context).apply {
                    setImageBitmap(driveBmp)
                    scaleType = ImageView.ScaleType.FIT_CENTER
                }, android.widget.FrameLayout.LayoutParams(
                    android.widget.FrameLayout.LayoutParams.MATCH_PARENT,
                    android.widget.FrameLayout.LayoutParams.MATCH_PARENT
                ))
            } else {
                background = scsDriveCircleDrawable()
                addView(TextView(context).apply {
                    text = "DRIVE"
                    gravity = android.view.Gravity.CENTER
                    setTextColor(Color.rgb(22, 30, 18))
                    textSize = 11f
                    typeface = android.graphics.Typeface.create(android.graphics.Typeface.SANS_SERIF, android.graphics.Typeface.BOLD)
                }, android.widget.FrameLayout.LayoutParams(
                    android.widget.FrameLayout.LayoutParams.MATCH_PARENT,
                    android.widget.FrameLayout.LayoutParams.MATCH_PARENT
                ))
            }
        }
        val driveLp = android.widget.FrameLayout.LayoutParams(driveSize, driveSize).apply {
            leftMargin = (20f * sx).roundToInt()
            topMargin = ((900f - 14f) * sy - driveSize).roundToInt()
        }
        desktopUiRoot.addView(driveContainer, driveLp)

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
                Triple("Radio", "ico_radio.png" to "ico_options.png") { soon("Radio") },
                Triple("E-mail", "ico_email.png" to "ico_job.png") { soon("E-mail") },
                Triple("Photo\nStudio", "ico_photo.png" to "ico_options.png") { soon("Photo Studio") }
            )
            val g2 = listOf(
                Triple("Vehicle\nBrowser", "ico_browser.png" to "ico_truck.png") { openTrucksDrawer() },
                Triple("Save &\nLoad", "ico_saveload.png" to "ico_cargo.png") { soon("Save & Load") },
                Triple("Options", "ico_dock_opts.png" to "ico_options.png") { openOptionsDrawer() },
                Triple("Profiles", "ico_profiles.png" to "ico_job.png") { soon("Profiles") },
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
        drawerOverlay.visibility = View.VISIBLE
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
                    prefs.selectedCity,
                    onSelectTruck = { id ->
                        prefs.selectedTruck = id
                        refreshHeader()
                        drawerOverlay.visibility = View.GONE
                        stopMenuShowcase()
                        if (menuSurface.holder.surface.isValid && surfaceWidth > 0 && surfaceHeight > 0) {
                            startMenuShowcase(menuSurface.holder)
                        }
                    },
                    onBack = { drawerOverlay.visibility = View.GONE },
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
            val names = raw.lines()
                .mapNotNull { it.split("|").firstOrNull()?.takeIf { n -> n.isNotBlank() } }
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
                        drawerOverlay.visibility = View.GONE
                        launchDrive()
                    },
                    onBack = { drawerOverlay.visibility = View.GONE },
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
                        drawerOverlay.visibility = View.GONE
                        launchDrive(jobIdx = idx)
                    },
                    onBack = { drawerOverlay.visibility = View.GONE },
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
            onClose = { drawerOverlay.visibility = View.GONE },
            onCopyReport = {
                val clip = getSystemService(android.content.Context.CLIPBOARD_SERVICE) as android.content.ClipboardManager
                val ver = runCatching { packageManager.getPackageInfo(packageName, 0).versionName }.getOrDefault("0.15.0")
                val summary = "OpenATS $ver | truck=${prefs.selectedTruck} | city=${prefs.selectedCity} | dir=${prefs.gameDir}"
                clip.setPrimaryClip(android.content.ClipData.newPlainText("ATS Report", summary))
                Toast.makeText(this, "Copied report to clipboard", Toast.LENGTH_SHORT).show()
            },
            onOpenDiagnostics = {
                drawerOverlay.visibility = View.GONE
                startActivity(Intent(this, MainActivity::class.java))
            },
            onAudioChanged = {
                if (prefs.audioMuted) stopMenuMusic() else startMenuMusic()
                menuMusic?.setVolume(0.35f * prefs.engineVolume, 0.35f * prefs.engineVolume)
            },
            onChangeGameDir = {
                val start = prefs.gameDir.trim().takeIf { it.isNotEmpty() }?.let { File(it) }
                    ?: File("/storage/emulated/0")
                showInAppFolderBrowser(start)
            },
            onAutoFindGameDir = {
                val found = autoFindAtsBaseScsDir()
                if (found != null) {
                    applyGameDirAndReload(found.absolutePath)
                } else {
                    Toast.makeText(this, "base.scs not found; browse or paste path manually", Toast.LENGTH_LONG).show()
                    showInAppFolderBrowser()
                }
            },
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
