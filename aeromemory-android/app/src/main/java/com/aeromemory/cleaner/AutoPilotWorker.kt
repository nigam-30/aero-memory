package com.aeromemory.cleaner

import android.content.Context
import androidx.work.Constraints
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.Worker
import androidx.work.WorkerParameters
import java.util.concurrent.TimeUnit

class AutoPilotWorker(
    appContext: Context,
    workerParams: WorkerParameters
) : Worker(appContext, workerParams) {

    override fun doWork(): Result {
        val settings = SettingsStore.load(applicationContext)
        if (!settings.autoIntervalEnabled && !settings.autoThresholdEnabled) {
            return Result.success()
        }

        val snap = MemoryEngine.queryMemory(applicationContext)
        val freePercent = (100 - snap.usedPercent).coerceIn(0, 100)

        val shouldRun = settings.autoIntervalEnabled ||
            (settings.autoThresholdEnabled && freePercent <= settings.autoThresholdFreePercent)

        if (shouldRun) {
            MemoryEngine.executeClean(
                context = applicationContext,
                cleanBackgroundApps = settings.cleanBackgroundApps,
                cleanRuntimeHeap = settings.cleanRuntimeHeap,
                excludedPackages = settings.excludedPackages,
                notify = settings.notifyAfterClean,
                source = "Auto-Pilot"
            )
        }

        return Result.success()
    }

    companion object {
        private const val WORK_NAME = "AeroMemoryAutoPilot"

        fun syncSchedule(context: Context, settings: AppSettings) {
            val wm = WorkManager.getInstance(context)
            if (!settings.autoIntervalEnabled && !settings.autoThresholdEnabled) {
                wm.cancelUniqueWork(WORK_NAME)
                return
            }

            // WorkManager enforces a 15-minute minimum periodic interval
            val intervalMins = if (settings.autoIntervalEnabled) {
                settings.autoIntervalMinutes.coerceAtLeast(15).toLong()
            } else {
                15L
            }

            val constraints = Constraints.Builder()
                .setRequiresBatteryNotLow(true)
                .build()

            val request = PeriodicWorkRequestBuilder<AutoPilotWorker>(intervalMins, TimeUnit.MINUTES)
                .setConstraints(constraints)
                .build()

            wm.enqueueUniquePeriodicWork(
                WORK_NAME,
                ExistingPeriodicWorkPolicy.UPDATE,
                request
            )
        }
    }
}
