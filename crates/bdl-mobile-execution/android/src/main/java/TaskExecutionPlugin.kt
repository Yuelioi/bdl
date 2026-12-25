package com.yueli.bdl.execution

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.os.Build
import android.webkit.WebView
import androidx.work.Data
import androidx.work.ExistingWorkPolicy
import androidx.work.OneTimeWorkRequest
import androidx.work.WorkManager
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.Permission
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.util.concurrent.TimeUnit

@InvokeArg
class ExecutionArgs {
  var active: Boolean = false
}

@InvokeArg
class ScheduleWakeupsArgs {
  var scheduledAtUnixMillis: List<Long> = emptyList()
}

@TauriPlugin(
  permissions = [
    Permission(
      strings = [Manifest.permission.POST_NOTIFICATIONS],
      alias = "notifications",
    ),
  ],
)
class TaskExecutionPlugin(private val activity: Activity) : Plugin(activity) {
  @Command
  fun deviceEnvironment(invoke: Invoke) {
    val result = JSObject()
    result.put("model", "${Build.MANUFACTURER} ${Build.MODEL}".trim())
    result.put("os_version", Build.VERSION.RELEASE)
    result.put("android_sdk", Build.VERSION.SDK_INT)
    result.put("font_scale", activity.resources.configuration.fontScale.toDouble())
    val webViewPackage = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      runCatching { WebView.getCurrentWebViewPackage() }.getOrNull()
    } else null
    result.put("webview_version", webViewPackage?.versionName)
    result.put("webview_package", webViewPackage?.packageName)
    invoke.resolve(result)
  }

  @Command
  fun setActive(invoke: Invoke) {
    val args = try {
      invoke.parseArgs(ExecutionArgs::class.java)
    } catch (error: Exception) {
      invoke.reject(error.message ?: "后台任务参数无效")
      return
    }

    try {
      val context = activity.applicationContext
      val intent = Intent(context, DownloadForegroundService::class.java)
      if (args.active) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
          context.startForegroundService(intent)
        } else {
          context.startService(intent)
        }
      } else {
        context.stopService(intent)
      }
      invoke.resolve(JSObject())
    } catch (error: Exception) {
      invoke.reject(error.message ?: "无法切换 Android 后台下载服务")
    }
  }

  @Command
  fun syncScheduledWakeups(invoke: Invoke) {
    val args = try {
      invoke.parseArgs(ScheduleWakeupsArgs::class.java)
    } catch (error: Exception) {
      invoke.reject(error.message ?: "定时任务唤醒参数无效")
      return
    }

    try {
      val workManager = WorkManager.getInstance(activity.applicationContext)
      workManager.cancelAllWorkByTag(SCHEDULED_WAKEUP_TAG)
      args.scheduledAtUnixMillis.distinct().sorted().forEach { scheduledAt ->
        val delayMillis = (scheduledAt - System.currentTimeMillis()).coerceAtLeast(0L)
        val request = OneTimeWorkRequest.Builder(ScheduledTaskWorker::class.java)
          .setInitialDelay(delayMillis, TimeUnit.MILLISECONDS)
          .setInputData(
            Data.Builder()
              .putLong(ScheduledTaskWorker.INPUT_SCHEDULED_AT, scheduledAt)
              .build(),
          )
          .addTag(SCHEDULED_WAKEUP_TAG)
          .build()
        workManager.enqueueUniqueWork(
          "$SCHEDULED_WAKEUP_WORK_PREFIX$scheduledAt",
          ExistingWorkPolicy.REPLACE,
          request,
        )
      }
      invoke.resolve(JSObject())
    } catch (error: Exception) {
      invoke.reject(error.message ?: "无法同步 Android 定时任务唤醒")
    }
  }

  companion object {
    private const val SCHEDULED_WAKEUP_TAG = "bdl-scheduled-task-wakeup"
    private const val SCHEDULED_WAKEUP_WORK_PREFIX = "bdl-scheduled-task-wakeup-"
  }
}
