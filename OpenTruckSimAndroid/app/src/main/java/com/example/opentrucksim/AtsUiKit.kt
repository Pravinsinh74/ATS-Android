package com.example.opentrucksim

import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Typeface
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.Button
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.SeekBar
import android.widget.Switch
import android.widget.TextView
import java.io.File
import kotlin.math.cos
import kotlin.math.roundToInt
import kotlin.math.sin

/**
 * Single unified ATS 1.32 UI styling & screen builder used by MainMenuActivity, WorldActivity,
 * and SettingsDialog. Uses flat dark translucent SCS panels (#D914171A / #E61B1F24), subtle
 * 1dp steel-grey borders (#40FFFFFF), sharp 2-3dp corners, and SCS orange-gold (#E5A01D)
 * strictly for active tabs, selected rows, primary actions, and key numeric values.
 */
object AtsUiKit {
    val COLOR_ACCENT = Color.parseColor("#E5A01D")
    val COLOR_TEXT = Color.parseColor("#F0F2F5")
    val COLOR_MUTED = Color.parseColor("#9DA5B1")
    val COLOR_DARK_TEXT = Color.parseColor("#0E1012")
    val COLOR_DIVIDER = Color.parseColor("#33FFFFFF")
    val COLOR_CARD = Color.parseColor("#CC1B1F24")
    val COLOR_CARD_DARK = Color.parseColor("#CC14171A")
    const val DEFAULT_GAME_DIR = "/storage/emulated/0/PSP/Games/American Truck Simulator Oregon"

    fun dp(ctx: Context, v: Int): Int = (v * ctx.resources.displayMetrics.density).roundToInt()

    data class WorldMapBackground(
        val bitmap: Bitmap,
        val centerX: Float,
        val centerZ: Float,
        val halfSize: Float,
    )

    fun hasAllFilesAccess(): Boolean {
        return if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.R) {
            android.os.Environment.isExternalStorageManager()
        } else {
            true
        }
    }

    fun requestAllFilesAccess(ctx: Context) {
        if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.R) {
            val intent = try {
                android.content.Intent(
                    android.provider.Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION,
                    android.net.Uri.parse("package:${ctx.packageName}")
                )
            } catch (_: Exception) {
                android.content.Intent(android.provider.Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION)
            }
            try {
                ctx.startActivity(intent)
            } catch (_: Exception) {
                try {
                    ctx.startActivity(android.content.Intent(android.provider.Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION))
                } catch (_: Exception) {
                }
            }
        }
    }

    private fun dirHasBaseScs(dir: File): Boolean =
        dir.isDirectory && File(dir, "base.scs").isFile

    private fun findBaseScsNested(dir: File, maxDepth: Int): File? {
        if (!dir.isDirectory) return null
        if (dirHasBaseScs(dir)) return dir
        if (maxDepth <= 0) return null
        val children = dir.listFiles()?.filter { it.isDirectory }?.sortedBy { it.name.lowercase() } ?: return null
        for (c in children) {
            if (dirHasBaseScs(c)) return c
        }
        if (maxDepth >= 2) {
            for (c in children) {
                val found = findBaseScsNested(c, maxDepth - 1)
                if (found != null) return found
            }
        }
        return null
    }

    /** Checks the default ATS Oregon path first, then scans `/storage/emulated/0/` 2 levels deep for `base.scs`. */
    fun autoFindBaseScsDir(extraHint: String? = null): String? {
        val candidates = listOfNotNull(
            extraHint?.trim()?.takeIf { it.isNotEmpty() },
            DEFAULT_GAME_DIR,
            "/storage/emulated/0/PSP/Games/American Truck Simulator",
            "/storage/emulated/0/ATS",
            "/storage/emulated/0/Games",
            "/storage/emulated/0/Download",
            "/storage/emulated/0/PSP/Games",
            "/storage/emulated/0",
        )
        for (c in candidates) {
            val found = findBaseScsNested(File(c), 2)
            if (found != null) return found.absolutePath
        }
        return null
    }

    fun showStorageAccessModal(ctx: Context, onDismiss: (() -> Unit)? = null) {
        val dlg = android.app.Dialog(ctx)
        dlg.requestWindowFeature(android.view.Window.FEATURE_NO_TITLE)
        val root = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundResource(R.drawable.ats_panel_bg)
            layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT)
        }
        root.addView(LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setBackgroundColor(Color.parseColor("#E61B1F24"))
            setPadding(dp(ctx, 16), dp(ctx, 12), dp(ctx, 16), dp(ctx, 12))
            addView(TextView(ctx).apply {
                text = "STORAGE ACCESS REQUIRED"
                setTextColor(COLOR_ACCENT)
                textSize = 14f
                typeface = Typeface.create("sans-serif-medium", Typeface.BOLD)
            })
        })
        root.addView(makeDivider(ctx))
        root.addView(TextView(ctx).apply {
            text = "Open ATS needs All Files Access to locate and load your American Truck Simulator 1.32 archives (base.scs, def.scs, DLCs) from storage.\n\nDefault path:\n$DEFAULT_GAME_DIR"
            setTextColor(COLOR_TEXT)
            textSize = 12.5f
            setPadding(dp(ctx, 16), dp(ctx, 14), dp(ctx, 16), dp(ctx, 10))
        })
        root.addView(makeDivider(ctx))
        root.addView(makeActionBar(
            ctx,
            secondaryText = "LATER",
            onSecondary = {
                dlg.dismiss()
                onDismiss?.invoke()
            },
            primaryText = "GRANT STORAGE ACCESS",
            onPrimary = {
                dlg.dismiss()
                requestAllFilesAccess(ctx)
            },
        ))
        dlg.setContentView(root)
        dlg.window?.setBackgroundDrawable(android.graphics.drawable.ColorDrawable(Color.TRANSPARENT))
        dlg.window?.setLayout((ctx.resources.displayMetrics.widthPixels * 0.86).toInt(), WRAP_CONTENT)
        dlg.setCancelable(true)
        dlg.setOnCancelListener { onDismiss?.invoke() }
        dlg.show()
    }

    fun showGameDirModal(ctx: Context, prefs: GamePrefs, onSaved: (String) -> Unit) {
        val dlg = android.app.Dialog(ctx)
        dlg.requestWindowFeature(android.view.Window.FEATURE_NO_TITLE)
        val root = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundResource(R.drawable.ats_panel_bg)
            layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT)
        }
        root.addView(LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setBackgroundColor(Color.parseColor("#E61B1F24"))
            setPadding(dp(ctx, 16), dp(ctx, 12), dp(ctx, 16), dp(ctx, 12))
            addView(TextView(ctx).apply {
                text = "GAME ARCHIVE DIRECTORY"
                setTextColor(COLOR_ACCENT)
                textSize = 14f
                typeface = Typeface.create("sans-serif-medium", Typeface.BOLD)
            })
        })
        root.addView(makeDivider(ctx))
        val body = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(ctx, 16), dp(ctx, 12), dp(ctx, 16), dp(ctx, 8))
        }
        val statusTv = TextView(ctx).apply {
            text = if (hasAllFilesAccess()) {
                "Enter the folder containing base.scs (or tap AUTO-FIND)."
            } else {
                "All Files Access is not granted yet. Grant access first, then tap AUTO-FIND."
            }
            setTextColor(COLOR_MUTED)
            textSize = 11.5f
            setPadding(0, 0, 0, dp(ctx, 8))
        }
        val input = android.widget.EditText(ctx).apply {
            setText(prefs.gameDir.ifBlank { DEFAULT_GAME_DIR })
            setTextColor(COLOR_TEXT)
            setHintTextColor(COLOR_MUTED)
            textSize = 12f
            isSingleLine = true
            setBackgroundResource(R.drawable.ats_row_bg)
            setPadding(dp(ctx, 10), dp(ctx, 8), dp(ctx, 10), dp(ctx, 8))
        }
        body.addView(statusTv)
        body.addView(input)
        root.addView(body)
        root.addView(makeDivider(ctx))
        val actions = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.END or Gravity.CENTER_VERTICAL
            setPadding(dp(ctx, 12), dp(ctx, 10), dp(ctx, 12), dp(ctx, 10))
            addView(Button(ctx).apply {
                text = "CANCEL"
                setTextColor(COLOR_TEXT)
                textSize = 11f
                setBackgroundResource(R.drawable.ats_btn_glass)
                setPadding(dp(ctx, 14), 0, dp(ctx, 14), 0)
                layoutParams = LinearLayout.LayoutParams(WRAP_CONTENT, dp(ctx, 34)).apply { marginEnd = dp(ctx, 6) }
                setOnClickListener { dlg.dismiss() }
            })
            addView(Button(ctx).apply {
                text = "AUTO-FIND"
                setTextColor(COLOR_TEXT)
                textSize = 11f
                setBackgroundResource(R.drawable.ats_btn_glass)
                setPadding(dp(ctx, 14), 0, dp(ctx, 14), 0)
                layoutParams = LinearLayout.LayoutParams(WRAP_CONTENT, dp(ctx, 34)).apply { marginEnd = dp(ctx, 6) }
                setOnClickListener {
                    if (!hasAllFilesAccess()) {
                        requestAllFilesAccess(ctx)
                        return@setOnClickListener
                    }
                    val found = autoFindBaseScsDir(input.text.toString())
                    if (found != null) {
                        input.setText(found)
                        statusTv.text = "Found base.scs in:\n$found"
                        statusTv.setTextColor(COLOR_ACCENT)
                    } else {
                        statusTv.text = "No base.scs found under /storage/emulated/0 (2 levels deep)."
                        statusTv.setTextColor(Color.parseColor("#FF7B72"))
                    }
                }
            })
            addView(Button(ctx).apply {
                text = "SET PATH"
                setTextColor(COLOR_DARK_TEXT)
                textSize = 11f
                typeface = Typeface.create("sans-serif-medium", Typeface.BOLD)
                setBackgroundResource(R.drawable.ats_btn_amber)
                setPadding(dp(ctx, 18), 0, dp(ctx, 18), 0)
                layoutParams = LinearLayout.LayoutParams(WRAP_CONTENT, dp(ctx, 34))
                setOnClickListener {
                    val raw = input.text.toString().trim()
                    if (raw.isEmpty()) return@setOnClickListener
                    val resolved = findBaseScsNested(File(raw), 2)?.absolutePath ?: raw
                    prefs.gameDir = resolved
                    dlg.dismiss()
                    onSaved(resolved)
                }
            })
        }
        root.addView(actions)
        dlg.setContentView(root)
        dlg.window?.setBackgroundDrawable(android.graphics.drawable.ColorDrawable(Color.TRANSPARENT))
        dlg.window?.setLayout((ctx.resources.displayMetrics.widthPixels * 0.90).toInt(), WRAP_CONTENT)
        dlg.show()
    }

    fun cropFirstFrame(bmp: Bitmap): Bitmap {
        val w = bmp.width
        val h = bmp.height
        return if (h > 0 && w >= (h * 3) / 2) Bitmap.createBitmap(bmp, 0, 0, h, h) else bmp
    }

    fun loadUiIcon(ctx: Context, fileName: String): Bitmap? {
        val f = File(File(ctx.filesDir, "ats_ui"), fileName)
        if (!f.exists()) return null
        return BitmapFactory.decodeFile(f.absolutePath)?.let { cropFirstFrame(it) }
    }

    fun makeActionBar(
        ctx: Context,
        secondaryText: String? = null,
        onSecondary: (() -> Unit)? = null,
        primaryText: String,
        onPrimary: () -> Unit,
    ): LinearLayout {
        return LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.END or Gravity.CENTER_VERTICAL
            setPadding(dp(ctx, 12), dp(ctx, 10), dp(ctx, 12), dp(ctx, 6))
            layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT)
            if (!secondaryText.isNullOrBlank() && onSecondary != null) {
                addView(Button(ctx).apply {
                    text = secondaryText
                    setTextColor(COLOR_TEXT)
                    textSize = 11f
                    typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
                    setBackgroundResource(R.drawable.ats_btn_glass)
                    setPadding(dp(ctx, 18), 0, dp(ctx, 18), 0)
                    layoutParams = LinearLayout.LayoutParams(WRAP_CONTENT, dp(ctx, 34)).apply {
                        marginEnd = dp(ctx, 8)
                    }
                    setOnClickListener { onSecondary() }
                })
            }
            addView(Button(ctx).apply {
                text = primaryText
                setTextColor(COLOR_DARK_TEXT)
                textSize = 11f
                typeface = Typeface.create("sans-serif-medium", Typeface.BOLD)
                setBackgroundResource(R.drawable.ats_btn_amber)
                setPadding(dp(ctx, 22), 0, dp(ctx, 22), 0)
                layoutParams = LinearLayout.LayoutParams(WRAP_CONTENT, dp(ctx, 34))
                setOnClickListener { onPrimary() }
            })
        }
    }

    fun makeDivider(ctx: Context): View = View(ctx).apply {
        setBackgroundColor(COLOR_DIVIDER)
        layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, dp(ctx, 1))
    }

    fun makeScsRow(ctx: Context, title: String, subtitle: String? = null, value: String? = null, selected: Boolean = false, iconName: String? = null, onClick: (() -> Unit)? = null): LinearLayout {
        return LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setBackgroundResource(R.drawable.ats_row_bg)
            isSelected = selected
            setPadding(dp(ctx, 12), dp(ctx, 10), dp(ctx, 12), dp(ctx, 10))
            layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply {
                bottomMargin = dp(ctx, 6)
            }
            if (onClick != null) {
                isClickable = true
                isFocusable = true
                setOnClickListener { onClick() }
            }
            if (iconName != null) {
                loadUiIcon(ctx, iconName)?.let { bmp ->
                    addView(ImageView(ctx).apply {
                        setImageBitmap(bmp)
                        scaleType = ImageView.ScaleType.FIT_CENTER
                        layoutParams = LinearLayout.LayoutParams(dp(ctx, 28), dp(ctx, 28)).apply {
                            marginEnd = dp(ctx, 10)
                        }
                    })
                }
            }
            val left = LinearLayout(ctx).apply {
                orientation = LinearLayout.VERTICAL
                layoutParams = LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f)
            }
            left.addView(TextView(ctx).apply {
                text = title
                setTextColor(if (selected) COLOR_ACCENT else COLOR_TEXT)
                textSize = 13f
                typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
            })
            if (!subtitle.isNullOrBlank()) {
                left.addView(TextView(ctx).apply {
                    text = subtitle
                    setTextColor(COLOR_MUTED)
                    textSize = 11f
                    typeface = Typeface.create("sans-serif", Typeface.NORMAL)
                })
            }
            addView(left)
            if (!value.isNullOrBlank()) {
                addView(TextView(ctx).apply {
                    text = value
                    setTextColor(COLOR_ACCENT)
                    textSize = 12f
                    typeface = Typeface.create("sans-serif-medium", Typeface.BOLD)
                    setPadding(dp(ctx, 8), 0, 0, 0)
                })
            }
        }
    }

    data class CityPoint(val name: String, val x: Float, val z: Float, val hasCoords: Boolean = true)

    fun parseCityPoints(raw: String): List<CityPoint> {
        return raw.lines().mapNotNull { line ->
            val p = line.split("|")
            val name = p.firstOrNull()?.trim().orEmpty()
            if (name.isEmpty()) return@mapNotNull null
            if (p.size >= 4) {
                val x = p[1].toFloatOrNull()
                val z = p[3].toFloatOrNull()
                if (x != null && z != null) {
                    return@mapNotNull CityPoint(name, x, z, true)
                }
            }
            CityPoint(name, 0f, 0f, false)
        }
    }

    private fun setFooter(footer: LinearLayout?, view: View?) {
        if (footer == null) return
        footer.removeAllViews()
        if (view != null) {
            footer.addView(makeDivider(footer.context))
            footer.addView(view)
            footer.visibility = View.VISIBLE
        } else {
            footer.visibility = View.GONE
        }
    }

    // --- Authentic PC ATS 1.32 Options Hub (6 icon tiles) + scrollable sub-pages ---
    fun buildOptionsPanel(
        ctx: Context,
        container: LinearLayout,
        prefs: GamePrefs,
        onApply: () -> Unit,
        onClose: () -> Unit,
        footer: LinearLayout? = null,
        onCopyReport: (() -> Unit)? = null,
        onOpenDiagnostics: (() -> Unit)? = null,
        onMissingTexturePaths: (() -> String)? = null,
        onAudioChanged: (() -> Unit)? = null,
        onGameDirChanged: ((String) -> Unit)? = null,
        onTitleChanged: ((String) -> Unit)? = null,
    ) {
        val cats = listOf(
            Triple("Graphics", "ico_dock_opts.png", "Preset, resolution, draw distance, FPS, Debug HUD"),
            Triple("Audio", "ico_radio.png", "Master mute, engine & ambient volume, radio"),
            Triple("Gameplay", "ico_job_market.png", "AI traffic density, home garage, active rig"),
            Triple("Controls", "ico_cabin.png", "Steering sensitivity, camera FOV, seat tuning"),
            Triple("Keys & Buttons", "ico_progress.png", "Touch steering, pedals, D/N/R & aux controls"),
            Triple("Diagnostics", "ico_diag.png", "Archive folder, format report & fixture tools"),
        )

        fun addSegmentedRow(parent: LinearLayout, label: String, options: List<String>, curIdx: Int, onPick: (Int) -> Unit) {
            val row = LinearLayout(ctx).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                setBackgroundColor(COLOR_CARD)
                setPadding(dp(ctx, 12), dp(ctx, 8), dp(ctx, 12), dp(ctx, 8))
                layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(ctx, 5) }
            }
            row.addView(TextView(ctx).apply {
                text = label
                setTextColor(COLOR_TEXT)
                textSize = 12f
                layoutParams = LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f)
            })
            val seg = LinearLayout(ctx).apply { orientation = LinearLayout.HORIZONTAL }
            val btns = mutableListOf<TextView>()
            options.forEachIndexed { idx, opt ->
                val tv = TextView(ctx).apply {
                    text = opt
                    textSize = 10.5f
                    gravity = Gravity.CENTER
                    typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
                    setPadding(dp(ctx, 10), dp(ctx, 5), dp(ctx, 10), dp(ctx, 5))
                    setTextColor(if (idx == curIdx) COLOR_DARK_TEXT else COLOR_TEXT)
                    setBackgroundResource(if (idx == curIdx) R.drawable.ats_btn_amber else R.drawable.ats_btn_glass)
                    layoutParams = LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { if (idx > 0) marginStart = dp(ctx, 4) }
                    setOnClickListener {
                        onPick(idx)
                        btns.forEachIndexed { bIdx, b ->
                            b.setTextColor(if (bIdx == idx) COLOR_DARK_TEXT else COLOR_TEXT)
                            b.setBackgroundResource(if (bIdx == idx) R.drawable.ats_btn_amber else R.drawable.ats_btn_glass)
                        }
                    }
                }
                btns.add(tv)
                seg.addView(tv)
            }
            row.addView(seg)
            parent.addView(row)
        }

        fun addSliderRow(parent: LinearLayout, label: String, minV: Int, maxV: Int, cur: Int, fmt: (Int) -> String, onSet: (Int) -> Unit) {
            val row = LinearLayout(ctx).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                setBackgroundColor(COLOR_CARD)
                setPadding(dp(ctx, 12), dp(ctx, 8), dp(ctx, 12), dp(ctx, 8))
                layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(ctx, 5) }
            }
            row.addView(TextView(ctx).apply {
                text = label
                setTextColor(COLOR_TEXT)
                textSize = 12f
                layoutParams = LinearLayout.LayoutParams(0, WRAP_CONTENT, 0.44f)
            })
            val right = LinearLayout(ctx).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                layoutParams = LinearLayout.LayoutParams(0, WRAP_CONTENT, 0.56f)
            }
            val valTv = TextView(ctx).apply {
                text = fmt(cur)
                setTextColor(COLOR_ACCENT)
                textSize = 11.5f
                typeface = Typeface.create("sans-serif-medium", Typeface.BOLD)
                gravity = Gravity.END
                layoutParams = LinearLayout.LayoutParams(dp(ctx, 56), WRAP_CONTENT)
            }
            right.addView(SeekBar(ctx).apply {
                max = maxV - minV
                progress = (cur - minV).coerceIn(0, max)
                progressTintList = ColorStateList.valueOf(COLOR_ACCENT)
                thumbTintList = ColorStateList.valueOf(COLOR_ACCENT)
                layoutParams = LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f)
                setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
                    override fun onProgressChanged(s: SeekBar?, p: Int, fromUser: Boolean) {
                        val v = minV + p
                        valTv.text = fmt(v)
                        onSet(v)
                    }
                    override fun onStartTrackingTouch(s: SeekBar?) {}
                    override fun onStopTrackingTouch(s: SeekBar?) {}
                })
            })
            right.addView(valTv)
            row.addView(right)
            parent.addView(row)
        }

        fun addToggleRow(parent: LinearLayout, label: String, subtitle: String, checked: Boolean, onToggle: (Boolean) -> Unit) {
            val row = LinearLayout(ctx).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                setBackgroundColor(COLOR_CARD)
                setPadding(dp(ctx, 12), dp(ctx, 8), dp(ctx, 12), dp(ctx, 8))
                layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(ctx, 5) }
            }
            val left = LinearLayout(ctx).apply {
                orientation = LinearLayout.VERTICAL
                layoutParams = LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f)
            }
            left.addView(TextView(ctx).apply { text = label; setTextColor(COLOR_TEXT); textSize = 12f })
            left.addView(TextView(ctx).apply { text = subtitle; setTextColor(COLOR_MUTED); textSize = 10f })
            row.addView(left)
            row.addView(Switch(ctx).apply {
                isChecked = checked
                thumbTintList = ColorStateList.valueOf(if (checked) COLOR_ACCENT else COLOR_TEXT)
                trackTintList = ColorStateList.valueOf(Color.parseColor("#4DFFFFFF"))
                setOnCheckedChangeListener { _, isChecked ->
                    thumbTintList = ColorStateList.valueOf(if (isChecked) COLOR_ACCENT else COLOR_TEXT)
                    onToggle(isChecked)
                }
            })
            parent.addView(row)
        }

        lateinit var showHub: () -> Unit

        fun showCategory(idx: Int) {
            container.removeAllViews()
            onTitleChanged?.invoke("OPTIONS  •  ${cats[idx].first.uppercase()}")
            val resOpts = listOf(75, 85, 100)
            val secOpts = listOf(1, 2, 4, 6)
            val fpsOpts = listOf(30, 45, 60)
            val aiOpts = listOf(0, 4, 6, 10)
            when (idx) {
                0 -> { // Graphics
                    addSegmentedRow(container, "Graphics Preset", listOf("Low", "Medium", "High", "Ultra"), prefs.preset.coerceIn(0, 3)) { prefs.preset = it }
                    addSegmentedRow(container, "Resolution Scale", resOpts.map { "$it%" }, resOpts.indexOfFirst { it >= prefs.resScale }.coerceAtLeast(0)) { prefs.resScale = resOpts[it] }
                    addSegmentedRow(container, "Draw Distance", secOpts.map { "$it sec" }, secOpts.indexOfFirst { it >= prefs.sectorLimit }.coerceAtLeast(0)) { prefs.sectorLimit = secOpts[it] }
                    addSegmentedRow(container, "FPS Target", fpsOpts.map { "$it" }, fpsOpts.indexOfFirst { it >= prefs.fpsTarget }.coerceAtLeast(0)) { prefs.fpsTarget = fpsOpts[it] }
                }
                1 -> { // Audio
                    addToggleRow(container, "Mute Master Audio", "Disable menu music and gapless engine loop", prefs.audioMuted) {
                        prefs.audioMuted = it
                        onAudioChanged?.invoke()
                    }
                    addSliderRow(container, "Engine / Master Volume", 0, 100, (prefs.engineVolume * 100).roundToInt(), { "$it%" }) {
                        prefs.engineVolume = it / 100f
                        onAudioChanged?.invoke()
                    }
                    addSliderRow(container, "Ambient / Music Volume", 0, 100, (prefs.ambientVolume * 100).roundToInt(), { "$it%" }) {
                        prefs.ambientVolume = it / 100f
                        onAudioChanged?.invoke()
                    }
                }
                2 -> { // Gameplay
                    addSegmentedRow(container, "AI Traffic Density", aiOpts.map { "$it cars" }, aiOpts.indexOfFirst { it >= prefs.aiCount }.coerceAtLeast(0)) { prefs.aiCount = aiOpts[it] }
                    container.addView(makeScsRow(ctx, "Home Garage", "Primary hub city for trucks & relocation", prefs.homeGarage.replace('_', ' ').uppercase()))
                    container.addView(makeScsRow(ctx, "Active Start City", "Used when launching Free Roam or Quick Jobs", prefs.selectedCity.ifBlank { "nogales" }.replace('_', ' ').uppercase()))
                    container.addView(makeScsRow(ctx, "Active Truck", "Selected rig in world and showcase", prefs.selectedTruck.replace('_', ' ').uppercase()))
                }
                3 -> { // Controls
                    addSliderRow(container, "Steering Sensitivity", 40, 180, (prefs.steerSens * 100).roundToInt(), { String.format("%.2fx", it / 100f) }) { prefs.steerSens = it / 100f }
                    addSliderRow(container, "Camera FOV", 50, 85, prefs.fovDeg.roundToInt(), { "$it°" }) { prefs.fovDeg = it.toFloat() }
                    addSliderRow(container, "Cab Seat Height", -25, 25, (prefs.cabSeatHeight * 100).roundToInt(), { "${it} cm" }) { prefs.cabSeatHeight = it / 100f }
                    addSliderRow(container, "Cab View Pitch", -12, 12, prefs.cabSeatPitch.roundToInt(), { "$it°" }) { prefs.cabSeatPitch = it.toFloat() }
                }
                4 -> { // Keys & Buttons
                    container.addView(makeScsRow(ctx, "Steering Buttons", "Bottom-left sculpted Left / Right touch controls", "ACTIVE"))
                    container.addView(makeScsRow(ctx, "Throttle / Brake Pedals", "Bottom-right vertical Gas & Brake pedals", "ACTIVE"))
                    container.addView(makeScsRow(ctx, "Transmission Shifter", "Vertical D / N / R selector & Parking Brake (P)", "ACTIVE"))
                    container.addView(makeScsRow(ctx, "Turn Signals & Hazard", "Left (<), Right (>), and Hazard (!) toggles", "ACTIVE"))
                    container.addView(makeScsRow(ctx, "Camera Switch", "Top-right button cycles CHASE / CAB / FREE", "ACTIVE"))
                    container.addView(makeScsRow(ctx, "Route Advisor Toggle", "Top-right ◎ button cycles Full / Compact / Hidden", "ACTIVE"))
                }
                5 -> { // Diagnostics
                    addToggleRow(container, "Show Debug Telemetry HUD", "Show FPS, draw count, tris, and missing textures beside Route Advisor", prefs.debugHud) { prefs.debugHud = it }
                    container.addView(makeScsRow(ctx, "Game Archive Directory", prefs.gameDir.ifBlank { "Not configured — tap to AUTO-FIND or SET PATH" }, "CHANGE") {
                        showGameDirModal(ctx, prefs) { newPath ->
                            onGameDirChanged?.invoke(newPath)
                            showCategory(5)
                        }
                    })
                    container.addView(makeScsRow(ctx, "Active Profile Balance", "Driver: ${prefs.profileName}", "\$${prefs.balanceUsd}"))
                    if (onCopyReport != null) {
                        container.addView(makeScsRow(ctx, "Copy Report", "Copy hardware & ATS 1.32 format inspection summary to clipboard", "COPY") { onCopyReport() })
                    }
                    if (onOpenDiagnostics != null) {
                        container.addView(makeScsRow(ctx, "Inspect & Parse 1.32 Formats", "Open archive browser, fixture exporter & full format log", "OPEN") { onOpenDiagnostics() })
                    }
                    if (onMissingTexturePaths != null) {
                        val paths = onMissingTexturePaths().trim().ifBlank { "No unresolved material paths recorded." }
                        container.addView(makeScsRow(ctx, "Unresolved Material Paths", "Up to 20 unique .mat, .tobj, and .dds paths from the latest world load", "${paths.lineSequence().count()}"))
                        container.addView(TextView(ctx).apply {
                            text = paths
                            setTextColor(COLOR_TEXT)
                            textSize = 10f
                            typeface = Typeface.MONOSPACE
                            setPadding(dp(ctx, 12), dp(ctx, 10), dp(ctx, 12), dp(ctx, 10))
                            setBackgroundColor(COLOR_CARD_DARK)
                        })
                    }
                }
            }
            val bar = makeActionBar(ctx, secondaryText = "BACK", onSecondary = { showHub() }, primaryText = "APPLY", onPrimary = {
                onApply()
                showHub()
            })
            if (footer != null) setFooter(footer, bar) else container.addView(bar)
        }

        showHub = {
            container.removeAllViews()
            onTitleChanged?.invoke("OPTIONS")
            for (r in 0..1) {
                val row = LinearLayout(ctx).apply {
                    orientation = LinearLayout.HORIZONTAL
                    layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(ctx, 8) }
                }
                for (c in 0..2) {
                    val idx = r * 3 + c
                    val (title, icon, sub) = cats[idx]
                    val tile = LinearLayout(ctx).apply {
                        orientation = LinearLayout.VERTICAL
                        gravity = Gravity.CENTER
                        setBackgroundResource(R.drawable.ats_row_bg)
                        setPadding(dp(ctx, 10), dp(ctx, 14), dp(ctx, 10), dp(ctx, 14))
                        layoutParams = LinearLayout.LayoutParams(0, dp(ctx, 108), 1f).apply {
                            if (c > 0) marginStart = dp(ctx, 8)
                        }
                        isClickable = true
                        isFocusable = true
                        setOnClickListener { showCategory(idx) }
                        val bmp = loadUiIcon(ctx, icon)
                        if (bmp != null) {
                            addView(ImageView(ctx).apply {
                                setImageBitmap(bmp)
                                scaleType = ImageView.ScaleType.FIT_CENTER
                                layoutParams = LinearLayout.LayoutParams(dp(ctx, 34), dp(ctx, 34)).apply { bottomMargin = dp(ctx, 6) }
                            })
                        }
                        addView(TextView(ctx).apply {
                            text = title.uppercase()
                            setTextColor(COLOR_ACCENT)
                            textSize = 11.5f
                            typeface = Typeface.create("sans-serif-medium", Typeface.BOLD)
                            gravity = Gravity.CENTER
                        })
                        addView(TextView(ctx).apply {
                            text = sub
                            setTextColor(COLOR_MUTED)
                            textSize = 9.5f
                            gravity = Gravity.CENTER
                            maxLines = 2
                            setPadding(dp(ctx, 2), dp(ctx, 2), dp(ctx, 2), 0)
                        })
                    }
                    row.addView(tile)
                }
                container.addView(row)
            }
            val bar = makeActionBar(ctx, secondaryText = null, onSecondary = null, primaryText = "CLOSE", onPrimary = onClose)
            if (footer != null) setFooter(footer, bar) else container.addView(bar)
        }
        showHub()
    }

    // --- Split-Panel ATS 1.32 Job Market ---
    fun buildJobMarketPanel(
        ctx: Context,
        container: LinearLayout,
        jobs: List<List<String>>,
        includeFreeRoam: Boolean,
        onTakeJob: (Int) -> Unit,
        onBack: () -> Unit,
        footer: LinearLayout? = null,
    ) {
        container.removeAllViews()
        var selectedIdx = if (jobs.isNotEmpty()) 0 else -1

        val split = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, dp(ctx, 230))
        }
        val listWrap = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT)
        }
        val listScroll = ScrollView(ctx).apply {
            layoutParams = LinearLayout.LayoutParams(0, MATCH_PARENT, 0.56f).apply { marginEnd = dp(ctx, 10) }
            addView(listWrap)
        }
        val detail = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(COLOR_CARD_DARK)
            setPadding(dp(ctx, 14), dp(ctx, 12), dp(ctx, 14), dp(ctx, 12))
            layoutParams = LinearLayout.LayoutParams(0, MATCH_PARENT, 0.44f)
        }

        val rowViews = mutableListOf<View>()
        fun renderDetail(idx: Int) {
            selectedIdx = idx
            rowViews.forEachIndexed { rIdx, v -> v.isSelected = (rIdx == idx) }
            detail.removeAllViews()
            if (idx < 0 || idx >= jobs.size) {
                detail.addView(TextView(ctx).apply { text = "FREE ROAM"; setTextColor(COLOR_ACCENT); textSize = 14f; typeface = Typeface.create("sans-serif-medium", Typeface.BOLD) })
                detail.addView(TextView(ctx).apply { text = "Drive freely without an attached trailer."; setTextColor(COLOR_MUTED); textSize = 11.5f; setPadding(0, dp(ctx, 6), 0, 0) })
                return
            }
            val p = jobs[idx]
            val cargo = p[0].replace('_', ' ').replaceFirstChar { it.uppercase() }
            val route = p[1]
            val dist = p[2].toFloatOrNull() ?: 1f
            val payout = p[3].toFloatOrNull() ?: 0f
            val rate = if (dist > 0f) String.format("\$%.2f / mi", payout / dist) else "--"
            detail.addView(TextView(ctx).apply { text = cargo.uppercase(); setTextColor(COLOR_TEXT); textSize = 14f; typeface = Typeface.create("sans-serif-medium", Typeface.BOLD) })
            detail.addView(TextView(ctx).apply { text = route; setTextColor(COLOR_ACCENT); textSize = 12f; setPadding(0, dp(ctx, 3), 0, dp(ctx, 8)) })
            detail.addView(makeDivider(ctx))
            fun kv(k: String, v: String) {
                detail.addView(LinearLayout(ctx).apply {
                    orientation = LinearLayout.HORIZONTAL
                    setPadding(0, dp(ctx, 6), 0, 0)
                    addView(TextView(ctx).apply { text = k; setTextColor(COLOR_MUTED); textSize = 11.5f; layoutParams = LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f) })
                    addView(TextView(ctx).apply { text = v; setTextColor(COLOR_TEXT); textSize = 11.5f; typeface = Typeface.create("sans-serif-medium", Typeface.BOLD) })
                })
            }
            kv("Distance", "${p[2]} mi")
            kv("Payout", "\$${p[3]}")
            kv("Rate", rate)
            kv("Job Type", "Quick Job (Company Truck)")
        }

        jobs.forEachIndexed { idx, p ->
            val cargo = p[0].replace('_', ' ').replaceFirstChar { it.uppercase() }
            val dist = p[2].toFloatOrNull() ?: 1f
            val payout = p[3].toFloatOrNull() ?: 0f
            val sub = "${p[1]}  •  ${p[2]} mi  •  ${if (dist > 0f) String.format("\$%.0f/mi", payout / dist) else ""}"
            val row = makeScsRow(ctx, cargo, sub, "\$${p[3]}", selected = idx == 0, iconName = "ico_job.png") { renderDetail(idx) }
            rowViews.add(row)
            listWrap.addView(row)
        }
        split.addView(listScroll)
        split.addView(detail)
        container.addView(split)
        val bar = makeActionBar(
            ctx,
            secondaryText = if (includeFreeRoam) "FREE ROAM" else "BACK",
            onSecondary = { if (includeFreeRoam) onTakeJob(-1) else onBack() },
            primaryText = "TAKE JOB",
            onPrimary = { onTakeJob(selectedIdx) },
        )
        if (footer != null) setFooter(footer, bar) else container.addView(bar)
        renderDetail(selectedIdx)
    }

    // --- Split-Panel ATS 1.32 Truck Manager (separate from 3D Vehicle Browser) ---
    fun buildTruckManagerPanel(
        ctx: Context,
        container: LinearLayout,
        trucks: List<Pair<String, String>>,
        selectedTruckId: String,
        garageCity: String,
        onSelectTruck: (String) -> Unit,
        onBack: () -> Unit,
        footer: LinearLayout? = null,
        onRelocate: ((String) -> Unit)? = null,
        onOpenShowroom: ((String) -> Unit)? = null,
    ) {
        container.removeAllViews()
        var currentId = selectedTruckId
        val split = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, dp(ctx, 220))
        }
        val listWrap = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT)
        }
        val listScroll = ScrollView(ctx).apply {
            layoutParams = LinearLayout.LayoutParams(0, MATCH_PARENT, 0.54f).apply { marginEnd = dp(ctx, 10) }
            addView(listWrap)
        }
        val detail = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(COLOR_CARD_DARK)
            setPadding(dp(ctx, 14), dp(ctx, 12), dp(ctx, 14), dp(ctx, 12))
            layoutParams = LinearLayout.LayoutParams(0, MATCH_PARENT, 0.46f)
        }
        val detailContent = LinearLayout(ctx).apply { orientation = LinearLayout.VERTICAL }
        val detailScroll = ScrollView(ctx).apply {
            isFillViewport = true
            layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f)
            addView(detailContent)
        }
        detail.addView(detailScroll)
        if (onOpenShowroom != null) {
            detail.addView(Button(ctx).apply {
                text = "INSPECT IN 3D"
                setTextColor(COLOR_TEXT)
                textSize = 10f
                setBackgroundResource(R.drawable.ats_btn_glass)
                layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, dp(ctx, 30)).apply { topMargin = dp(ctx, 8) }
                setOnClickListener { onOpenShowroom(currentId) }
            })
        }

        val rows = mutableListOf<Pair<String, View>>()
        fun renderDetail(id: String, name: String) {
            currentId = id
            rows.forEach { (rid, v) -> v.isSelected = (rid == id) }
            detailContent.removeAllViews()
            loadUiIcon(ctx, "ico_truck.png")?.let { bmp ->
                detailContent.addView(ImageView(ctx).apply {
                    setImageBitmap(bmp)
                    scaleType = ImageView.ScaleType.FIT_CENTER
                    layoutParams = LinearLayout.LayoutParams(dp(ctx, 52), dp(ctx, 36)).apply { bottomMargin = dp(ctx, 6) }
                })
            }
            detailContent.addView(TextView(ctx).apply { text = name.uppercase(); setTextColor(COLOR_TEXT); textSize = 14f; typeface = Typeface.create("sans-serif-medium", Typeface.BOLD) })
            detailContent.addView(TextView(ctx).apply { text = if (id == selectedTruckId) "ACTIVE RIG" else "OWNED — PARKED IN GARAGE"; setTextColor(COLOR_ACCENT); textSize = 10.5f; setPadding(0, dp(ctx, 2), 0, dp(ctx, 8)) })
            detailContent.addView(makeDivider(ctx))
            for ((k, v) in listOf(
                "Chassis" to "6x4 Long Sleeper",
                "Engine" to "455–600 HP Diesel",
                "Home Garage" to garageCity.ifBlank { "nogales" }.replace('_', ' ').replaceFirstChar { it.uppercase() },
                "Status" to if (id == selectedTruckId) "Assigned" else "Ready to Drive",
            )) {
                detailContent.addView(LinearLayout(ctx).apply {
                    orientation = LinearLayout.HORIZONTAL
                    setPadding(0, dp(ctx, 5), 0, 0)
                    addView(TextView(ctx).apply { text = k; setTextColor(COLOR_MUTED); textSize = 11.5f; layoutParams = LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f) })
                    addView(TextView(ctx).apply { text = v; setTextColor(COLOR_TEXT); textSize = 11.5f; typeface = Typeface.create("sans-serif-medium", Typeface.BOLD) })
                })
            }
        }

        for ((id, name) in trucks) {
            val row = makeScsRow(
                ctx,
                name,
                if (id == selectedTruckId) "Active truck" else "Tap to manage",
                if (id == selectedTruckId) "ACTIVE" else null,
                selected = id == selectedTruckId,
                iconName = "ico_truckmgr.png",
            ) { renderDetail(id, name) }
            rows.add(id to row)
            listWrap.addView(row)
        }
        split.addView(listScroll)
        split.addView(detail)
        container.addView(split)
        val bar = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.END or Gravity.CENTER_VERTICAL
            setPadding(dp(ctx, 12), dp(ctx, 8), dp(ctx, 12), dp(ctx, 8))
            layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT)
            addView(Button(ctx).apply {
                text = "BACK"
                setTextColor(COLOR_TEXT)
                textSize = 11f
                setBackgroundResource(R.drawable.ats_btn_glass)
                setPadding(dp(ctx, 14), 0, dp(ctx, 14), 0)
                layoutParams = LinearLayout.LayoutParams(WRAP_CONTENT, dp(ctx, 34)).apply { marginEnd = dp(ctx, 6) }
                setOnClickListener { onBack() }
            })
            if (onRelocate != null) {
                addView(Button(ctx).apply {
                    text = "RELOCATE"
                    setTextColor(COLOR_TEXT)
                    textSize = 11f
                    setBackgroundResource(R.drawable.ats_btn_glass)
                    setPadding(dp(ctx, 14), 0, dp(ctx, 14), 0)
                    layoutParams = LinearLayout.LayoutParams(WRAP_CONTENT, dp(ctx, 34)).apply { marginEnd = dp(ctx, 6) }
                    setOnClickListener { onRelocate(currentId) }
                })
            }
            addView(Button(ctx).apply {
                text = "DRIVE THIS TRUCK"
                setTextColor(COLOR_DARK_TEXT)
                textSize = 11f
                typeface = Typeface.create("sans-serif-medium", Typeface.BOLD)
                setBackgroundResource(R.drawable.ats_btn_amber)
                setPadding(dp(ctx, 18), 0, dp(ctx, 18), 0)
                layoutParams = LinearLayout.LayoutParams(WRAP_CONTENT, dp(ctx, 34))
                setOnClickListener { onSelectTruck(currentId) }
            })
        }
        if (footer != null) setFooter(footer, bar) else container.addView(bar)
        val first = trucks.firstOrNull { it.first == selectedTruckId } ?: trucks.firstOrNull()
        if (first != null) renderDetail(first.first, first.second)
    }

    @Volatile private var cachedMapDir: String? = null
    @Volatile private var cachedMapBg: WorldMapBackground? = null

    fun loadCachedWorldMapBackground(dir: String, rawLoader: (String) -> ByteArray?): WorldMapBackground? {
        if (cachedMapDir == dir && cachedMapBg != null) return cachedMapBg
        val raw = rawLoader(dir) ?: return null
        if (raw.size < 20) return null
        val header = java.nio.ByteBuffer.wrap(raw, 0, 20).order(java.nio.ByteOrder.LITTLE_ENDIAN)
        val width = header.int
        val height = header.int
        val centerX = header.float
        val centerZ = header.float
        val halfSize = header.float
        val pixels = width.toLong() * height.toLong()
        if (width <= 0 || height <= 0 || pixels > 4_000_000L || raw.size.toLong() != 20L + pixels * 4L || halfSize <= 0f) {
            return null
        }
        val colors = IntArray(pixels.toInt())
        var offset = 20
        for (i in colors.indices) {
            colors[i] = Color.argb(
                raw[offset + 3].toInt() and 0xff,
                raw[offset].toInt() and 0xff,
                raw[offset + 1].toInt() and 0xff,
                raw[offset + 2].toInt() and 0xff,
            )
            offset += 4
        }
        val bitmap = Bitmap.createBitmap(colors, width, height, Bitmap.Config.ARGB_8888)
        val bg = WorldMapBackground(bitmap, centerX, centerZ, halfSize)
        cachedMapDir = dir
        cachedMapBg = bg
        return bg
    }

    // --- Real-Coordinate ATS 1.32 World Map (West-East / North-South X,Z + smooth highway curves) ---
    fun buildWorldMapPanel(
        ctx: Context,
        container: LinearLayout,
        cities: List<String>,
        selectedCity: String,
        onFastTravel: (String) -> Unit,
        onBack: () -> Unit,
        footer: LinearLayout? = null,
        cityPoints: List<CityPoint>? = null,
        mapBackground: WorldMapBackground? = null,
    ) {
        container.removeAllViews()
        val ptsInput: List<CityPoint> = cityPoints?.takeIf { it.isNotEmpty() }
            ?: cities.mapIndexed { i, n -> CityPoint(n, (i % 6) * 10000f, (i / 6) * 10000f, false) }
        var pickedCity = selectedCity.ifBlank { ptsInput.firstOrNull()?.name ?: "nogales" }

        val hasReal = ptsInput.any { it.hasCoords }
        val minX = ptsInput.minOfOrNull { it.x } ?: 0f
        val maxX = ptsInput.maxOfOrNull { it.x } ?: 1f
        val minZ = ptsInput.minOfOrNull { it.z } ?: 0f
        val maxZ = ptsInput.maxOfOrNull { it.z } ?: 1f
        val spanX = (maxX - minX).coerceAtLeast(1f)
        val spanZ = (maxZ - minZ).coerceAtLeast(1f)
        val fitSpanX = (spanX * 1.12f).coerceAtLeast(1f)
        val fitSpanZ = (spanZ * 1.12f).coerceAtLeast(1f)
        var zoom = 1.0f
        val fallbackCenterX = (minX + maxX) * 0.5f
        val fallbackCenterZ = (minZ + maxZ) * 0.5f
        var focusX = fallbackCenterX
        var focusZ = fallbackCenterZ
        var lastTouchX = 0f
        var lastTouchY = 0f

        fun cityKey(name: String): String = name.lowercase().filter { it.isLetterOrDigit() }
        val cityByKey = ptsInput.filter { it.hasCoords }.associateBy { cityKey(it.name) }
        fun routeCities(vararg names: String): List<CityPoint> =
            names.mapNotNull { name -> cityByKey[cityKey(name)] }
        val corridors = listOf(
            "I-5" to routeCities("portland", "salem", "eugene", "medford", "redding", "sacramento", "stockton", "fresno", "bakersfield", "los_angeles"),
            "I-10" to routeCities("los_angeles", "phoenix", "tucson", "las_cruces"),
            "I-15" to routeCities("barstow", "las_vegas"),
            "I-40" to routeCities("barstow", "kingman", "flagstaff", "gallup", "albuquerque", "tucumcari"),
            "I-80" to routeCities("san_francisc", "sacramento", "reno", "winnemucca", "elko"),
            "I-84" to routeCities("portland", "pendleton", "ontario"),
            "US-101" to routeCities("los_angeles", "santa_maria", "san_francisc", "eureka", "newport"),
            "US-93" to routeCities("las_vegas", "kingman", "phoenix"),
            "I-19" to routeCities("nogales", "tucson"),
        ).filter { it.second.size >= 2 }

        val mapCanvas = object : View(ctx) {
            private val bg = Paint().apply { color = Color.parseColor("#464438") }
            private val grid = Paint().apply { color = Color.parseColor("#2A6E6B58"); strokeWidth = 1.2f }
            private val hwyBorder = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; color = Color.parseColor("#22211C"); strokeWidth = 6.5f; strokeCap = Paint.Cap.ROUND; strokeJoin = Paint.Join.ROUND }
            private val hwy = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; color = Color.parseColor("#EEB834"); strokeWidth = 3.2f; strokeCap = Paint.Cap.ROUND; strokeJoin = Paint.Join.ROUND }
            private val routeLabel = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = COLOR_ACCENT; textSize = 11f; isFakeBoldText = true; setShadowLayer(2f, 0f, 1f, Color.BLACK) }
            private val route = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; color = Color.parseColor("#E42A22"); strokeWidth = 4.2f; strokeCap = Paint.Cap.ROUND; strokeJoin = Paint.Join.ROUND }
            private val pin = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.parseColor("#F0F2F5") }
            private val pinCur = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.parseColor("#5BC0EB") }
            private val pinSel = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = COLOR_ACCENT }
            private val txt = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.parseColor("#F0F2F5"); textSize = 12.5f; typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL); setShadowLayer(2f, 0f, 1f, Color.BLACK) }
            private val txtSel = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = COLOR_ACCENT; textSize = 15f; isFakeBoldText = true; setShadowLayer(2f, 0f, 1f, Color.BLACK) }
            private val compassPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.parseColor("#B0FFFFFF"); textSize = 13f; isFakeBoldText = true }

            override fun onDraw(c: Canvas) {
                val w = width.toFloat()
                val h = height.toFloat()
                c.drawRect(0f, 0f, w, h, bg)
                val padX = 28f
                val padY = 18f
                val availW = (w - padX * 2f).coerceAtLeast(10f)
                val availH = (h - padY * 2f).coerceAtLeast(10f)
                val baseScale = minOf(availW / fitSpanX, availH / fitSpanZ) * zoom
                val cx = w * 0.5f
                val cy = h * 0.5f
                fun screenX(x: Float) = cx + (x - focusX) * baseScale
                fun screenY(z: Float) = cy + (z - focusZ) * baseScale

                mapBackground?.let { map ->
                    val half = map.halfSize
                    val rect = RectF(
                        screenX(map.centerX - half),
                        screenY(map.centerZ - half),
                        screenX(map.centerX + half),
                        screenY(map.centerZ + half),
                    )
                    c.drawBitmap(map.bitmap, null, rect, Paint(Paint.FILTER_BITMAP_FLAG))
                } ?: run {
                    val step = 52f * zoom
                    var gx = 0f
                    while (gx < w) { c.drawLine(gx, 0f, gx, h, grid); gx += step }
                    var gy = 0f
                    while (gy < h) { c.drawLine(0f, gy, w, gy, grid); gy += step }
                }

                val screenPts = ptsInput.map { cp ->
                    val px = screenX(cp.x)
                    val py = screenY(cp.z)
                    Triple(cp.name, px, py)
                }

                // Draw smooth quadratic-curved highway corridors (keep subtle when real ATS map bitmap is loaded).
                hwyBorder.alpha = if (mapBackground != null) 115 else 255
                hwy.alpha = if (mapBackground != null) 155 else 255
                for ((name, citiesOnRoute) in corridors) {
                    val path = Path()
                    val pts = citiesOnRoute.map { screenX(it.x) to screenY(it.z) }
                    path.moveTo(pts[0].first, pts[0].second)
                    if (pts.size == 2) {
                        path.lineTo(pts[1].first, pts[1].second)
                    } else {
                        for (i in 1 until pts.size - 1) {
                            val mx = (pts[i].first + pts[i + 1].first) * 0.5f
                            val my = (pts[i].second + pts[i + 1].second) * 0.5f
                            path.quadTo(pts[i].first, pts[i].second, mx, my)
                        }
                        path.lineTo(pts.last().first, pts.last().second)
                    }
                    c.drawPath(path, hwyBorder)
                    c.drawPath(path, hwy)
                    if (zoom >= 1.15f) {
                        val middle = citiesOnRoute[citiesOnRoute.size / 2]
                        c.drawText(name, screenX(middle.x) + 4f, screenY(middle.z) - 4f, routeLabel)
                    }
                }

                val curPt = screenPts.firstOrNull { it.first == selectedCity }
                val destPt = screenPts.firstOrNull { it.first == pickedCity }
                if (curPt != null && destPt != null && curPt.first != destPt.first) {
                    c.drawLine(curPt.second, curPt.third, destPt.second, destPt.third, route)
                }

                // Draw city pins and zoom-aware non-overlapping labels (prioritize selected & current)
                val drawnLabels = mutableListOf<android.graphics.RectF>()
                val majorHubs = setOf("portland", "sacramento", "san_francisc", "los_angeles", "las_vegas", "phoenix", "tucson", "nogales", "albuquerque", "reno", "flagstaff", "medford", "elko")
                val minGapX = if (zoom < 1.35f) 18f else if (zoom < 2.0f) 10f else 4f
                val minGapY = if (zoom < 1.35f) 6f else 3f
                val order = screenPts.indices.sortedByDescending {
                    val n = screenPts[it].first
                    when {
                        n == pickedCity -> 3
                        n == selectedCity -> 2
                        cityKey(n) in majorHubs -> 1
                        else -> 0
                    }
                }
                for (idx in order) {
                    val (name, px, py) = screenPts[idx]
                    val isSel = name == pickedCity
                    val isCur = name == selectedCity
                    val isHub = cityKey(name) in majorHubs
                    c.drawCircle(px, py, if (isSel) 7f else if (isCur) 5.5f else if (isHub) 4.2f else 3.2f, if (isSel) pinSel else if (isCur) pinCur else pin)
                    if (!isSel && !isCur && !isHub && zoom < 1.25f) continue
                    val nice = name.replace('_', ' ').split(' ').joinToString(" ") { w2 -> w2.replaceFirstChar { it.uppercase() } }
                    val pObj = if (isSel) txtSel else txt
                    val tw = pObj.measureText(nice)
                    val box = android.graphics.RectF(px + 5f - minGapX * 0.5f, py - 12f - minGapY, px + 8f + tw + minGapX * 0.5f, py + 5f + minGapY)
                    val overlaps = !isSel && !isCur && drawnLabels.any { android.graphics.RectF.intersects(it, box) }
                    if (!overlaps) {
                        c.drawText(nice, px + 7f, py + 4f, pObj)
                        drawnLabels.add(box)
                    }
                }
                c.drawText(if (hasReal) "N ▲  (Real ATS Coords)" else "N ▲", 10f, 18f, compassPaint)
            }

            override fun onTouchEvent(event: MotionEvent): Boolean {
                when (event.actionMasked) {
                    MotionEvent.ACTION_DOWN -> {
                        lastTouchX = event.x
                        lastTouchY = event.y
                        return true
                    }
                    MotionEvent.ACTION_MOVE -> {
                        val padX = 28f
                        val padY = 18f
                        val scale = minOf(
                            (width - padX * 2f).coerceAtLeast(10f) / fitSpanX,
                            (height - padY * 2f).coerceAtLeast(10f) / fitSpanZ,
                        ) * zoom
                        if (scale > 0f) {
                            focusX -= (event.x - lastTouchX) / scale
                            focusZ -= (event.y - lastTouchY) / scale
                        }
                        lastTouchX = event.x
                        lastTouchY = event.y
                        invalidate()
                        return true
                    }
                    MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> return true
                }
                return true
            }
        }

        val mapWrap = FrameLayout(ctx).apply {
            layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, dp(ctx, 185))
            addView(mapCanvas, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
            addView(LinearLayout(ctx).apply {
                orientation = LinearLayout.VERTICAL
                layoutParams = FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.TOP or Gravity.END).apply {
                    topMargin = dp(ctx, 8); marginEnd = dp(ctx, 8)
                }
                addView(Button(ctx).apply {
                    text = "+"
                    setTextColor(COLOR_TEXT)
                    setPadding(0, 0, 0, 0)
                    setBackgroundResource(R.drawable.ats_btn_glass)
                    layoutParams = LinearLayout.LayoutParams(dp(ctx, 34), dp(ctx, 30)).apply { bottomMargin = dp(ctx, 4) }
                    setOnClickListener { zoom = (zoom * 1.25f).coerceAtMost(4.5f); mapCanvas.invalidate() }
                })
                addView(Button(ctx).apply {
                    text = "−"
                    setTextColor(COLOR_TEXT)
                    setPadding(0, 0, 0, 0)
                    setBackgroundResource(R.drawable.ats_btn_glass)
                    layoutParams = LinearLayout.LayoutParams(dp(ctx, 34), dp(ctx, 30)).apply { bottomMargin = dp(ctx, 4) }
                    setOnClickListener { zoom = (zoom / 1.25f).coerceAtLeast(0.75f); mapCanvas.invalidate() }
                })
                addView(Button(ctx).apply {
                    text = "FIT"
                    textSize = 9f
                    setTextColor(COLOR_TEXT)
                    setPadding(0, 0, 0, 0)
                    setBackgroundResource(R.drawable.ats_btn_glass)
                    layoutParams = LinearLayout.LayoutParams(dp(ctx, 34), dp(ctx, 28))
                    setOnClickListener {
                        zoom = 1.0f
                        focusX = fallbackCenterX
                        focusZ = fallbackCenterZ
                        mapCanvas.invalidate()
                    }
                })
            })
        }
        container.addView(mapWrap)

        val cityBar = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            setPadding(0, dp(ctx, 6), 0, dp(ctx, 4))
        }
        val cityBtns = mutableListOf<Pair<String, View>>()
        for (cp in ptsInput) {
            val cName = cp.name
            val nice = cName.replace('_', ' ').split(' ').joinToString(" ") { w2 -> w2.replaceFirstChar { it.uppercase() } }
            val b = TextView(ctx).apply {
                text = nice
                textSize = 11f
                setTextColor(if (cName == pickedCity) COLOR_DARK_TEXT else COLOR_TEXT)
                setBackgroundResource(if (cName == pickedCity) R.drawable.ats_btn_amber else R.drawable.ats_btn_glass)
                setPadding(dp(ctx, 11), dp(ctx, 5), dp(ctx, 11), dp(ctx, 5))
                layoutParams = LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginEnd = dp(ctx, 6) }
                setOnClickListener {
                    pickedCity = cName
                    if (cp.hasCoords) {
                        focusX = cp.x
                        focusZ = cp.z
                    }
                    cityBtns.forEach { (cn, v) ->
                        (v as TextView).setTextColor(if (cn == pickedCity) COLOR_DARK_TEXT else COLOR_TEXT)
                        v.setBackgroundResource(if (cn == pickedCity) R.drawable.ats_btn_amber else R.drawable.ats_btn_glass)
                    }
                    mapCanvas.invalidate()
                }
            }
            cityBtns.add(cName to b)
            cityBar.addView(b)
        }
        container.addView(android.widget.HorizontalScrollView(ctx).apply { addView(cityBar) })
        val bar = makeActionBar(ctx, secondaryText = "BACK", onSecondary = onBack, primaryText = "FAST TRAVEL", onPrimary = {
            onFastTravel(pickedCity)
        })
        if (footer != null) setFooter(footer, bar) else container.addView(bar)
    }

    // --- Real Lightweight Working Screens Replacing ALL "Coming Soon" Stubs ---

    fun buildCabinAdjustPanel(ctx: Context, container: LinearLayout, footer: LinearLayout?, prefs: GamePrefs, onClose: () -> Unit) {
        container.removeAllViews()
        fun addBar(label: String, minV: Int, maxV: Int, cur: Int, fmt: (Int) -> String, onSet: (Int) -> Unit) {
            val row = LinearLayout(ctx).apply {
                orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL
                setBackgroundColor(COLOR_CARD); setPadding(dp(ctx, 12), dp(ctx, 10), dp(ctx, 12), dp(ctx, 10))
                layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(ctx, 6) }
            }
            row.addView(TextView(ctx).apply { text = label; setTextColor(COLOR_TEXT); textSize = 12.5f; layoutParams = LinearLayout.LayoutParams(0, WRAP_CONTENT, 0.42f) })
            val valTv = TextView(ctx).apply { text = fmt(cur); setTextColor(COLOR_ACCENT); textSize = 12f; typeface = Typeface.create("sans-serif-medium", Typeface.BOLD); gravity = Gravity.END; layoutParams = LinearLayout.LayoutParams(dp(ctx, 56), WRAP_CONTENT) }
            row.addView(SeekBar(ctx).apply {
                max = maxV - minV; progress = (cur - minV).coerceIn(0, max)
                progressTintList = ColorStateList.valueOf(COLOR_ACCENT); thumbTintList = ColorStateList.valueOf(COLOR_ACCENT)
                layoutParams = LinearLayout.LayoutParams(0, WRAP_CONTENT, 0.58f)
                setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
                    override fun onProgressChanged(s: SeekBar?, p: Int, fromUser: Boolean) { val v = minV + p; valTv.text = fmt(v); onSet(v) }
                    override fun onStartTrackingTouch(s: SeekBar?) {}
                    override fun onStopTrackingTouch(s: SeekBar?) {}
                })
            })
            row.addView(valTv)
            container.addView(row)
        }
        addBar("Seat FOV", 50, 85, prefs.fovDeg.roundToInt(), { "$it°" }) { prefs.fovDeg = it.toFloat() }
        addBar("Seat Height", -25, 25, (prefs.cabSeatHeight * 100).roundToInt(), { "${it} cm" }) { prefs.cabSeatHeight = it / 100f }
        addBar("View Pitch", -12, 12, prefs.cabSeatPitch.roundToInt(), { "$it°" }) { prefs.cabSeatPitch = it.toFloat() }
        container.addView(makeScsRow(ctx, "Note", "Changes apply to your Cab camera immediately when driving.", "PERSISTED"))
        setFooter(footer, makeActionBar(ctx, secondaryText = "RESET", onSecondary = {
            prefs.fovDeg = 60f; prefs.cabSeatHeight = 0f; prefs.cabSeatPitch = 0f
            buildCabinAdjustPanel(ctx, container, footer, prefs, onClose)
        }, primaryText = "SAVE", onPrimary = onClose))
    }

    fun buildTruckUpgradesPanel(ctx: Context, container: LinearLayout, footer: LinearLayout?, prefs: GamePrefs, onClose: () -> Unit) {
        container.removeAllViews()
        val paints = listOf("Crimson Red", "Pacific Blue", "Desert Gold", "Graphite Black", "Arctic White")
        val engines = listOf(455, 500, 565, 600)
        val trans = listOf("10-Speed Manual", "12-Speed Auto", "18-Speed Heavy")
        fun pickRow(title: String, opts: List<String>, active: String, onPick: (String) -> Unit) {
            container.addView(TextView(ctx).apply { text = title; setTextColor(COLOR_ACCENT); textSize = 11f; typeface = Typeface.create("sans-serif-medium", Typeface.BOLD); setPadding(0, dp(ctx, 6), 0, dp(ctx, 4)) })
            val row = LinearLayout(ctx).apply { orientation = LinearLayout.HORIZONTAL; layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(ctx, 6) } }
            val views = mutableListOf<TextView>()
            for (o in opts) {
                val tv = TextView(ctx).apply {
                    text = o; textSize = 10.5f; gravity = Gravity.CENTER
                    setPadding(dp(ctx, 10), dp(ctx, 6), dp(ctx, 10), dp(ctx, 6))
                    setTextColor(if (o == active) COLOR_DARK_TEXT else COLOR_TEXT)
                    setBackgroundResource(if (o == active) R.drawable.ats_btn_amber else R.drawable.ats_btn_glass)
                    layoutParams = LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginEnd = dp(ctx, 6) }
                    setOnClickListener {
                        onPick(o)
                        views.forEach { v -> val sel = v.text == o; v.setTextColor(if (sel) COLOR_DARK_TEXT else COLOR_TEXT); v.setBackgroundResource(if (sel) R.drawable.ats_btn_amber else R.drawable.ats_btn_glass) }
                    }
                }
                views.add(tv); row.addView(tv)
            }
            container.addView(android.widget.HorizontalScrollView(ctx).apply { addView(row) })
        }
        pickRow("PAINT FINISH", paints, prefs.truckPaint) { prefs.truckPaint = it }
        pickRow("ENGINE HP PRESET", engines.map { "$it HP" }, "${prefs.truckEngineHp} HP") { prefs.truckEngineHp = it.substringBefore(" ").toIntOrNull() ?: 500 }
        pickRow("TRANSMISSION MODE", trans, prefs.truckTransmission) { prefs.truckTransmission = it }
        setFooter(footer, makeActionBar(ctx, secondaryText = null, onSecondary = null, primaryText = "SAVE BUILD", onPrimary = onClose))
    }

    fun buildRadioPanel(ctx: Context, container: LinearLayout, footer: LinearLayout?, prefs: GamePrefs, onAudioChanged: () -> Unit, onClose: () -> Unit) {
        container.removeAllViews()
        val stations = listOf("Southwest Country", "Classic Rock Hwy", "Trucker Talk Radio", "Desert Ambient")
        container.addView(makeScsRow(ctx, "Radio Power", if (prefs.radioEnabled) "Playing ${prefs.radioStation}" else "Radio muted", if (prefs.radioEnabled) "ON" else "OFF") {
            prefs.radioEnabled = !prefs.radioEnabled; onAudioChanged()
            buildRadioPanel(ctx, container, footer, prefs, onAudioChanged, onClose)
        })
        container.addView(makeScsRow(ctx, "Engine Sound", if (prefs.audioMuted) "Master audio muted" else "Gapless RPM loop active", if (prefs.audioMuted) "MUTED" else "ACTIVE") {
            prefs.audioMuted = !prefs.audioMuted; onAudioChanged()
            buildRadioPanel(ctx, container, footer, prefs, onAudioChanged, onClose)
        })
        for (st in stations) {
            container.addView(makeScsRow(ctx, st, "ATS Online Preset", if (prefs.radioStation == st) "TUNED" else null, selected = prefs.radioStation == st, iconName = "ico_radio.png") {
                prefs.radioStation = st; prefs.radioEnabled = true; onAudioChanged()
                buildRadioPanel(ctx, container, footer, prefs, onAudioChanged, onClose)
            })
        }
        setFooter(footer, makeActionBar(ctx, secondaryText = null, onSecondary = null, primaryText = "DONE", onPrimary = onClose))
    }

    fun buildSimpleInfoPanel(
        ctx: Context,
        container: LinearLayout,
        footer: LinearLayout?,
        rows: List<Triple<String, String, String>>,
        primaryText: String = "CLOSE",
        onPrimary: () -> Unit,
        secondaryText: String? = null,
        onSecondary: (() -> Unit)? = null,
    ) {
        container.removeAllViews()
        for ((k, sub, v) in rows) {
            container.addView(makeScsRow(ctx, k, sub, v))
        }
        setFooter(footer, makeActionBar(ctx, secondaryText = secondaryText, onSecondary = onSecondary, primaryText = primaryText, onPrimary = onPrimary))
    }

    fun buildBankPanel(ctx: Context, container: LinearLayout, footer: LinearLayout?, prefs: GamePrefs, onChanged: () -> Unit, onClose: () -> Unit) {
        container.removeAllViews()
        container.addView(makeScsRow(ctx, "Current Balance", "Available funds", "\$${prefs.balanceUsd}"))
        container.addView(makeScsRow(ctx, "Active Loan", "4.5% APR", "\$${prefs.loanUsd}"))
        container.addView(makeScsRow(ctx, "Take \$25,000 Loan", "Instant deposit to balance", "BORROW") {
            prefs.balanceUsd += 25000; prefs.loanUsd += 25000; onChanged()
            buildBankPanel(ctx, container, footer, prefs, onChanged, onClose)
        })
        container.addView(makeScsRow(ctx, "Repay \$10,000", "Reduce outstanding loan balance", if (prefs.loanUsd > 0 && prefs.balanceUsd >= 10000) "PAY" else "N/A") {
            if (prefs.loanUsd > 0 && prefs.balanceUsd >= 10000) {
                val pay = minOf(10000, prefs.loanUsd)
                prefs.loanUsd -= pay; prefs.balanceUsd -= pay; onChanged()
                buildBankPanel(ctx, container, footer, prefs, onChanged, onClose)
            }
        })
        setFooter(footer, makeActionBar(ctx, secondaryText = null, onSecondary = null, primaryText = "CLOSE", onPrimary = onClose))
    }

    fun buildSaveLoadPanel(ctx: Context, container: LinearLayout, footer: LinearLayout?, prefs: GamePrefs, onChanged: () -> Unit, onClose: () -> Unit) {
        container.removeAllViews()
        for (slot in 1..3) {
            val summary = prefs.slotSummary(slot) ?: "Empty Slot"
            val row = LinearLayout(ctx).apply {
                orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL
                setBackgroundResource(R.drawable.ats_row_bg); setPadding(dp(ctx, 12), dp(ctx, 8), dp(ctx, 12), dp(ctx, 8))
                layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(ctx, 6) }
            }
            val left = LinearLayout(ctx).apply { orientation = LinearLayout.VERTICAL; layoutParams = LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f) }
            left.addView(TextView(ctx).apply { text = "SLOT $slot"; setTextColor(COLOR_ACCENT); textSize = 12f; typeface = Typeface.create("sans-serif-medium", Typeface.BOLD) })
            left.addView(TextView(ctx).apply { text = summary; setTextColor(COLOR_MUTED); textSize = 10.5f })
            row.addView(left)
            row.addView(Button(ctx).apply {
                text = "SAVE"; textSize = 10f; setTextColor(COLOR_DARK_TEXT); setBackgroundResource(R.drawable.ats_btn_amber)
                layoutParams = LinearLayout.LayoutParams(dp(ctx, 64), dp(ctx, 30)).apply { marginEnd = dp(ctx, 6) }
                setOnClickListener { prefs.saveSlot(slot); onChanged(); buildSaveLoadPanel(ctx, container, footer, prefs, onChanged, onClose) }
            })
            row.addView(Button(ctx).apply {
                text = "LOAD"; textSize = 10f; setTextColor(COLOR_TEXT); setBackgroundResource(R.drawable.ats_btn_glass)
                layoutParams = LinearLayout.LayoutParams(dp(ctx, 64), dp(ctx, 30))
                setOnClickListener {
                    if (prefs.loadSlot(slot)) {
                        onChanged(); android.widget.Toast.makeText(ctx, "Loaded Slot $slot", android.widget.Toast.LENGTH_SHORT).show()
                        buildSaveLoadPanel(ctx, container, footer, prefs, onChanged, onClose)
                    }
                }
            })
            container.addView(row)
        }
        setFooter(footer, makeActionBar(ctx, secondaryText = null, onSecondary = null, primaryText = "CLOSE", onPrimary = onClose))
    }

    fun buildProfilesPanel(ctx: Context, container: LinearLayout, footer: LinearLayout?, prefs: GamePrefs, onChanged: () -> Unit, onClose: () -> Unit) {
        container.removeAllViews()
        val input = android.widget.EditText(ctx).apply {
            setText(prefs.profileName); setTextColor(COLOR_TEXT); textSize = 13f
            setBackgroundResource(R.drawable.ats_row_bg); setPadding(dp(ctx, 12), dp(ctx, 10), dp(ctx, 12), dp(ctx, 10))
            layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(ctx, 8) }
        }
        container.addView(TextView(ctx).apply { text = "ACTIVE DRIVER PROFILE"; setTextColor(COLOR_ACCENT); textSize = 11f; typeface = Typeface.create("sans-serif-medium", Typeface.BOLD); setPadding(0, 0, 0, dp(ctx, 4)) })
        container.addView(input)
        container.addView(makeScsRow(ctx, "Home Garage", prefs.homeGarage.replace('_', ' ').uppercase(), "ACTIVE"))
        container.addView(makeScsRow(ctx, "Deliveries / Miles", "${prefs.deliveriesCount} jobs completed", "${prefs.totalMiles} mi"))
        setFooter(footer, makeActionBar(ctx, secondaryText = "CANCEL", onSecondary = onClose, primaryText = "SAVE PROFILE", onPrimary = {
            prefs.profileName = input.text.toString().trim()
            onChanged(); onClose()
        }))
    }
}
