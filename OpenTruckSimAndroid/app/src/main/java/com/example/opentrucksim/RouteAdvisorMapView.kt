package com.example.opentrucksim

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.util.AttributeSet
import android.view.View
import kotlin.math.cos
import kotlin.math.sin

/**
 * Live 2D ATS Route Advisor GPS minimap rendered from loaded sector road segments,
 * rotated to truck heading with a red active-route hint and player chevron.
 */
class RouteAdvisorMapView @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null,
    defStyleAttr: Int = 0
) : View(context, attrs, defStyleAttr) {

    private val bgPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#464438")
        style = Paint.Style.FILL
    }
    private val gridPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#525042")
        strokeWidth = 1f
    }
    private val roadBorderPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#24231E")
        strokeWidth = 7f
        strokeCap = Paint.Cap.ROUND
    }
    private val highwayBorderPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#24231E")
        strokeWidth = 9.5f
        strokeCap = Paint.Cap.ROUND
    }
    private val highwayFillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#EEB834")
        strokeWidth = 5.5f
        strokeCap = Paint.Cap.ROUND
    }
    private val roadFillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#AAA89E")
        strokeWidth = 3.2f
        strokeCap = Paint.Cap.ROUND
    }
    private val routeBorderPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#320C0A")
        strokeWidth = 7.2f
        strokeCap = Paint.Cap.ROUND
    }
    private val routePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#E42A22")
        strokeWidth = 4.6f
        strokeCap = Paint.Cap.ROUND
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
        textSize = 20f
        isFakeBoldText = true
    }

    private val chevron = Path()
    private val limitDst = android.graphics.RectF()
    private var limitSignBitmap: android.graphics.Bitmap? = null
    private var yawDeg: Float = 0f
    private var hasJob: Boolean = false
    private var segs: FloatArray = FloatArray(0) // [x0,z0,x1,z1,...] relative to truck

    fun setLimitSignBitmap(bmp: android.graphics.Bitmap?) {
        limitSignBitmap = bmp
        postInvalidate()
    }

    fun updateMap(payload: String, activeJob: Boolean) {
        hasJob = activeJob
        val bar = payload.indexOf('|')
        if (bar <= 0) return
        val hdr = payload.substring(0, bar).split(',')
        if (hdr.size >= 3) {
            yawDeg = hdr[2].toFloatOrNull() ?: yawDeg
        }
        val body = payload.substring(bar + 1)
        if (body.isEmpty()) {
            segs = FloatArray(0)
        } else {
            val parts = body.split(';')
            val buf = FloatArray(parts.size * 4)
            var n = 0
            for (p in parts) {
                val c = p.split(',')
                if (c.size == 4) {
                    val x0 = c[0].toFloatOrNull() ?: continue
                    val z0 = c[1].toFloatOrNull() ?: continue
                    val x1 = c[2].toFloatOrNull() ?: continue
                    val z1 = c[3].toFloatOrNull() ?: continue
                    buf[n++] = x0
                    buf[n++] = z0
                    buf[n++] = x1
                    buf[n++] = z1
                }
            }
            segs = buf.copyOf(n)
        }
        postInvalidate()
    }

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val w = width.toFloat()
        val h = height.toFloat()
        canvas.drawRect(0f, 0f, w, h, bgPaint)

        // Subtle warm olive radar grid
        canvas.drawLine(0f, h * 0.5f, w, h * 0.5f, gridPaint)
        canvas.drawLine(w * 0.5f, 0f, w * 0.5f, h, gridPaint)

        val cx = w * 0.5f
        val cy = h * 0.66f
        val scale = (minOf(w, h) / 420f).coerceAtLeast(0.18f)
        val rad = Math.toRadians(yawDeg.toDouble())
        val cosY = cos(rad).toFloat()
        val sinY = sin(rad).toFloat()

        // Rotate world (dx, dz) so truck heading points straight UP on screen.
        fun toX(dx: Float, dz: Float): Float = cx + (dx * cosY + dz * sinY) * scale
        fun toY(dx: Float, dz: Float): Float = cy + (-dx * sinY + dz * cosY) * scale

        // Pass 1: darker outlines underneath local roads & highways
        var i = 0
        while (i + 3 < segs.size) {
            val sx0 = toX(segs[i], segs[i + 1])
            val sy0 = toY(segs[i], segs[i + 1])
            val sx1 = toX(segs[i + 2], segs[i + 3])
            val sy1 = toY(segs[i + 2], segs[i + 3])
            val len = kotlin.math.hypot(segs[i + 2] - segs[i], segs[i + 3] - segs[i + 1])
            canvas.drawLine(sx0, sy0, sx1, sy1, if (len >= 90f) highwayBorderPaint else roadBorderPaint)
            i += 4
        }
        // Pass 2: light-grey local roads
        i = 0
        while (i + 3 < segs.size) {
            val len = kotlin.math.hypot(segs[i + 2] - segs[i], segs[i + 3] - segs[i + 1])
            if (len < 90f) {
                canvas.drawLine(
                    toX(segs[i], segs[i + 1]),
                    toY(segs[i], segs[i + 1]),
                    toX(segs[i + 2], segs[i + 3]),
                    toY(segs[i + 2], segs[i + 3]),
                    roadFillPaint
                )
            }
            i += 4
        }
        // Pass 3: amber/gold interstate highways on top of local roads
        i = 0
        while (i + 3 < segs.size) {
            val len = kotlin.math.hypot(segs[i + 2] - segs[i], segs[i + 3] - segs[i + 1])
            if (len >= 90f) {
                canvas.drawLine(
                    toX(segs[i], segs[i + 1]),
                    toY(segs[i], segs[i + 1]),
                    toX(segs[i + 2], segs[i + 3]),
                    toY(segs[i + 2], segs[i + 3]),
                    highwayFillPaint
                )
            }
            i += 4
        }

        // Bold crisp red GPS route highlight with dark outline when a job is active
        if (hasJob) {
            canvas.drawLine(cx, cy, cx, 10f, routeBorderPaint)
            canvas.drawLine(cx, cy, cx, 10f, routePaint)
        }

        // High-contrast player truck chevron centered
        chevron.reset()
        chevron.moveTo(cx, cy - 11f)
        chevron.lineTo(cx + 8f, cy + 9f)
        chevron.lineTo(cx, cy + 4f)
        chevron.lineTo(cx - 8f, cy + 9f)
        chevron.close()
        canvas.drawPath(chevron, arrowPaint)
        canvas.drawPath(chevron, arrowOutline)

        // ATS speed limit sign (real decoded /material/ui/adviser/limit_sign.mat sprite if available)
        val sw = 30f
        val sh = 34f
        val sx = w - sw - 6f
        val sy = 6f
        val signBmp = limitSignBitmap
        if (signBmp != null) {
            limitDst.set(sx, sy, sx + sw, sy + sh)
            canvas.drawBitmap(signBmp, null, limitDst, null)
        } else {
            canvas.drawRoundRect(sx, sy, sx + sw, sy + sh, 4f, 4f, speedBgPaint)
            canvas.drawRoundRect(sx, sy, sx + sw, sy + sh, 4f, 4f, speedBorderPaint)
        }
        canvas.drawText("55", sx + sw * 0.5f, sy + sh * 0.72f, speedTextPaint)
    }
}
