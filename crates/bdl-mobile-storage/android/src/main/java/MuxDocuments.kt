package com.yueli.bdl.storage

import android.content.Context
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.provider.DocumentsContract
import android.system.ErrnoException
import android.system.Os
import android.system.OsConstants
import android.system.StructStat
import app.tauri.annotation.InvokeArg
import app.tauri.plugin.JSObject
import java.io.FileNotFoundException
import java.util.UUID
import org.json.JSONObject

@InvokeArg
class MuxDocumentArgs {
  lateinit var key: String
  lateinit var treeUri: String
  lateinit var relativePath: String
  lateinit var duplicateNamingStrategy: String
  lateinit var lease: String
  lateinit var documentUri: String
  var commit: Boolean = false
}

/** A process lease protects the fd. A durable record protects the publication
 * across process death until the Rust queue has saved its export receipt. */
internal class MuxDocuments(context: Context, private val storage: StoragePlugin) {
  private val resolver = context.contentResolver
  private val records = context.getSharedPreferences("bdl_mux_documents", Context.MODE_PRIVATE)

  private data class Lease(val token: String, val file: ParcelFileDescriptor)

  private companion object {
    val leases = mutableMapOf<String, Lease>()
  }

  init {
    // A user may remove a paused task without resuming it. Recover unpublished
    // writes on startup as well, even when automatic queue recovery is off.
    Thread {
      synchronized(leases) {
        for (key in records.all.keys) {
          if (key in leases) continue
          try {
            val record = load(key) ?: continue
            if (!record.has("published")) recover(key, record)
          } catch (error: Exception) {
            // Preserve the journal if storage is offline or ownership is unclear.
            android.util.Log.w("BDL.Storage", "媒体文档恢复未完成：${error.javaClass.simpleName}")
          }
        }
      }
    }.start()
  }

  fun run(args: MuxDocumentArgs, operation: (MuxDocumentArgs) -> JSObject): JSObject {
    // The native mux itself runs between calls without holding this lock.
    return synchronized(leases) { operation(args) }
  }

  private fun save(key: String, record: JSONObject?) {
    check(records.edit().putString(key, record?.toString()).commit()) { "无法保存媒体导出状态" }
  }

  private fun load(key: String) = records.getString(key, null)?.let { JSONObject(it) }

  private fun child(record: JSONObject, name: String) = storage.findChild(
    Uri.parse(record.getString("tree")), Uri.parse(record.getString("parent")), name, requireListing = true
  )

  private fun status(value: String) = JSObject().apply { put("status", value) }

  private fun skipped(plan: StoragePlugin.ExportPlan, existing: Uri): JSObject {
    require(resolver.getType(existing) != DocumentsContract.Document.MIME_TYPE_DIR) { "目标是同名目录" }
    return storage.exportResponse("skipped_existing", plan.relativePath, existing)
  }

  fun begin(args: MuxDocumentArgs): JSObject {
    check(!leases.containsKey(args.key)) { "媒体文档正在写入" }
    load(args.key)?.let { record ->
      require(record.getString("tree") == args.treeUri && record.getString("requested") == args.relativePath)
      recover(args.key, record)?.let { receipt ->
        return status("published").apply { put("result", receipt) }
      }
    }
    val tree = Uri.parse(args.treeUri)
    val plan = storage.planExport(tree, args.relativePath, args.duplicateNamingStrategy)
    plan.skipped?.let { return status("published").apply { put("result", skipped(plan, it)) } }
    val token = UUID.randomUUID().toString()
    val name = ".bdl-$token." + plan.finalName.substringAfterLast('.')
    val record = JSONObject().apply {
      put("tree", args.treeUri)
      put("parent", plan.parent.toString())
      put("requested", args.relativePath)
      put("strategy", args.duplicateNamingStrategy)
      put("tempName", name)
    }
    save(args.key, record)
    val temp = DocumentsContract.createDocument(resolver, plan.parent, storage.mimeType(plan.finalName), name)
      ?: throw IllegalStateException("无法创建临时媒体文档")
    var file: ParcelFileDescriptor? = null
    var leased = false
    try {
      record.put("temp", temp.toString())
      save(args.key, record)
      val opened = try {
        resolver.openFileDescriptor(temp, "rw")
      } catch (error: FileNotFoundException) {
        // Providers may reject the requested mode even when "w" is available.
        if (child(record, name) != temp) throw error
        return status("unsupported")
      } catch (_: UnsupportedOperationException) {
        return status("unsupported")
      } ?: throw IllegalStateException("无法打开临时媒体文档")
      file = opened
      val fd = opened.fileDescriptor
      val stat = Os.fstat(fd)
      if (!OsConstants.S_ISREG(stat.st_mode)) return status("unsupported")
      check(stat.st_size == 0L) { "临时媒体文档非空" }
      try {
        Os.lseek(fd, 0L, OsConstants.SEEK_SET)
      } catch (error: ErrnoException) {
        if (error.errno == OsConstants.ESPIPE || error.errno == OsConstants.EINVAL) return status("unsupported")
        throw error
      }
      record.put("fileId", fileId(stat))
      save(args.key, record)
      leases[args.key] = Lease(token, opened)
      leased = true
      return status("writable").apply {
        put("fd", opened.fd)
        put("lease", token)
      }
    } finally {
      if (!leased) {
        try {
          file?.close()
        } finally {
          delete(temp)
          save(args.key, null)
        }
      }
    }
  }

  fun finish(args: MuxDocumentArgs): JSObject {
    val lease = checkNotNull(leases[args.key]) { "媒体文档未打开" }
    check(lease.token == args.lease) { "媒体文档写入标识无效" }
    leases.remove(args.key)
    if (!args.commit) {
      try {
        lease.file.close()
      } finally {
        rollback(args.key, checkNotNull(load(args.key)) { "媒体导出记录丢失" })
      }
      return JSObject()
    }
    try {
      val stamp = lease.file.use { file ->
        Os.fsync(file.fileDescriptor)
        val stat = Os.fstat(file.fileDescriptor)
        check(stat.st_size > 0) { "合并结果为空" }
        identity(stat)
      }
      val record = checkNotNull(load(args.key)) { "媒体导出记录丢失" }
      val result = publish(args.key, args.lease, record, stamp)
      return JSObject().apply { put("result", result) }
    } catch (error: Exception) {
      // Never discard the published file or its backup on a receipt failure.
      try {
        load(args.key)?.let { recover(args.key, it) }
      } catch (cleanup: Exception) {
        error.addSuppressed(cleanup)
      }
      throw error
    }
  }

  private fun publish(key: String, token: String, record: JSONObject, stamp: String): JSObject {
    // The destination may have changed during the mux. Apply the conflict
    // policy again before touching any existing user file.
    val plan = storage.planExport(
      Uri.parse(record.getString("tree")), record.getString("requested"), record.getString("strategy")
    )
    check(plan.parent.toString() == record.getString("parent")) { "目标目录已更改" }
    plan.skipped?.let {
      rollback(key, record)
      return skipped(plan, it)
    }
    val temp = Uri.parse(record.getString("temp"))
    check(child(record, record.getString("tempName")) == temp) { "临时媒体文档已更改" }
    record.put("path", plan.relativePath)
    record.put("stamp", stamp)
    val backupName = ".bdl-backup-$token." + plan.finalName.substringAfterLast('.')
    plan.overwritten?.let {
      require(resolver.getType(it) != DocumentsContract.Document.MIME_TYPE_DIR) { "目标是同名目录" }
      record.put("backupName", backupName)
      record.put("backupStamp", identity(it))
    }
    save(key, record)
    plan.overwritten?.let { existing ->
      val backup = rename(existing, backupName)
      record.put("backup", backup.toString())
      record.put("backupStamp", identity(backup))
      save(key, record)
    }
    check(child(record, plan.finalName) == null) { "目标文件名已被占用" }
    val published = rename(temp, plan.finalName)
    return receipt(key, record, published)
  }

  private fun receipt(key: String, record: JSONObject, published: Uri): JSObject {
    // Some document providers give the renamed file a new inode. The rename
    // result identifies it, and the byte count must still match the trailer.
    val stamp = identity(published)
    check(stamp.substringAfterLast(':') == record.getString("stamp").substringAfterLast(':')) {
      "导出后的媒体大小不一致"
    }
    record.put("stamp", stamp)
    record.put("published", published.toString())
    save(key, record)
    return storage.exportResponse("exported", record.getString("path"), published)
  }

  private fun recover(key: String, record: JSONObject): JSObject? {
    if (record.has("published")) {
      val uri = Uri.parse(record.getString("published"))
      check(identity(uri) == record.getString("stamp")) { "已导出的文件发生变化" }
      return storage.exportResponse("exported", record.getString("path"), uri)
    }
    if (record.has("stamp") && child(record, record.getString("tempName")) == null) {
      // The process can die after rename but before storing its returned URI.
      // A matching filename alone does not confer ownership of a document.
      val finalName = record.getString("path").substringAfterLast('/')
      child(record, finalName)?.let {
        check(identity(it) == record.getString("stamp")) { "无法确认已有文件归属" }
        return receipt(key, record, it)
      }
    }
    rollback(key, record)
    return null
  }

  private fun backup(record: JSONObject): Uri? {
    if (!record.has("backupName")) return null
    val uri = child(record, record.getString("backupName")) ?: return null
    check(!record.has("backup") || record.getString("backup") == uri.toString())
    check(identity(uri) == record.getString("backupStamp")) { "原文件备份已更改" }
    return uri
  }

  private fun rollback(key: String, record: JSONObject) {
    backup(record)?.let { old ->
      val name = record.getString("path").substringAfterLast('/')
      check(child(record, name) == null) { "无法还原原文件，已保留备份" }
      rename(old, name)
    }
    child(record, record.getString("tempName"))?.let {
      check(!record.has("temp") || record.getString("temp") == it.toString()) { "临时文件已更改" }
      check(!record.has("fileId") || record.getString("fileId") == identity(it).substringBeforeLast(':')) {
        "无法确认临时文件归属"
      }
      delete(it)
    }
    save(key, null)
  }

  fun confirm(args: MuxDocumentArgs): JSObject {
    val uri = Uri.parse(args.documentUri)
    val record = load(args.key)
    if (record != null) {
      require(record.getString("tree") == args.treeUri && record.getString("published") == args.documentUri)
      require(record.getString("path") == args.relativePath)
      check(identity(uri) == record.getString("stamp")) { "无法验证媒体成品" }
      backup(record)?.let(::delete)
      save(args.key, null)
    } else {
      // Existing-file skips and restarts after confirmation have no journal.
      check(storage.resolveExportPath(Uri.parse(args.treeUri), args.relativePath) == uri) {
        "已导出的文件不存在或已移动"
      }
    }
    return JSObject()
  }

  private fun fileId(stat: StructStat) = "${stat.st_dev}:${stat.st_ino}"

  private fun identity(stat: StructStat) = "${fileId(stat)}:${stat.st_size}"

  private fun identity(uri: Uri): String =
    resolver.openFileDescriptor(uri, "r")?.use { identity(Os.fstat(it.fileDescriptor)) }
      ?: throw IllegalStateException("无法核对媒体文档")

  private fun rename(uri: Uri, name: String) = DocumentsContract.renameDocument(resolver, uri, name)
    ?: throw IllegalStateException("无法重命名媒体文档")

  private fun delete(uri: Uri) {
    check(DocumentsContract.deleteDocument(resolver, uri)) { "无法清理临时媒体文档" }
  }
}
