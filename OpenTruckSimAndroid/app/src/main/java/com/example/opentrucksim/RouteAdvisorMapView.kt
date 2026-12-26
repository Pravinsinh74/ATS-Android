package com.example.opentrucksim

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.util.AttributeSet
import android.view.View
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.sin

/**
 * Live 2D PC-style ATS 1.32 Route Advisor GPS minimap rendered from connected curved Hermite
 * road splines, prefab PPD nav_curves / map_points edges, intersection pads, and real map icons.
 */
class RouteAdvisorMapView @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null,
    defStyleAttr: Int = 0
) : View(context, attrs, defStyleAttr) {

    private class Poly(val kind: Int, val pts: FloatArray) // [x0,z0,x1,z1,...] relative to truck
    private class Pad(val cx: Float, val cz: Float, val radius: Float)
    private class Marker(val kind: Char, val x: Float, val z: Float, val label: String)

    private val bgPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#474538")
        style = Paint.Style.FILL
    }
    private val terrainShadePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#3E3C30")
        style = Paint.Style.FILL
    }
    private val gridPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#2A5E5B49")
        strokeWidth = 1f
    }
    private val padFillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#3A382E")
        style = Paint.Style.FILL
    }
    private val padEdgePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#23221C")
        strokeWidth = 1.5f
        style = Paint.Style.STROKE
    }
    private val outlineLocalPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#1D1C17")
        strokeWidth = 7.6f
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
        style = Paint.Style.STROKE
    }
    private val outlineHwyPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#1D1C17")
        strokeWidth = 10.6f
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
        style = Paint.Style.STROKE
    }
    private val outlineIntPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#1D1C17")
        strokeWidth = 13.0f
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
        style = Paint.Style.STROKE
    }
    private val prefabFillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#8E8C83")
        strokeWidth = 4.2f
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
        style = Paint.Style.STROKE
    }
    private val localFillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#9C9A90")
        strokeWidth = 4.0f
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
        style = Paint.Style.STROKE
    }
    private val hwyFillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#EEB834")
        strokeWidth = 6.2f
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
        style = Paint.Style.STROKE
    }
    private val intFillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#F5C84B")
        strokeWidth = 8.4f
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
        style = Paint.Style.STROKE
    }
    private val routeBorderPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#350A08")
        strokeWidth = 7.4f
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
        style = Paint.Style.STROKE
    }
    private val routePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#E42A22")
        strokeWidth = 4.6f
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
        style = Paint.Style.STROKE
    }
    private val arrowPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#F5FAFF")
        style = Paint.Style.FILL
    }
    private val arrowOutline = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#121418")
        strokeWidth = 2.4f
        style = Paint.Style.STROKE
    }
    private val markerBgPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.FILL
    }
    private val markerRimPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#181A1F")
        strokeWidth = 1.6f
        style = Paint.Style.STROKE
    }
    private val markerGlyphPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.WHITE
        textAlign = Paint.Align.CENTER
        textSize = 9.5f
        isFakeBoldText = true
    }
    private val cityLabelPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#F2F4F8")
        textSize = 11f
        isFakeBoldText = true
        setShadowLayer(2.5f, 0f, 1f, Color.BLACK)
    }
    private val speedBgPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.WHITE
        style = Paint.Style.FILL
    }
    private val speedBorderPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#222222")
        strokeWidth = 2f
        style = Paint.Style.STROKE
    }
    private val speedTextPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.BLACK
        textAlign = Paint.Align.CENTER
        textSize = 19f
        isFakeBoldText = true
    }
    private val innerBevelPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#55A0A8B8")
        strokeWidth = 2f
        style = Paint.Style.STROKE
    }

    private val workPath = Path()
    private val chevron = Path()
    private val dstRect = RectF()
    private var limitSignBitmap: Bitmap? = null
    private var playerArrowBitmap: Bitmap? = null
    private var yawDeg: Float = 0f
    private var hasJob: Boolean = false
    private var zoomFactor: Float = 1.0f

    private var polys: List<Poly> = emptyList()
    private var pads: List<Pad> = emptyList()
    private var markers: List<Marker> = emptyList()

    fun setLimitSignBitmap(bmp: Bitmap?) {
        limitSignBitmap = bmp
        postInvalidate()
    }

    fun setPlayerArrowBitmap(bmp: Bitmap?) {
        playerArrowBitmap = bmp
        postInvalidate()
    }

    fun cycleZoom(): String {
        zoomFactor = when {
            zoomFactor < 1.2f -> 1.75f
            zoomFactor > 1.3f -> 0.6f
            else -> 1.0f
        }
        postInvalidate()
        return when {
            zoomFactor > 1.3f -> "+"
            zoomFactor < 0.8f -> "−"
            else -> "1x"
        }
    }

    fun updateMap(payload: String, activeJob: Boolean) {
        hasJob = activeJob
        if (payload.isEmpty()) return
        val sections = payload.split('|')
        if (sections.isEmpty()) return
        val hdr = sections[0].split(',')
        if (hdr.size >= 3) {
            yawDeg = hdr[2].toFloatOrNull() ?: yawDeg
        }

        val nextPolys = ArrayList<Poly>()
        val nextPads = ArrayList<Pad>()
        val nextMarkers = ArrayList<Marker>()

        if (sections.size == 2 && !sections[1].contains(':')) {
            // Backwards-compatible fallback for raw `x0,z0,x1,z1;...`.
            for (seg in sections[1].split(';')) {
                val c = seg.split(',')
                if (c.size == 4) {
                    val pts = FloatArray(4) { i -> c[i].toFloatOrNull() ?: 0f }
                    nextPolys.add(Poly(1, pts))
                }
            }
        } else {
            for (sIdx in 1 until sections.size) {
                val sec = sections[sIdx]
                when {
                    sec.startsWith("C:") -> {
                        val cols = sec.substring(2).split(',')
                        runCatching {
                            if (cols.isNotEmpty() && cols[0].startsWith("#")) {
                                localFillPaint.color = Color.parseColor(cols[0])
                            }
                            if (cols.size >= 2 && cols[1].startsWith("#")) {
                                hwyFillPaint.color = Color.parseColor(cols[1])
                            }
                            if (cols.size >= 3 && cols[2].startsWith("#")) {
                                routePaint.color = Color.parseColor(cols[2])
                            }
                            if (cols.size >= 4 && cols[3].startsWith("#")) {
                                padFillPaint.color = Color.parseColor(cols[3])
                            }
                        }
                    }
                    sec.startsWith("A:") -> {
                        for (item in sec.substring(2).split(';')) {
                            val c = item.split(',')
                            if (c.size >= 3) {
                                val cx = c[0].toFloatOrNull() ?: continue
                                val cz = c[1].toFloatOrNull() ?: continue
                                val r = (c[2].toFloatOrNull() ?: 12f).coerceIn(8f, 70f)
                                nextPads.add(Pad(cx, cz, r))
                            }
                        }
                    }
                    sec.startsWith("P:") -> {
                        for (item in sec.substring(2).split(';')) {
                            val c = item.split(',')
                            if (c.size >= 4 && c.size % 2 == 0) {
                                val pts = FloatArray(c.size)
                                var ok = true
                                for (k in c.indices) {
                                    val v = c[k].toFloatOrNull()
                                    if (v == null) { ok = false; break }
                                    pts[k] = v
                                }
                                if (ok) nextPolys.add(Poly(0, pts))
                            }
                        }
                    }
                    sec.startsWith("R:") -> {
                        for (item in sec.substring(2).split(';')) {
                            val c = item.split(',')
                            if (c.size >= 5 && (c.size - 1) % 2 == 0) {
                                val kind = c[0].toIntOrNull()?.coerceIn(1, 3) ?: 1
                                val pts = FloatArray(c.size - 1)
                                var ok = true
                                for (k in 1 until c.size) {
                                    val v = c[k].toFloatOrNull()
                                    if (v == null) { ok = false; break }
                                    pts[k - 1] = v
                                }
                                if (ok) nextPolys.add(Poly(kind, pts))
                            }
                        }
                    }
                    sec.startsWith("I:") -> {
                        for (item in sec.substring(2).split(';')) {
                            val c = item.split(',')
                            if (c.size >= 3 && c[0].isNotEmpty()) {
                                val k = c[0][0]
                                val x = c[1].toFloatOrNull() ?: continue
                                val z = c[2].toFloatOrNull() ?: continue
                                val lbl = if (c.size >= 4) c[3] else ""
                                nextMarkers.add(Marker(k, x, z, lbl))
                            }
                        }
                    }
                }
            }
        }

        polys = nextPolys
        pads = nextPads
        markers = nextMarkers
        postInvalidate()
    }

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val w = width.toFloat()
        val h = height.toFloat()
        canvas.drawRect(0f, 0f, w, h, bgPaint)

        // Subtle SCS terrain contours & map coordinate grid
        canvas.drawRect(0f, 0f, w * 0.45f, h * 0.42f, terrainShadePaint)
        canvas.drawRect(w * 0.58f, h * 0.54f, w, h, terrainShadePaint)
        val gStep = 36f
        var gx = gStep
        while (gx < w) { canvas.drawLine(gx, 0f, gx, h, gridPaint); gx += gStep }
        var gy = gStep
        while (gy < h) { canvas.drawLine(0f, gy, w, gy, gridPaint); gy += gStep }

        val cx = w * 0.5f
        val cy = h * 0.68f
        val scale = ((minOf(w, h) / 295f).coerceAtLeast(0.24f)) * zoomFactor
        val rad = Math.toRadians(yawDeg.toDouble())
        val cosY = cos(rad).toFloat()
        val sinY = sin(rad).toFloat()

        fun toX(dx: Float, dz: Float): Float = cx + (dx * cosY + dz * sinY) * scale
        fun toY(dx: Float, dz: Float): Float = cy + (-dx * sinY + dz * cosY) * scale

        fun drawPolyList(filterKind: Int, paint: Paint) {
            for (pl in polys) {
                if (pl.kind != filterKind || pl.pts.size < 4) continue
                workPath.reset()
                workPath.moveTo(toX(pl.pts[0], pl.pts[1]), toY(pl.pts[0], pl.pts[1]))
                var j = 2
                while (j + 1 < pl.pts.size) {
                    workPath.lineTo(toX(pl.pts[j], pl.pts[j + 1]), toY(pl.pts[j], pl.pts[j + 1]))
                    j += 2
                }
                canvas.drawPath(workPath, paint)
            }
        }

        // Layer 1: Prefab intersection / company yard shaded pads
        for (pad in pads) {
            val px = toX(pad.cx, pad.cz)
            val py = toY(pad.cx, pad.cz)
            val pr = (pad.radius * scale).coerceIn(4f, 46f)
            canvas.drawCircle(px, py, pr, padFillPaint)
            canvas.drawCircle(px, py, pr, padEdgePaint)
        }

        // Layer 2: Continuous dark road outlines across prefabs, local roads, highways, and interstates
        drawPolyList(0, outlineLocalPaint)
        drawPolyList(1, outlineLocalPaint)
        drawPolyList(2, outlineHwyPaint)
        drawPolyList(3, outlineIntPaint)

        // Layer 3: Connected fills (prefabs -> local grey -> amber highway -> wide interstate)
        drawPolyList(0, prefabFillPaint)
        drawPolyList(1, localFillPaint)
        drawPolyList(2, hwyFillPaint)
        drawPolyList(3, intFillPaint)

        // Layer 4: Bold red GPS route following the forward connected road spline closest to truck heading
        if (hasJob) {
            val bestRoute = polys
                .filter { it.kind >= 1 && it.pts.size >= 4 }
                .filter { pl ->
                    // Check if spline midpoint lies ahead of the truck (screen y < cy)
                    val m = (pl.pts.size / 4) * 2
                    val my = toY(pl.pts[m], pl.pts[m + 1])
                    my <= cy + 10f
                }
                .minByOrNull { pl ->
                    val m = (pl.pts.size / 4) * 2
                    val mx = toX(pl.pts[m], pl.pts[m + 1])
                    val my = toY(pl.pts[m], pl.pts[m + 1])
                    hypot(mx - cx, (my - (cy - 36f)) * 0.65f)
                }
            if (bestRoute != null) {
                workPath.reset()
                workPath.moveTo(toX(bestRoute.pts[0], bestRoute.pts[1]), toY(bestRoute.pts[0], bestRoute.pts[1]))
                var j = 2
                while (j + 1 < bestRoute.pts.size) {
                    workPath.lineTo(toX(bestRoute.pts[j], bestRoute.pts[j + 1]), toY(bestRoute.pts[j], bestRoute.pts[j + 1]))
                    j += 2
                }
                canvas.drawPath(workPath, routeBorderPaint)
                canvas.drawPath(workPath, routePaint)
            } else {
                canvas.drawLine(cx, cy, cx, 12f, routeBorderPaint)
                canvas.drawLine(cx, cy, cx, 12f, routePaint)
            }
        }

        // Layer 5: SCS map icons (fuel, service, company, dealer, parking) and city labels
        for (m in markers) {
            val mx = toX(m.x, m.z)
            val my = toY(m.x, m.z)
            if (mx < -12f || mx > w + 12f || my < -12f || my > h + 12f) continue
            when (m.kind) {
                'T' -> if (m.label.isNotEmpty()) {
                    canvas.drawText(m.label, mx.coerceIn(6f, w - 58f), my.coerceIn(13f, h - 6f), cityLabelPaint)
                }
                'g' -> {
                    markerBgPaint.color = Color.parseColor("#4CAF50")
                    canvas.drawCircle(mx, my, 5.5f, markerBgPaint)
                    canvas.drawCircle(mx, my, 5.5f, markerRimPaint)
                    canvas.drawText("F", mx, my + 3.3f, markerGlyphPaint)
                }
                's' -> {
                    markerBgPaint.color = Color.parseColor("#3B8EEB")
                    canvas.drawCircle(mx, my, 5.5f, markerBgPaint)
                    canvas.drawCircle(mx, my, 5.5f, markerRimPaint)
                    canvas.drawText("S", mx, my + 3.3f, markerGlyphPaint)
                }
                'c' -> {
                    markerBgPaint.color = Color.parseColor("#E5931D")
                    canvas.drawRect(mx - 4.5f, my - 4.5f, mx + 4.5f, my + 4.5f, markerBgPaint)
                    canvas.drawRect(mx - 4.5f, my - 4.5f, mx + 4.5f, my + 4.5f, markerRimPaint)
                }
                'd', 'p' -> {
                    markerBgPaint.color = if (m.kind == 'd') Color.parseColor("#D1543A") else Color.parseColor("#396EB8")
                    canvas.drawCircle(mx, my, 5.0f, markerBgPaint)
                    canvas.drawCircle(mx, my, 5.0f, markerRimPaint)
                    canvas.drawText(if (m.kind == 'd') "D" else "P", mx, my + 3.1f, markerGlyphPaint)
                }
            }
        }

        // Layer 6: Player arrow (real base.scs /material/ui/map/player.mat sprite when extracted)
        val pBmp = playerArrowBitmap
        if (pBmp != null) {
            dstRect.set(cx - 10f, cy - 10f, cx + 10f, cy + 10f)
            canvas.drawBitmap(pBmp, null, dstRect, null)
        } else {
            chevron.reset()
            chevron.moveTo(cx, cy - 10f)
            chevron.lineTo(cx + 7f, cy + 8f)
            chevron.lineTo(cx, cy + 3.5f)
            chevron.lineTo(cx - 7f, cy + 8f)
            chevron.close()
            canvas.drawPath(chevron, arrowPaint)
            canvas.drawPath(chevron, arrowOutline)
        }

        // Layer 7: ATS speed limit sign (real decoded /material/ui/adviser/limit_sign.mat sprite if available)
        val sw = 28f
        val sh = 32f
        val sx = w - sw - 5f
        val sy = 5f
        val signBmp = limitSignBitmap
        if (signBmp != null) {
            dstRect.set(sx, sy, sx + sw, sy + sh)
            canvas.drawBitmap(signBmp, null, dstRect, null)
        } else {
            canvas.drawRoundRect(sx, sy, sx + sw, sy + sh, 4f, 4f, speedBgPaint)
            canvas.drawRoundRect(sx, sy, sx + sw, sy + sh, 4f, 4f, speedBorderPaint)
        }
        canvas.drawText("55", sx + sw * 0.5f, sy + sh * 0.72f, speedTextPaint)

        // Subtle inner bevel border
        canvas.drawRect(1f, 1f, w - 1f, h - 1f, innerBevelPaint)
    }
}
