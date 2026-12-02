package com.aeromemory.cleaner

import android.app.ActivityManager
import android.app.AppOpsManager
import android.app.usage.UsageStatsManager
import android.content.Context
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.os.Build
import android.os.Process
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

data class MemorySnapshot(
    val totalPhysMb: Long,
    val availPhysMb: Long,
    val usedPhysMb: Long,
    val usedPercent: Int,
    val cachedMb: Long,
    val totalSwapMb: Long,
    val usedSwapMb: Long
) {
    fun toJson(): JSONObject = JSONObject().apply {
        put("total_phys_mb", totalPhysMb)
        put("avail_phys_mb", availPhysMb)
        put("used_phys_mb", usedPhysMb)
        put("used_percent", usedPercent)
        put("cached_mb", cachedMb)
        put("total_swap_mb", totalSwapMb)
        put("used_swap_mb", usedSwapMb)
    }
}

object MemoryEngine {

    private fun readProcMemInfo(): Map<String, Long> {
        val map = mutableMapOf<String, Long>()
        try {
            File("/proc/meminfo").forEachLine { line ->
                val parts = line.split(":")
                if (parts.size == 2) {
                    val key = parts[0].trim()
                    val kb = parts[1].trim().split(Regex("\\s+")).firstOrNull()?.toLongOrNull() ?: 0L
                    map[key] = kb / 1024L
                }
            }
        } catch (_: Exception) {
        }
        return map
    }

    fun queryMemory(context: Context): MemorySnapshot {
        val am = context.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager
        val mi = ActivityManager.MemoryInfo()
        am.getMemoryInfo(mi)

        val totalMb = mi.totalMem / (1024L * 1024L)
        val availMb = mi.availMem / (1024L * 1024L)
        val usedMb = (totalMb - availMb).coerceAtLeast(0L)
        val usedPercent = if (totalMb > 0) ((usedMb * 100) / totalMb).toInt().coerceIn(0, 100) else 0

        val proc = readProcMemInfo()
        val cachedMb = (proc["Cached"] ?: 0L) + (proc["Buffers"] ?: 0L)
        val totalSwapMb = proc["SwapTotal"] ?: 0L
        val freeSwapMb = proc["SwapFree"] ?: 0L
        val usedSwapMb = (totalSwapMb - freeSwapMb).coerceAtLeast(0L)

        return MemorySnapshot(
            totalPhysMb = totalMb,
            availPhysMb = availMb,
            usedPhysMb = usedMb,
            usedPercent = usedPercent,
            cachedMb = cachedMb,
            totalSwapMb = totalSwapMb,
            usedSwapMb = usedSwapMb
        )
    }

    fun hasUsagePermission(context: Context): Boolean {
        val appOps = context.getSystemService(Context.APP_OPS_SERVICE) as AppOpsManager
        val mode = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            appOps.unsafeCheckOpNoThrow(AppOpsManager.OPSTR_GET_USAGE_STATS, Process.myUid(), context.packageName)
        } else {
            @Suppress("DEPRECATION")
            appOps.checkOpNoThrow(AppOpsManager.OPSTR_GET_USAGE_STATS, Process.myUid(), context.packageName)
        }
        return mode == AppOpsManager.MODE_ALLOWED
    }

    fun getTopAppsJson(context: Context, limit: Int): String {
        val pm = context.packageManager
        val hasUsage = hasUsagePermission(context)
        val appsArray = JSONArray()
        val seen = mutableSetOf<String>()

        if (hasUsage) {
            val usm = context.getSystemService(Context.USAGE_STATS_SERVICE) as UsageStatsManager
            val now = System.currentTimeMillis()
            val stats = usm.queryUsageStats(UsageStatsManager.INTERVAL_DAILY, now - 1000L * 60 * 60 * 6, now)
                ?.filter { it.packageName != context.packageName && it.lastTimeUsed > 0 }
                ?.sortedByDescending { it.lastTimeUsed }
                ?: emptyList()

            for (stat in stats) {
                if (appsArray.length() >= limit) break
                if (!seen.add(stat.packageName)) continue
                try {
                    val info = pm.getApplicationInfo(stat.packageName, 0)
                    if ((info.flags and ApplicationInfo.FLAG_SYSTEM) != 0 &&
                        (info.flags and ApplicationInfo.FLAG_UPDATED_SYSTEM_APP) == 0
                    ) {
                        continue
                    }
                    val label = pm.getApplicationLabel(info).toString()
                    val minsAgo = ((now - stat.lastTimeUsed) / 60000L).coerceAtLeast(0L)
                    val tag = if (minsAgo == 0L) "Active now" else "${minsAgo}m ago"
                    appsArray.put(JSONObject().apply {
                        put("package_name", stat.packageName)
                        put("label", label)
                        put("status", tag)
                    })
                } catch (_: PackageManager.NameNotFoundException) {
                }
            }
        }

        // Fallback to installed user apps if UsageStats is empty or not granted
        if (appsArray.length() == 0) {
            val installed = pm.getInstalledApplications(PackageManager.GET_META_DATA)
            for (info in installed) {
                if (appsArray.length() >= limit) break
                if (info.packageName == context.packageName) continue
                if ((info.flags and ApplicationInfo.FLAG_SYSTEM) != 0) continue
                if (!seen.add(info.packageName)) continue
                val label = pm.getApplicationLabel(info).toString()
                appsArray.put(JSONObject().apply {
                    put("package_name", info.packageName)
                    put("label", label)
                    put("status", "Installed")
                })
            }
        }

        return JSONObject().apply {
            put("has_usage_permission", hasUsage)
            put("apps", appsArray)
        }.toString()
    }

    fun getStoppablePackages(context: Context, excludedPackages: List<String>, limit: Int): List<String> {
        val pm = context.packageManager
        val normalizedExcluded = excludedPackages.map { it.trim().lowercase() }.toSet()
        val result = mutableListOf<String>()
        val seen = mutableSetOf<String>()

        if (hasUsagePermission(context)) {
            val usm = context.getSystemService(Context.USAGE_STATS_SERVICE) as UsageStatsManager
            val now = System.currentTimeMillis()
            val stats = usm.queryUsageStats(UsageStatsManager.INTERVAL_DAILY, now - 1000L * 60 * 60 * 6, now)
                ?.filter { it.packageName != context.packageName && it.lastTimeUsed > 0 }
                ?.sortedByDescending { it.lastTimeUsed }
                ?: emptyList()

            for (stat in stats) {
                if (result.size >= limit) break
                val pkg = stat.packageName
                if (normalizedExcluded.contains(pkg.lowercase())) continue
                if (!seen.add(pkg)) continue
                try {
                    val info = pm.getApplicationInfo(pkg, 0)
                    if ((info.flags and ApplicationInfo.FLAG_SYSTEM) != 0 &&
                        (info.flags and ApplicationInfo.FLAG_UPDATED_SYSTEM_APP) == 0
                    ) {
                        continue
                    }
                    result.add(pkg)
                } catch (_: PackageManager.NameNotFoundException) {
                }
            }
        }

        if (result.isEmpty()) {
            val installed = pm.getInstalledApplications(0)
            for (info in installed) {
                if (result.size >= limit) break
                val pkg = info.packageName
                if (pkg == context.packageName) continue
                if (normalizedExcluded.contains(pkg.lowercase())) continue
                if ((info.flags and ApplicationInfo.FLAG_SYSTEM) != 0) continue
                if (!seen.add(pkg)) continue
                result.add(pkg)
            }
        }
        return result
    }

    fun executeClean(
        context: Context,
        cleanBackgroundApps: Boolean,
        cleanRuntimeHeap: Boolean,
        excludedPackages: List<String>,
        notify: Boolean,
        source: String? = null
    ): JSONObject {
        val start = System.currentTimeMillis()
        val before = queryMemory(context)
        val am = context.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager
        val pm = context.packageManager

        val normalizedExcluded = excludedPackages.map { it.trim().lowercase() }.toSet()
        var killedCount = 0

        if (cleanBackgroundApps) {
            val installed = pm.getInstalledApplications(0)
            for (info in installed) {
                val pkg = info.packageName
                if (pkg == context.packageName) continue
                if (normalizedExcluded.contains(pkg.lowercase())) continue
                // Skip core non-updated system apps to avoid OS instability
                if ((info.flags and ApplicationInfo.FLAG_SYSTEM) != 0 &&
                    (info.flags and ApplicationInfo.FLAG_UPDATED_SYSTEM_APP) == 0
                ) {
                    continue
                }
                try {
                    am.killBackgroundProcesses(pkg)
                    killedCount++
                } catch (_: Exception) {
                }
            }
        }

        if (cleanRuntimeHeap) {
            System.gc()
            System.runFinalization()
        }

        try {
            Thread.sleep(150)
        } catch (_: InterruptedException) {
        }

        val after = queryMemory(context)
        val durationMs = (System.currentTimeMillis() - start).coerceAtLeast(1L)
        val freedMb = (after.availPhysMb - before.availPhysMb).coerceAtLeast(0L)

        if (notify) {
            NotificationHelper.showCleanResult(
                context = context,
                freedMb = freedMb,
                killedApps = killedCount,
                availMb = after.availPhysMb,
                usedPercent = after.usedPercent,
                source = source
            )
        }

        return JSONObject().apply {
            put("freed_mb", freedMb)
            put("killed_apps", killedCount)
            put("duration_ms", durationMs)
            put("before", before.toJson())
            put("after", after.toJson())
            put("success", true)
        }
    }
}
