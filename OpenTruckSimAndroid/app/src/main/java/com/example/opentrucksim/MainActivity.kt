package com.example.opentrucksim

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Environment
import android.provider.DocumentsContract
import android.provider.Settings
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.widget.Button
import android.widget.EditText
import android.widget.TextView
import android.widget.Toast
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity
import java.io.File
import java.util.concurrent.Executors

class MainActivity : AppCompatActivity(), SurfaceHolder.Callback {

    private val bridge = OtsNativeBridge()
    private val worker = Executors.newSingleThreadExecutor()

    private lateinit var vulkanStatus: TextView
    private lateinit var bcStatus: TextView
    private lateinit var rendererTestStatus: TextView
    private lateinit var gameStatus: TextView
    private lateinit var formatStatus: TextView
    private lateinit var pathInput: EditText
    private var activeSurface: SurfaceHolder? = null
    private var surfaceWidth = 1280
    private var surfaceHeight = 720

    private val prefs by lazy { getSharedPreferences("ots_prefs", MODE_PRIVATE) }

    private val folderPicker = registerForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
        if (uri == null) return@registerForActivityResult
        try {
            try {
                contentResolver.takePersistableUriPermission(
                    uri,
                    Intent.FLAG_GRANT_READ_URI_PERMISSION
                )
            } catch (_: Throwable) {
                // Some OEM document providers do not support persistable permissions.
            }
            val resolved = resolveTreeUriToPath(uri)
            if (resolved != null) {
                pathInput.setText(resolved)
                prefs.edit().putString(KEY_GAME_DIR, resolved).apply()
                runGameDirScan()
            } else {
                gameStatus.text = getString(R.string.folder_unresolved, uri.toString())
            }
        } catch (t: Throwable) {
            gameStatus.text = "Folder picker error: ${t.javaClass.simpleName}: ${t.message}"
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_main)

        val surfaceView = findViewById<SurfaceView>(R.id.probeSurface)
        surfaceView.holder.addCallback(this)

        vulkanStatus = findViewById(R.id.vulkanStatus)
        bcStatus = findViewById(R.id.bcStatus)
        rendererTestStatus = findViewById(R.id.rendererTestStatus)
        gameStatus = findViewById(R.id.gameStatus)
        formatStatus = findViewById(R.id.formatStatus)
        pathInput = findViewById(R.id.gameDirInput)

        val savedDir = prefs.getString(KEY_GAME_DIR, null)
        if (!savedDir.isNullOrBlank()) {
            pathInput.setText(savedDir)
        }

        findViewById<Button>(R.id.btnRunVulkanProbe).setOnClickListener { runVulkanProbe() }
        findViewById<Button>(R.id.btnTestRenderer).setOnClickListener { runFullRendererTest() }
        findViewById<Button>(R.id.btnChooseFolder).setOnClickListener { launchFolderPicker() }
        findViewById<Button>(R.id.btnScanGameDir).setOnClickListener { runGameDirScan() }
        findViewById<Button>(R.id.btnInspectFormats).setOnClickListener { runFormatInspection() }
        findViewById<Button>(R.id.btnExportFixture).setOnClickListener { runFixtureExport() }
        findViewById<Button>(R.id.btnExportTruckFixture).setOnClickListener { runTruckFixtureExport() }
        findViewById<Button>(R.id.btnExportUiFixture).setOnClickListener { runUiFixtureExport() }
        findViewById<Button>(R.id.btnCopyReport).setOnClickListener { copyInspectorReport() }
        findViewById<Button>(R.id.btnLaunchWorld).setOnClickListener { launchWorld() }
        findViewById<Button>(R.id.btnGrantStorage).setOnClickListener { openStorageSettings() }

        if (bridge.ensureLoaded()) {
            runBcSelfTest()
        } else {
            bcStatus.text = "Native load failed: ${bridge.loadError?.lineSequence()?.firstOrNull() ?: "unknown"}"
        }
    }

    private fun copyInspectorReport() {
        val text = formatStatus.text?.toString().orEmpty()
        if (text.isBlank()) {
            Toast.makeText(this, "No report to copy yet", Toast.LENGTH_SHORT).show()
            return
        }
        val clipboard = getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        clipboard.setPrimaryClip(ClipData.newPlainText("OTS Inspector Report", text))
        Toast.makeText(this, "Report copied", Toast.LENGTH_SHORT).show()
    }

    private fun launchWorld() {
        val dir = pathInput.text.toString().trim()
        if (dir.isNotEmpty()) {
            prefs.edit().putString(KEY_GAME_DIR, dir).apply()
        }
        val intent = Intent(this, WorldActivity::class.java).apply {
            putExtra(WorldActivity.EXTRA_GAME_DIR, dir)
        }
        startActivity(intent)
    }

    private fun launchFolderPicker() {
        try {
            folderPicker.launch(null)
        } catch (t: Throwable) {
            gameStatus.text = "System folder picker unavailable: ${t.javaClass.simpleName}. Paste the folder path above and tap Scan."
            Toast.makeText(this, "System picker unavailable; enter path manually", Toast.LENGTH_LONG).show()
        }
    }

    /**
     * Converts a Storage Access Framework tree URI (from Android's Files app) into a local
     * filesystem path that Rust `std::fs` / `rw-hashfs` can open directly.
     */
    private fun resolveTreeUriToPath(treeUri: Uri): String? {
        val docId = try {
            DocumentsContract.getTreeDocumentId(treeUri)
        } catch (_: IllegalArgumentException) {
            return null
        }

        // Only local storage documents can be memory-mapped directly by rw-hashfs.
        if (treeUri.authority != "com.android.externalstorage.documents") {
            return null
        }

        val split = docId.split(":", limit = 2)
        val volume = split[0]
        val relative = if (split.size > 1) split[1].trimStart('/') else ""

        return if (volume.equals("primary", ignoreCase = true)) {
            val base = Environment.getExternalStorageDirectory().absolutePath
            if (relative.isEmpty()) base else "$base/$relative"
        } else {
            val candidate = File("/storage/$volume", relative)
            if (candidate.exists()) {
                candidate.absolutePath
            } else {
                "/storage/$volume" + if (relative.isEmpty()) "" else "/$relative"
            }
        }
    }

    private fun runBcSelfTest() {
        worker.execute {
            val result = bridge.nativeBcSelfTest()
            runOnUiThread {
                bcStatus.text = if (result == "BC1_DECODE_OK") {
                    getString(R.string.bc_ok)
                } else {
                    getString(R.string.bc_fail, result)
                }
            }
        }
    }

    private fun runVulkanProbe() {
        vulkanStatus.text = getString(R.string.probing_vulkan)
        val surface = activeSurface?.surface
        worker.execute {
            val raw = bridge.nativeProbeVulkan(surface)
            val formatted = formatVulkanReport(raw)
            runOnUiThread {
                vulkanStatus.text = formatted
            }
        }
    }

    private fun runFullRendererTest() {
        rendererTestStatus.text = getString(R.string.renderer_testing)
        val surface = activeSurface?.surface
        val w = surfaceWidth.coerceIn(320, 1280)
        val h = surfaceHeight.coerceIn(180, 720)
        worker.execute {
            val raw = bridge.nativeTestFullRenderer(surface, w, h)
            val parts = raw.split("|")
            val formatted = when {
                parts.firstOrNull() == "OK" && parts.size >= 5 -> {
                    "PASS: ${parts[1]}\n${parts[2]}\nBC: ${parts[3]}\n${parts[4]}"
                }
                parts.firstOrNull() == "RENDERER_FAIL" -> {
                    "FAIL:\n${parts.drop(1).joinToString("|")}"
                }
                else -> raw
            }
            runOnUiThread {
                rendererTestStatus.text = formatted
            }
        }
    }

    private fun runFormatInspection() {
        val dir = pathInput.text.toString().trim()
        formatStatus.text = getString(R.string.formats_inspecting)
        worker.execute {
            val raw = bridge.nativeInspectFormats(dir)
            runOnUiThread {
                formatStatus.text = raw
            }
        }
    }

    private fun runFixtureExport() {
        val dir = pathInput.text.toString().trim()
        val fallback = (getExternalFilesDir(null) ?: filesDir).absolutePath
        formatStatus.text = "Exporting 1-sector ATS 1.32 fixture zip..."
        worker.execute {
            val raw = bridge.nativeExportFixture(dir, fallback)
            val display = when {
                raw.startsWith("OK|") -> raw.removePrefix("OK|")
                raw.startsWith("ERROR|") -> "EXPORT FAILED:\n${raw.removePrefix("ERROR|")}"
                else -> raw
            }
            runOnUiThread {
                formatStatus.text = display
            }
        }
    }

    private fun runTruckFixtureExport() {
        val dir = pathInput.text.toString().trim()
        val fallback = (getExternalFilesDir(null) ?: filesDir).absolutePath
        formatStatus.text = "Exporting ATS 1.32 Kenworth W900 + wheels fixture zip..."
        worker.execute {
            val raw = bridge.nativeExportTruckFixture(dir, fallback)
            val display = when {
                raw.startsWith("OK|") -> raw.removePrefix("OK|")
                raw.startsWith("ERROR|") -> "TRUCK EXPORT FAILED:\n${raw.removePrefix("ERROR|")}"
                else -> raw
            }
            runOnUiThread {
                formatStatus.text = display
            }
        }
    }

    private fun runUiFixtureExport() {
        val dir = pathInput.text.toString().trim()
        val fallback = (getExternalFilesDir(null) ?: filesDir).absolutePath
        formatStatus.text = "Exporting ATS 1.32 UI fixture zip (Deflate, <7.5 MB)..."
        worker.execute {
            val raw = bridge.nativeExportUiFixture(dir, fallback)
            val display = when {
                raw.startsWith("OK|") -> raw.removePrefix("OK|")
                raw.startsWith("ERROR|") -> "UI EXPORT FAILED:\n${raw.removePrefix("ERROR|")}"
                else -> raw
            }
            runOnUiThread {
                formatStatus.text = display
            }
        }
    }

    private fun formatVulkanReport(raw: String): String {
        val parts = raw.split("|")
        return when {
            parts.firstOrNull() == "OK" && parts.size >= 9 -> {
                buildString {
                    appendLine("GPU: ${parts[1]}")
                    appendLine("API: ${parts[2]}")
                    appendLine("BC1-BC7 Textures: ${parts[3]}")
                    appendLine("Mesh Shaders: ${parts[4]}")
                    appendLine("Bindless Texture Limit: ${parts[5]}")
                    appendLine("Update-After-Bind: ${parts[6]}")
                    appendLine("Sparse Residency: ${parts[7]}")
                    append("Android Surface: ${parts[8]}")
                }
            }
            parts.firstOrNull() == "VULKAN_ERROR" -> {
                "Vulkan 1.3 Init Error:\n${parts.drop(1).joinToString("|")}"
            }
            else -> raw
        }
    }

    private fun runGameDirScan() {
        val dir = pathInput.text.toString().trim()
        if (dir.isNotEmpty()) {
            prefs.edit().putString(KEY_GAME_DIR, dir).apply()
        }
        gameStatus.text = getString(R.string.scanning_dir, dir)
        worker.execute {
            val raw = bridge.nativeProbeGameDir(dir)
            val parts = raw.split("|")
            val formatted = when {
                parts.firstOrNull() == "OK" && parts.size >= 4 -> {
                    buildString {
                        appendLine("Folder: $dir")
                        appendLine("Detected: ${parts[1]}")
                        if (parts.size >= 5) {
                            appendLine("Format: ${parts[4]}")
                        }
                        appendLine("City defs found: ${parts[2]}")
                        append("Sample cities: ${parts[3]}")
                    }
                }
                parts.firstOrNull() == "DIR_ERROR" -> {
                    val detail = parts.drop(1).joinToString("|")
                    if (detail.contains("Permission denied", ignoreCase = true)) {
                        "Archive Scan:\n$detail\n\nTap 'Storage Access' to allow reading this folder."
                    } else {
                        "Archive Scan:\n$detail"
                    }
                }
                else -> raw
            }
            runOnUiThread {
                gameStatus.text = formatted
            }
        }
    }

    private fun openStorageSettings() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R && !Environment.isExternalStorageManager()) {
            val intent = Intent(
                Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION,
                Uri.parse("package:$packageName")
            )
            startActivity(intent)
        } else {
            gameStatus.text = getString(R.string.storage_ready)
        }
    }

    override fun surfaceCreated(holder: SurfaceHolder) {
        activeSurface = holder
        runVulkanProbe()
    }

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
        activeSurface = holder
        if (width > 0 && height > 0) {
            surfaceWidth = width
            surfaceHeight = height
        }
    }

    override fun surfaceDestroyed(holder: SurfaceHolder) {
        if (activeSurface == holder) activeSurface = null
    }

    override fun onDestroy() {
        super.onDestroy()
        worker.shutdown()
    }

    companion object {
        private const val KEY_GAME_DIR = "game_dir"
    }
}
