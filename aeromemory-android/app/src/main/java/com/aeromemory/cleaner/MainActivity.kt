package com.aeromemory.cleaner

import android.Manifest
import android.annotation.SuppressLint
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.view.ViewGroup
import android.webkit.JavascriptInterface
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.appcompat.app.AppCompatActivity
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import androidx.webkit.WebViewAssetLoader
import org.json.JSONArray
import org.json.JSONObject

class MainActivity : AppCompatActivity() {

    private lateinit var webView: WebView

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        requestNotificationPermissionIfNeeded()

        val assetLoader = WebViewAssetLoader.Builder()
            .addPathHandler("/assets/", WebViewAssetLoader.AssetsPathHandler(this))
            .build()

        webView = WebView(this).apply {
            setBackgroundColor(0xFF0C0E14.toInt())
            settings.javaScriptEnabled = true
            settings.domStorageEnabled = true
            settings.allowFileAccess = false
            settings.allowContentAccess = false
            addJavascriptInterface(AeroBridge(applicationContext), "AeroBridge")
            webViewClient = object : WebViewClient() {
                override fun shouldOverrideUrlLoading(
                    view: WebView,
                    request: WebResourceRequest
                ): Boolean {
                    val url = request.url.toString()
                    return !url.startsWith("https://appassets.androidplatform.net/assets/")
                }

                override fun shouldInterceptRequest(
                    view: WebView,
                    request: WebResourceRequest
                ): WebResourceResponse? {
                    return assetLoader.shouldInterceptRequest(request.url)
                }
            }
        }

        setContentView(webView)
        webView.loadUrl("https://appassets.androidplatform.net/assets/www/index.html")
    }

    private fun requestNotificationPermissionIfNeeded() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            val granted = ContextCompat.checkSelfPermission(
                this,
                Manifest.permission.POST_NOTIFICATIONS
            ) == PackageManager.PERMISSION_GRANTED
            if (!granted) {
                ActivityCompat.requestPermissions(
                    this,
                    arrayOf(Manifest.permission.POST_NOTIFICATIONS),
                    100
                )
            }
        }
    }

    override fun onPause() {
        webView.onPause()
        super.onPause()
    }

    override fun onResume() {
        super.onResume()
        webView.onResume()
    }

    override fun onDestroy() {
        webView.removeJavascriptInterface("AeroBridge")
        (webView.parent as? ViewGroup)?.removeView(webView)
        webView.destroy()
        super.onDestroy()
    }

    inner class AeroBridge(private val appCtx: Context) {

        @JavascriptInterface
        fun getMemoryStatus(): String {
            return MemoryEngine.queryMemory(appCtx).toJson().toString()
        }

        @JavascriptInterface
        fun getTopApps(limit: Int): String {
            return MemoryEngine.getTopAppsJson(appCtx, limit.coerceIn(1, 30))
        }

        @JavascriptInterface
        fun requestUsagePermission() {
            runOnUiThread {
                try {
                    startActivity(Intent(Settings.ACTION_USAGE_ACCESS_SETTINGS))
                } catch (_: Exception) {
                }
            }
        }

        @JavascriptInterface
        fun openAppInfo(packageName: String) {
            if (!packageName.matches(Regex("^[a-zA-Z0-9._]+$"))) return
            runOnUiThread {
                try {
                    val intent = Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS).apply {
                        data = android.net.Uri.parse("package:$packageName")
                    }
                    startActivity(intent)
                } catch (_: Exception) {
                }
            }
        }

        @JavascriptInterface
        fun cleanMemory(optionsJson: String): String {
            val saved = SettingsStore.load(appCtx)
            return try {
                val obj = JSONObject(optionsJson)
                val cleanBg = obj.optBoolean("clean_background_apps", saved.cleanBackgroundApps)
                val cleanHeap = obj.optBoolean("clean_runtime_heap", saved.cleanRuntimeHeap)
                val arr = obj.optJSONArray("excluded_packages")
                val excluded = if (arr != null) {
                    buildList {
                        for (i in 0 until arr.length()) {
                            val p = arr.optString(i).trim()
                            if (p.isNotEmpty()) add(p)
                        }
                    }
                } else {
                    saved.excludedPackages
                }
                MemoryEngine.executeClean(
                    context = appCtx,
                    cleanBackgroundApps = cleanBg,
                    cleanRuntimeHeap = cleanHeap,
                    excludedPackages = excluded,
                    notify = saved.notifyAfterClean
                ).toString()
            } catch (_: Exception) {
                MemoryEngine.executeClean(
                    context = appCtx,
                    cleanBackgroundApps = saved.cleanBackgroundApps,
                    cleanRuntimeHeap = saved.cleanRuntimeHeap,
                    excludedPackages = saved.excludedPackages,
                    notify = saved.notifyAfterClean
                ).toString()
            }
        }

        @JavascriptInterface
        fun getSettings(): String {
            return SettingsStore.toJson(SettingsStore.load(appCtx))
        }

        @JavascriptInterface
        fun saveSettings(settingsJson: String): String {
            return try {
                val prev = SettingsStore.load(appCtx)
                val obj = JSONObject(settingsJson)
                val arr = obj.optJSONArray("excluded_packages") ?: JSONArray()
                val excluded = buildList {
                    for (i in 0 until arr.length()) {
                        val p = arr.optString(i).trim()
                        if (p.isNotEmpty()) add(p)
                    }
                }
                val newSettings = AppSettings(
                    autoIntervalEnabled = obj.optBoolean("auto_interval_enabled", false),
                    autoIntervalMinutes = obj.optInt("auto_interval_minutes", 60).coerceIn(15, 240),
                    autoThresholdEnabled = obj.optBoolean("auto_threshold_enabled", false),
                    autoThresholdFreePercent = obj.optInt("auto_threshold_free_percent", 15).coerceIn(5, 40),
                    cleanBackgroundApps = obj.optBoolean("clean_background_apps", true),
                    cleanRuntimeHeap = obj.optBoolean("clean_runtime_heap", true),
                    notifyAfterClean = obj.optBoolean("notify_after_clean", true),
                    acceptedAgreement = obj.optBoolean("accepted_agreement", false),
                    excludedPackages = excluded
                )
                SettingsStore.save(appCtx, newSettings)
                if (prev.autoIntervalEnabled != newSettings.autoIntervalEnabled ||
                    prev.autoIntervalMinutes != newSettings.autoIntervalMinutes ||
                    prev.autoThresholdEnabled != newSettings.autoThresholdEnabled ||
                    prev.autoThresholdFreePercent != newSettings.autoThresholdFreePercent
                ) {
                    AutoPilotWorker.syncSchedule(appCtx, newSettings)
                }
                SettingsStore.toJson(newSettings)
            } catch (_: Exception) {
                SettingsStore.toJson(SettingsStore.load(appCtx))
            }
        }
    }
}
