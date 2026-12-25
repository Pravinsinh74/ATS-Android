package com.example.opentrucksim

import android.app.Dialog
import android.content.Context
import android.graphics.Color
import android.graphics.drawable.ColorDrawable
import android.view.Gravity
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.Window
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView

/**
 * Unified ATS 1.32 Settings modal backed by AtsUiKit (no stock AlertDialog or Tap-to-cycle rows).
 */
object SettingsDialog {
    fun show(context: Context, prefs: GamePrefs, onApplied: () -> Unit) {
        val dlg = Dialog(context)
        dlg.requestWindowFeature(Window.FEATURE_NO_TITLE)
        val root = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundResource(R.drawable.ats_panel_bg)
            layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT)
        }
        val header = LinearLayout(context).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setBackgroundColor(Color.parseColor("#E61B1F24"))
            setPadding(AtsUiKit.dp(context, 16), AtsUiKit.dp(context, 10), AtsUiKit.dp(context, 16), AtsUiKit.dp(context, 10))
            addView(TextView(context).apply {
                text = "OPTIONS"
                setTextColor(AtsUiKit.COLOR_TEXT)
                textSize = 14f
                paint.isFakeBoldText = true
            })
        }
        val body = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(AtsUiKit.dp(context, 12), AtsUiKit.dp(context, 8), AtsUiKit.dp(context, 12), AtsUiKit.dp(context, 8))
        }
        AtsUiKit.buildOptionsPanel(
            context,
            body,
            prefs,
            onApply = onApplied,
            onClose = { dlg.dismiss() },
        )
        root.addView(header)
        root.addView(AtsUiKit.makeDivider(context))
        root.addView(ScrollView(context).apply { addView(body) })
        dlg.setContentView(root)
        dlg.window?.setBackgroundDrawable(ColorDrawable(Color.TRANSPARENT))
        dlg.window?.setLayout((context.resources.displayMetrics.widthPixels * 0.92).toInt(), WRAP_CONTENT)
        dlg.show()
    }
}
