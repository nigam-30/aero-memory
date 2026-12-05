package com.aeromemory.cleaner

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject

data class AppSettings(
    val autoIntervalEnabled: Boolean = false,
    val autoIntervalMinutes: Int = 60,
    val autoThresholdEnabled: Boolean = false,
    val autoThresholdFreePercent: Int = 15,
    val cleanBackgroundApps: Boolean = true,
    val cleanRuntimeHeap: Boolean = true,
    val notifyAfterClean: Boolean = true,
    val acceptedAgreement: Boolean = false,
    val excludedPackages: List<String> = emptyList()
)

object SettingsStore {
    private const val PREFS_NAME = "AeroMemoryPrefs"
    private const val KEY_JSON = "settings_json"

    @Synchronized
    fun load(context: Context): AppSettings {
        val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        val raw = prefs.getString(KEY_JSON, null) ?: return AppSettings()
        return try {
            val obj = JSONObject(raw)
            val arr = obj.optJSONArray("excluded_packages") ?: JSONArray()
            val excluded = buildList {
                for (i in 0 until arr.length()) {
                    val pkg = arr.optString(i).trim()
                    if (pkg.isNotEmpty()) add(pkg)
                }
            }
            AppSettings(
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
        } catch (_: Exception) {
            AppSettings()
        }
    }

    @Synchronized
    fun save(context: Context, settings: AppSettings) {
        val obj = JSONObject().apply {
            put("auto_interval_enabled", settings.autoIntervalEnabled)
            put("auto_interval_minutes", settings.autoIntervalMinutes.coerceIn(15, 240))
            put("auto_threshold_enabled", settings.autoThresholdEnabled)
            put("auto_threshold_free_percent", settings.autoThresholdFreePercent.coerceIn(5, 40))
            put("clean_background_apps", settings.cleanBackgroundApps)
            put("clean_runtime_heap", settings.cleanRuntimeHeap)
            put("notify_after_clean", settings.notifyAfterClean)
            put("accepted_agreement", settings.acceptedAgreement)
            put("excluded_packages", JSONArray(settings.excludedPackages))
        }
        context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            .edit()
            .putString(KEY_JSON, obj.toString())
            .apply()
    }

    fun toJson(settings: AppSettings): String {
        return JSONObject().apply {
            put("auto_interval_enabled", settings.autoIntervalEnabled)
            put("auto_interval_minutes", settings.autoIntervalMinutes)
            put("auto_threshold_enabled", settings.autoThresholdEnabled)
            put("auto_threshold_free_percent", settings.autoThresholdFreePercent)
            put("clean_background_apps", settings.cleanBackgroundApps)
            put("clean_runtime_heap", settings.cleanRuntimeHeap)
            put("notify_after_clean", settings.notifyAfterClean)
            put("accepted_agreement", settings.acceptedAgreement)
            put("excluded_packages", JSONArray(settings.excludedPackages))
        }.toString()
    }
}
