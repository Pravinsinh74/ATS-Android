package com.example.opentrucksim

import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Typeface
import android.view.Gravity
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

    fun dp(ctx: Context, v: Int): Int = (v * ctx.resources.displayMetrics.density).roundToInt()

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

    // --- Tabbed ATS 1.32 Options Screen (GRAPHICS / AUDIO / CONTROLS / GAMEPLAY / DIAGNOSTICS) ---
    fun buildOptionsPanel(
        ctx: Context,
        container: LinearLayout,
        prefs: GamePrefs,
        onApply: () -> Unit,
        onClose: () -> Unit,
        onCopyReport: (() -> Unit)? = null,
        onOpenDiagnostics: (() -> Unit)? = null,
        onAudioChanged: (() -> Unit)? = null,
        onChangeGameDir: (() -> Unit)? = null,
        onAutoFindGameDir: (() -> Unit)? = null,
    ) {
        val tabs = listOf("GRAPHICS", "AUDIO", "CONTROLS", "GAMEPLAY", "DIAGNOSTICS")
        var activeTab = 0

        val tabViews = mutableListOf<TextView>()
        val contentArea = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(ctx, 4), dp(ctx, 10), dp(ctx, 4), dp(ctx, 6))
            layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT)
        }

        fun addSegmentedRow(label: String, options: List<String>, curIdx: Int, onPick: (Int) -> Unit) {
            val row = LinearLayout(ctx).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                setBackgroundColor(COLOR_CARD)
                setPadding(dp(ctx, 12), dp(ctx, 9), dp(ctx, 12), dp(ctx, 9))
                layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply {
                    bottomMargin = dp(ctx, 5)
                }
            }
            row.addView(TextView(ctx).apply {
                text = label
                setTextColor(COLOR_TEXT)
                textSize = 12.5f
                typeface = Typeface.create("sans-serif", Typeface.NORMAL)
                layoutParams = LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f)
            })
            val seg = LinearLayout(ctx).apply {
                orientation = LinearLayout.HORIZONTAL
            }
            val btns = mutableListOf<TextView>()
            options.forEachIndexed { idx, opt ->
                val tv = TextView(ctx).apply {
                    text = opt
                    textSize = 11f
                    gravity = Gravity.CENTER
                    typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
                    setPadding(dp(ctx, 12), dp(ctx, 6), dp(ctx, 12), dp(ctx, 6))
                    setTextColor(if (idx == curIdx) COLOR_DARK_TEXT else COLOR_TEXT)
                    setBackgroundResource(if (idx == curIdx) R.drawable.ats_btn_amber else R.drawable.ats_btn_glass)
                    layoutParams = LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply {
                        if (idx > 0) marginStart = dp(ctx, 4)
                    }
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
            contentArea.addView(row)
        }

        fun addSliderRow(label: String, minV: Int, maxV: Int, cur: Int, fmt: (Int) -> String, onSet: (Int) -> Unit) {
            val row = LinearLayout(ctx).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                setBackgroundColor(COLOR_CARD)
                setPadding(dp(ctx, 12), dp(ctx, 9), dp(ctx, 12), dp(ctx, 9))
                layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply {
                    bottomMargin = dp(ctx, 5)
                }
            }
            row.addView(TextView(ctx).apply {
                text = label
                setTextColor(COLOR_TEXT)
                textSize = 12.5f
                layoutParams = LinearLayout.LayoutParams(0, WRAP_CONTENT, 0.45f)
            })
            val right = LinearLayout(ctx).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                layoutParams = LinearLayout.LayoutParams(0, WRAP_CONTENT, 0.55f)
            }
            val valTv = TextView(ctx).apply {
                text = fmt(cur)
                setTextColor(COLOR_ACCENT)
                textSize = 12f
                typeface = Typeface.create("sans-serif-medium", Typeface.BOLD)
                gravity = Gravity.END
                layoutParams = LinearLayout.LayoutParams(dp(ctx, 56), WRAP_CONTENT)
            }
            val bar = SeekBar(ctx).apply {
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
            }
            right.addView(bar)
            right.addView(valTv)
            row.addView(right)
            contentArea.addView(row)
        }

        fun addToggleRow(label: String, subtitle: String, checked: Boolean, onToggle: (Boolean) -> Unit) {
            val row = LinearLayout(ctx).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                setBackgroundColor(COLOR_CARD)
                setPadding(dp(ctx, 12), dp(ctx, 9), dp(ctx, 12), dp(ctx, 9))
                layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply {
                    bottomMargin = dp(ctx, 5)
                }
            }
            val left = LinearLayout(ctx).apply {
                orientation = LinearLayout.VERTICAL
                layoutParams = LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f)
            }
            left.addView(TextView(ctx).apply {
                text = label
                setTextColor(COLOR_TEXT)
                textSize = 12.5f
            })
            left.addView(TextView(ctx).apply {
                text = subtitle
                setTextColor(COLOR_MUTED)
                textSize = 10.5f
            })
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
            contentArea.addView(row)
        }

        fun renderTab(idx: Int) {
            activeTab = idx
            tabViews.forEachIndexed { tIdx, tv ->
                tv.setBackgroundResource(if (tIdx == idx) R.drawable.ats_tab_active else R.drawable.ats_tab_inactive)
                tv.setTextColor(if (tIdx == idx) COLOR_ACCENT else COLOR_MUTED)
            }
            contentArea.removeAllViews()
            val resOpts = listOf(75, 85, 100)
            val secOpts = listOf(1, 2, 4)
            val fpsOpts = listOf(30, 45, 60)
            val aiOpts = listOf(0, 4, 6, 10)
            when (idx) {
                0 -> { // GRAPHICS
                    addSegmentedRow("Graphics Preset", listOf("Low", "Medium", "High"), prefs.preset.coerceIn(0, 2)) { prefs.preset = it }
                    addSegmentedRow("Resolution Scale", resOpts.map { "$it%" }, resOpts.indexOfFirst { it >= prefs.resScale }.coerceAtLeast(0)) { prefs.resScale = resOpts[it] }
                    addSegmentedRow("Draw Distance", secOpts.map { "$it sec" }, secOpts.indexOfFirst { it >= prefs.sectorLimit }.coerceAtLeast(0)) { prefs.sectorLimit = secOpts[it] }
                    addSegmentedRow("FPS Target", fpsOpts.map { "$it" }, fpsOpts.indexOfFirst { it >= prefs.fpsTarget }.coerceAtLeast(0)) { prefs.fpsTarget = fpsOpts[it] }
                    addToggleRow("Show Debug Telemetry HUD", "Display FPS, draw count, tris, and coordinates while driving", prefs.debugHud) { prefs.debugHud = it }
                }
                1 -> { // AUDIO
                    addToggleRow("Mute Master Audio", "Disable menu music and gapless engine loop", prefs.audioMuted) {
                        prefs.audioMuted = it
                        onAudioChanged?.invoke()
                    }
                    addSliderRow("Engine / Music Volume", 0, 100, (prefs.engineVolume * 100).roundToInt(), { "$it%" }) {
                        prefs.engineVolume = it / 100f
                        onAudioChanged?.invoke()
                    }
                }
                2 -> { // CONTROLS
                    addSliderRow("Steering Sensitivity", 40, 180, (prefs.steerSens * 100).roundToInt(), { String.format("%.2fx", it / 100f) }) { prefs.steerSens = it / 100f }
                    addSliderRow("Camera FOV", 50, 85, prefs.fovDeg.roundToInt(), { "$it°" }) { prefs.fovDeg = it.toFloat() }
                    contentArea.addView(makeScsRow(ctx, "Touch Controls", "LEFT / RIGHT steer on left, BRAKE / GAS pedals on right", "ACTIVE"))
                }
                3 -> { // GAMEPLAY
                    addSegmentedRow("AI Traffic Density", aiOpts.map { "$it cars" }, aiOpts.indexOfFirst { it >= prefs.aiCount }.coerceAtLeast(0)) { prefs.aiCount = aiOpts[it] }
                    contentArea.addView(makeScsRow(ctx, "Active Start City", "Used when launching Quick Jobs or Free Roam", prefs.selectedCity.replace('_', ' ').uppercase()))
                    contentArea.addView(makeScsRow(ctx, "Active Truck", "Displayed in 3D Desktop Showcase and driving view", prefs.selectedTruck.replace('_', ' ').uppercase()))
                }
                4 -> { // DIAGNOSTICS
                    val dirRow = LinearLayout(ctx).apply {
                        orientation = LinearLayout.HORIZONTAL
                        gravity = Gravity.CENTER_VERTICAL
                        setPadding(dp(ctx, 12), dp(ctx, 8), dp(ctx, 12), dp(ctx, 8))
                        setBackgroundResource(R.drawable.ats_row_bg)
                        layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply {
                            bottomMargin = dp(ctx, 4)
                        }
                    }
                    val dirInfo = LinearLayout(ctx).apply {
                        orientation = LinearLayout.VERTICAL
                        layoutParams = LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f)
                    }
                    dirInfo.addView(TextView(ctx).apply {
                        text = "Game Archive Directory"
                        setTextColor(Color.rgb(235, 238, 242))
                        textSize = 12f
                        typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
                    })
                    dirInfo.addView(TextView(ctx).apply {
                        text = prefs.gameDir.ifBlank { "Not configured" }
                        setTextColor(Color.rgb(175, 182, 192))
                        textSize = 10f
                        maxLines = 2
                    })
                    dirRow.addView(dirInfo)
                    if (onAutoFindGameDir != null) {
                        dirRow.addView(TextView(ctx).apply {
                            text = "AUTO-FIND"
                            setTextColor(Color.rgb(230, 170, 50))
                            textSize = 10f
                            typeface = Typeface.create("sans-serif-medium", Typeface.BOLD)
                            setPadding(dp(ctx, 10), dp(ctx, 6), dp(ctx, 10), dp(ctx, 6))
                            setBackgroundResource(R.drawable.ats_btn_glass)
                            setOnClickListener { onAutoFindGameDir() }
                        })
                    }
                    if (onChangeGameDir != null) {
                        dirRow.addView(TextView(ctx).apply {
                            text = "CHANGE"
                            setTextColor(Color.rgb(245, 247, 250))
                            textSize = 10f
                            typeface = Typeface.create("sans-serif-medium", Typeface.BOLD)
                            setPadding(dp(ctx, 10), dp(ctx, 6), dp(ctx, 10), dp(ctx, 6))
                            setBackgroundResource(R.drawable.ats_btn_amber)
                            layoutParams = LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply {
                                leftMargin = dp(ctx, 6)
                            }
                            setOnClickListener { onChangeGameDir() }
                        })
                    }
                    contentArea.addView(dirRow)
                    contentArea.addView(makeScsRow(ctx, "Active Profile Balance", "ATS 1.32 compatible save", "\$${prefs.balanceUsd}"))
                    if (onCopyReport != null) {
                        contentArea.addView(makeScsRow(ctx, "Copy Report", "Copy hardware & ATS 1.32 format inspection summary to clipboard", "COPY") {
                            onCopyReport()
                        })
                    }
                    if (onOpenDiagnostics != null) {
                        contentArea.addView(makeScsRow(ctx, "Inspect & Parse 1.32 Formats", "Open archive browser, fixture exporter & full format log", "OPEN") {
                            onOpenDiagnostics()
                        })
                    }
                }
            }
        }

        container.removeAllViews()
        val tabBar = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, dp(ctx, 38))
        }
        tabs.forEachIndexed { idx, label ->
            val tv = TextView(ctx).apply {
                text = label
                textSize = 10.5f
                gravity = Gravity.CENTER
                typeface = Typeface.create("sans-serif-medium", Typeface.BOLD)
                layoutParams = LinearLayout.LayoutParams(0, MATCH_PARENT, 1f)
                setOnClickListener { renderTab(idx) }
            }
            tabViews.add(tv)
            tabBar.addView(tv)
        }
        container.addView(tabBar)
        container.addView(contentArea)
        container.addView(makeDivider(ctx))
        container.addView(makeActionBar(ctx, secondaryText = "BACK", onSecondary = onClose, primaryText = "APPLY", onPrimary = {
            onApply()
            onClose()
        }))
        renderTab(activeTab)
    }

    // --- Split-Panel ATS 1.32 Job Market ---
    fun buildJobMarketPanel(
        ctx: Context,
        container: LinearLayout,
        jobs: List<List<String>>,
        includeFreeRoam: Boolean,
        onTakeJob: (Int) -> Unit,
        onBack: () -> Unit,
    ) {
        container.removeAllViews()
        var selectedIdx = if (jobs.isNotEmpty()) 0 else -1

        val split = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, dp(ctx, 250))
        }
        val listWrap = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT)
        }
        val listScroll = ScrollView(ctx).apply {
            layoutParams = LinearLayout.LayoutParams(0, MATCH_PARENT, 0.56f).apply {
                marginEnd = dp(ctx, 10)
            }
            addView(listWrap)
        }
        val detail = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(COLOR_CARD_DARK)
            setPadding(dp(ctx, 14), dp(ctx, 14), dp(ctx, 14), dp(ctx, 14))
            layoutParams = LinearLayout.LayoutParams(0, MATCH_PARENT, 0.44f)
        }

        val rowViews = mutableListOf<View>()
        fun renderDetail(idx: Int) {
            selectedIdx = idx
            rowViews.forEachIndexed { rIdx, v -> v.isSelected = (rIdx == idx) }
            detail.removeAllViews()
            if (idx < 0 || idx >= jobs.size) {
                detail.addView(TextView(ctx).apply {
                    text = "FREE ROAM"
                    setTextColor(COLOR_ACCENT)
                    textSize = 15f
                    typeface = Typeface.create("sans-serif-medium", Typeface.BOLD)
                })
                detail.addView(TextView(ctx).apply {
                    text = "Drive freely without an attached trailer."
                    setTextColor(COLOR_MUTED)
                    textSize = 12f
                    setPadding(0, dp(ctx, 6), 0, 0)
                })
                return
            }
            val p = jobs[idx]
            val cargo = p[0].replace('_', ' ').replaceFirstChar { it.uppercase() }
            val route = p[1]
            val dist = p[2].toFloatOrNull() ?: 1f
            val payout = p[3].toFloatOrNull() ?: 0f
            val rate = if (dist > 0f) String.format("\$%.2f / mi", payout / dist) else "--"
            detail.addView(TextView(ctx).apply {
                text = cargo.uppercase()
                setTextColor(COLOR_TEXT)
                textSize = 15f
                typeface = Typeface.create("sans-serif-medium", Typeface.BOLD)
            })
            detail.addView(TextView(ctx).apply {
                text = route
                setTextColor(COLOR_ACCENT)
                textSize = 12.5f
                setPadding(0, dp(ctx, 4), 0, dp(ctx, 10))
            })
            detail.addView(makeDivider(ctx))
            fun kv(k: String, v: String) {
                detail.addView(LinearLayout(ctx).apply {
                    orientation = LinearLayout.HORIZONTAL
                    setPadding(0, dp(ctx, 8), 0, 0)
                    addView(TextView(ctx).apply {
                        text = k
                        setTextColor(COLOR_MUTED)
                        textSize = 12f
                        layoutParams = LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f)
                    })
                    addView(TextView(ctx).apply {
                        text = v
                        setTextColor(COLOR_TEXT)
                        textSize = 12f
                        typeface = Typeface.create("sans-serif-medium", Typeface.BOLD)
                    })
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
            val row = makeScsRow(ctx, cargo, sub, "\$${p[3]}", selected = idx == 0, iconName = "ico_job.png") {
                renderDetail(idx)
            }
            rowViews.add(row)
            listWrap.addView(row)
        }
        split.addView(listScroll)
        split.addView(detail)
        container.addView(split)
        container.addView(makeDivider(ctx))
        container.addView(makeActionBar(
            ctx,
            secondaryText = if (includeFreeRoam) "FREE ROAM" else "BACK",
            onSecondary = { if (includeFreeRoam) onTakeJob(-1) else onBack() },
            primaryText = "TAKE JOB",
            onPrimary = { onTakeJob(selectedIdx) },
        ))
        renderDetail(selectedIdx)
    }

    // --- Split-Panel ATS 1.32 Truck Manager / Dealer ---
    fun buildTruckManagerPanel(
        ctx: Context,
        container: LinearLayout,
        trucks: List<Pair<String, String>>,
        selectedTruckId: String,
        garageCity: String,
        onSelectTruck: (String) -> Unit,
        onBack: () -> Unit,
    ) {
        container.removeAllViews()
        var currentId = selectedTruckId
        val split = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, dp(ctx, 240))
        }
        val listWrap = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT)
        }
        val listScroll = ScrollView(ctx).apply {
            layoutParams = LinearLayout.LayoutParams(0, MATCH_PARENT, 0.54f).apply {
                marginEnd = dp(ctx, 10)
            }
            addView(listWrap)
        }
        val detail = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(COLOR_CARD_DARK)
            setPadding(dp(ctx, 14), dp(ctx, 14), dp(ctx, 14), dp(ctx, 14))
            layoutParams = LinearLayout.LayoutParams(0, MATCH_PARENT, 0.46f)
        }

        val rows = mutableListOf<Pair<String, View>>()
        fun renderDetail(id: String, name: String) {
            currentId = id
            rows.forEach { (rid, v) -> v.isSelected = (rid == id) }
            detail.removeAllViews()
            loadUiIcon(ctx, "ico_truck.png")?.let { bmp ->
                detail.addView(ImageView(ctx).apply {
                    setImageBitmap(bmp)
                    scaleType = ImageView.ScaleType.FIT_CENTER
                    layoutParams = LinearLayout.LayoutParams(dp(ctx, 56), dp(ctx, 40)).apply {
                        bottomMargin = dp(ctx, 8)
                    }
                })
            }
            detail.addView(TextView(ctx).apply {
                text = name.uppercase()
                setTextColor(COLOR_TEXT)
                textSize = 15f
                typeface = Typeface.create("sans-serif-medium", Typeface.BOLD)
            })
            detail.addView(TextView(ctx).apply {
                text = if (id == selectedTruckId) "ACTIVE RIG" else "AVAILABLE IN DEALER / GARAGE"
                setTextColor(COLOR_ACCENT)
                textSize = 11f
                setPadding(0, dp(ctx, 2), 0, dp(ctx, 10))
            })
            detail.addView(makeDivider(ctx))
            for ((k, v) in listOf(
                "Chassis" to "6x4 Long Sleeper",
                "Engine" to "455–600 HP Diesel",
                "Home Garage" to garageCity.replace('_', ' ').replaceFirstChar { it.uppercase() },
                "Status" to if (id == selectedTruckId) "Assigned" else "Ready to Drive",
            )) {
                detail.addView(LinearLayout(ctx).apply {
                    orientation = LinearLayout.HORIZONTAL
                    setPadding(0, dp(ctx, 7), 0, 0)
                    addView(TextView(ctx).apply {
                        text = k
                        setTextColor(COLOR_MUTED)
                        textSize = 12f
                        layoutParams = LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f)
                    })
                    addView(TextView(ctx).apply {
                        text = v
                        setTextColor(COLOR_TEXT)
                        textSize = 12f
                        typeface = Typeface.create("sans-serif-medium", Typeface.BOLD)
                    })
                })
            }
        }

        for ((id, name) in trucks) {
            val row = makeScsRow(
                ctx,
                name,
                if (id == selectedTruckId) "Active truck" else "Tap to inspect specs",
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
        container.addView(makeDivider(ctx))
        container.addView(makeActionBar(ctx, secondaryText = "BACK", onSecondary = onBack, primaryText = "DRIVE IT", onPrimary = {
            onSelectTruck(currentId)
        }))
        val first = trucks.firstOrNull { it.first == selectedTruckId } ?: trucks.firstOrNull()
        if (first != null) renderDetail(first.first, first.second)
    }

    // --- Full-Screen ATS 1.32 World Map (def/map_data.sii olive/amber/red styling + zoom +/-) ---
    fun buildWorldMapPanel(
        ctx: Context,
        container: LinearLayout,
        cities: List<String>,
        selectedCity: String,
        onFastTravel: (String) -> Unit,
        onBack: () -> Unit,
    ) {
        container.removeAllViews()
        var pickedCity = selectedCity.ifBlank { cities.firstOrNull() ?: "nogales" }
        var zoom = 1.0f

        val mapCanvas = object : View(ctx) {
            private val bg = Paint().apply { color = Color.parseColor("#464438") }
            private val grid = Paint().apply { color = Color.parseColor("#525042"); strokeWidth = 1.5f }
            private val hwyBorder = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.parseColor("#24231E"); strokeWidth = 10f; strokeCap = Paint.Cap.ROUND }
            private val hwy = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.parseColor("#EEB834"); strokeWidth = 5.5f; strokeCap = Paint.Cap.ROUND }
            private val local = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.parseColor("#AAA89E"); strokeWidth = 2.6f; strokeCap = Paint.Cap.ROUND }
            private val route = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.parseColor("#E42A22"); strokeWidth = 4.2f; strokeCap = Paint.Cap.ROUND }
            private val pin = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.parseColor("#F0F2F5") }
            private val pinSel = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = COLOR_ACCENT }
            private val txt = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.parseColor("#F0F2F5"); textSize = 18f; typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL) }
            private val txtSel = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = COLOR_ACCENT; textSize = 20f; isFakeBoldText = true }

            override fun onDraw(c: Canvas) {
                val w = width.toFloat()
                val h = height.toFloat()
                c.drawRect(0f, 0f, w, h, bg)
                val step = 64f * zoom
                var gx = 0f
                while (gx < w) { c.drawLine(gx, 0f, gx, h, grid); gx += step }
                var gy = 0f
                while (gy < h) { c.drawLine(0f, gy, w, gy, grid); gy += step }

                val cx = w * 0.5f
                val cy = h * 0.5f
                val pts = cities.mapIndexed { idx, name ->
                    val ang = idx * 2.39996f
                    val rad = (60f + (idx % 5) * 44f) * zoom
                    val px = (cx + cos(ang) * rad * 1.45f).coerceIn(48f, w - 48f)
                    val py = (cy + sin(ang) * rad * 0.85f).coerceIn(32f, h - 32f)
                    Triple(name, px, py)
                }
                for (i in 0 until pts.size - 1) {
                    val (_, x0, y0) = pts[i]
                    val (_, x1, y1) = pts[i + 1]
                    if (i % 3 == 0) {
                        c.drawLine(x0, y0, x1, y1, hwyBorder)
                        c.drawLine(x0, y0, x1, y1, hwy)
                    } else {
                        c.drawLine(x0, y0, x1, y1, local)
                    }
                }
                val startPt = pts.firstOrNull { it.first == selectedCity } ?: pts.firstOrNull()
                val destPt = pts.firstOrNull { it.first == pickedCity }
                if (startPt != null && destPt != null && startPt.first != destPt.first) {
                    c.drawLine(startPt.second, startPt.third, destPt.second, destPt.third, route)
                }
                for ((name, px, py) in pts) {
                    val isSel = name == pickedCity
                    c.drawCircle(px, py, if (isSel) 7f else 4.5f, if (isSel) pinSel else pin)
                    val nice = name.replace('_', ' ').split(' ').joinToString(" ") { w2 -> w2.replaceFirstChar { it.uppercase() } }
                    c.drawText(nice, px + 9f, py + 5f, if (isSel) txtSel else txt)
                }
            }
        }

        val mapWrap = FrameLayout(ctx).apply {
            layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, dp(ctx, 210))
            addView(mapCanvas, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
            addView(LinearLayout(ctx).apply {
                orientation = LinearLayout.VERTICAL
                layoutParams = FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.TOP or Gravity.END).apply {
                    topMargin = dp(ctx, 8); marginEnd = dp(ctx, 8)
                }
                addView(Button(ctx).apply {
                    text = "+"
                    setTextColor(COLOR_TEXT)
                    setBackgroundResource(R.drawable.ats_btn_glass)
                    layoutParams = LinearLayout.LayoutParams(dp(ctx, 36), dp(ctx, 34)).apply { bottomMargin = dp(ctx, 4) }
                    setOnClickListener { zoom = (zoom * 1.2f).coerceAtMost(2.2f); mapCanvas.invalidate() }
                })
                addView(Button(ctx).apply {
                    text = "−"
                    setTextColor(COLOR_TEXT)
                    setBackgroundResource(R.drawable.ats_btn_glass)
                    layoutParams = LinearLayout.LayoutParams(dp(ctx, 36), dp(ctx, 34))
                    setOnClickListener { zoom = (zoom / 1.2f).coerceAtLeast(0.6f); mapCanvas.invalidate() }
                })
            })
        }
        container.addView(mapWrap)

        val cityBar = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            setPadding(0, dp(ctx, 8), 0, dp(ctx, 4))
        }
        val cityBtns = mutableListOf<Pair<String, View>>()
        for (cName in cities) {
            val nice = cName.replace('_', ' ').split(' ').joinToString(" ") { w2 -> w2.replaceFirstChar { it.uppercase() } }
            val b = TextView(ctx).apply {
                text = nice
                textSize = 11f
                setTextColor(if (cName == pickedCity) COLOR_DARK_TEXT else COLOR_TEXT)
                setBackgroundResource(if (cName == pickedCity) R.drawable.ats_btn_amber else R.drawable.ats_btn_glass)
                setPadding(dp(ctx, 12), dp(ctx, 6), dp(ctx, 12), dp(ctx, 6))
                layoutParams = LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginEnd = dp(ctx, 6) }
                setOnClickListener {
                    pickedCity = cName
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
        container.addView(makeDivider(ctx))
        container.addView(makeActionBar(ctx, secondaryText = "BACK", onSecondary = onBack, primaryText = "FAST TRAVEL", onPrimary = {
            onFastTravel(pickedCity)
        }))
    }
}
