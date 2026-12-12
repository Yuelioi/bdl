package com.yueli.bdl.storage

import android.Manifest
import android.app.Activity
import android.content.ClipboardManager
import android.content.ClipData
import android.content.ContentValues
import android.content.Context
import android.content.ActivityNotFoundException
import android.content.Intent
import android.database.Cursor
import android.media.MediaScannerConnection
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.DocumentsContract
import android.provider.MediaStore
import android.util.Base64
import android.webkit.MimeTypeMap
import androidx.activity.result.ActivityResult
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.Permission
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.File
import java.io.FileInputStream

@InvokeArg
class PickDirectoryArgs {
  var persist: Boolean = true
}

@InvokeArg
class ClipboardTextArgs {
  lateinit var text: String
}

@InvokeArg
class DiagnosticSaveArgs {
  lateinit var sourcePath: String
}

@InvokeArg
class ExportFileArgs {
  lateinit var sourcePath: String
  lateinit var treeUri: String
  lateinit var relativePath: String
  lateinit var duplicateNamingStrategy: String
}

@InvokeArg
class OpenExportArgs {
  lateinit var treeUri: String
  lateinit var relativePath: String
  var documentUri: String? = null
}

@InvokeArg
class DocumentSnapshotArgs {
  lateinit var document_uri: String
  lateinit var display_name: String
  var size: Long = -1
  var last_modified: Long = -1
}

@InvokeArg
class DocumentArgs {
  lateinit var treeUri: String
  var documentUri: String? = null
  var relativePath: String? = null
  var expected: DocumentSnapshotArgs? = null
}

@InvokeArg
class SaveImageArgs {
  lateinit var fileName: String
  lateinit var mimeType: String
  lateinit var base64Data: String
}

@TauriPlugin(
  permissions = [
    Permission(
      strings = [Manifest.permission.WRITE_EXTERNAL_STORAGE],
      alias = "legacyGallery",
    ),
  ],
)
class StoragePlugin(private val activity: Activity) : Plugin(activity) {
  private val muxDocuments = MuxDocuments(activity.applicationContext, this)

  @Command
  fun beginMuxDocument(invoke: Invoke) = muxCommand(invoke, muxDocuments::begin)

  @Command
  fun finishMuxDocument(invoke: Invoke) = muxCommand(invoke, muxDocuments::finish)

  @Command
  fun confirmMuxDocument(invoke: Invoke) = muxCommand(invoke, muxDocuments::confirm)

  private fun muxCommand(invoke: Invoke, operation: (MuxDocumentArgs) -> JSObject) {
    val args = try {
      invoke.parseArgs(MuxDocumentArgs::class.java)
    } catch (error: Exception) {
      invoke.reject(diagnosticError(error, "媒体文档参数无效"))
      return
    }
    Thread {
      try {
        invoke.resolve(muxDocuments.run(args, operation))
      } catch (error: Exception) {
        invoke.reject(diagnosticError(error, "媒体文档处理失败"))
      }
    }.start()
  }

  @Command
  fun inspectDocument(invoke: Invoke) = documentCommand(invoke, false)

  @Command
  fun deleteExportDocument(invoke: Invoke) = documentCommand(invoke, true)

  @Command
  fun hashExportDocument(invoke: Invoke) = documentCommand(invoke, false, hash = true)

  private fun documentCommand(invoke: Invoke, delete: Boolean, hash: Boolean = false) {
    val args = try { invoke.parseArgs(DocumentArgs::class.java) } catch (error: Exception) {
      invoke.reject(diagnosticError(error, "文件参数无效")); return
    }
    Thread {
      try {
        val tree = Uri.parse(args.treeUri)
        require(!delete || args.documentUri != null) { "删除必须指定已登记的文档标识" }
        val uri = if (args.documentUri != null) Uri.parse(args.documentUri) else {
          val parts = relativeParts(args.relativePath ?: throw IllegalArgumentException("缺少文件标识"))
          var parent = treeRoot(tree)
          for (segment in parts) {
            val child = findChild(tree, parent, segment)
            if (child == null) {
              val response = JSObject(); response.put("document", org.json.JSONObject.NULL); invoke.resolve(response); return@Thread
            }
            parent = child
          }
          parent
        }
        require(tree.scheme == "content" && uri.scheme == "content" && tree.authority == uri.authority) { "文件不在授权目录中" }
        val rootId = DocumentsContract.getTreeDocumentId(tree)
        require(DocumentsContract.getTreeDocumentId(uri) == rootId) { "文件不在授权目录中" }
        require(DocumentsContract.getDocumentId(uri) != rootId) { "不能删除保存目录" }
        val document = inspectOwnedDocument(tree, uri)
        if (delete) {
          val expected = args.expected ?: throw IllegalArgumentException("缺少文件删除确认")
          require(expected.document_uri == args.documentUri) { "文件删除确认不匹配" }
          if (document != null) {
            require(document.getString("display_name") == expected.display_name &&
              document.getLong("size") == expected.size && document.getLong("last_modified") == expected.last_modified) { "文件已变化，请重新确认" }
            check(DocumentsContract.deleteDocument(activity.contentResolver, uri)) { "文件提供程序拒绝删除" }
          }
        }
        val result = JSObject()
        result.put("document", document ?: org.json.JSONObject.NULL)
        if (hash && document != null) {
          val digest = java.security.MessageDigest.getInstance("SHA-256")
          checkNotNull(activity.contentResolver.openInputStream(uri)).use { input ->
            val buffer = ByteArray(128 * 1024)
            while (true) {
              val count = input.read(buffer)
              if (count < 0) break
              digest.update(buffer, 0, count)
            }
          }
          result.put("sha256", digest.digest().joinToString("") { "%02x".format(it) })
        }
        invoke.resolve(result)
      } catch (error: SecurityException) {
        invoke.reject(diagnosticError(error, "保存目录权限已失效或没有删除权限，请重新选择目录；任务记录已保留"))
      } catch (error: Exception) { invoke.reject(diagnosticError(error, "无法检查或删除文件，任务记录已保留")) }
    }.start()
  }

  private fun inspectOwnedDocument(tree: Uri, uri: Uri): JSObject? {
    val columns = arrayOf(DocumentsContract.Document.COLUMN_DISPLAY_NAME, DocumentsContract.Document.COLUMN_MIME_TYPE,
      DocumentsContract.Document.COLUMN_SIZE, DocumentsContract.Document.COLUMN_LAST_MODIFIED, DocumentsContract.Document.COLUMN_FLAGS)
    if (tree.authority == "com.android.externalstorage.documents") {
      return inspectExternalStorageDocument(tree, uri, columns)
    }
    val cursor = try { activity.contentResolver.query(uri, columns, null, null, null) }
      catch (error: java.io.FileNotFoundException) { return null }
    check(cursor != null) { "文件提供程序未返回文件信息" }
    cursor.use {
      if (!it.moveToFirst()) return null
      return documentSnapshot(tree, uri, it)
    }
  }

  private fun inspectExternalStorageDocument(tree: Uri, uri: Uri, columns: Array<String>): JSObject? {
    val rootId = DocumentsContract.getTreeDocumentId(tree)
    val documentId = DocumentsContract.getDocumentId(uri)
    val prefix = if (rootId.substringAfter(':').isEmpty()) rootId else "$rootId/"
    require(documentId.startsWith(prefix)) { "文件不在授权目录中" }
    val segments = documentId.removePrefix(prefix).split('/')
    require(segments.none { it.isEmpty() || it == "." || it == ".." }) { "文件标识无效" }

    // ExternalStorageProvider uses volume:path IDs. Query existing directories:
    // querying a missing leaf URI can fail Android's tree check before returning metadata.
    val idColumn = DocumentsContract.Document.COLUMN_DOCUMENT_ID
    var parentId = rootId
    var childId = prefix
    for ((index, segment) in segments.withIndex()) {
      val isLeaf = index == segments.lastIndex
      childId += segment
      val children = DocumentsContract.buildChildDocumentsUriUsingTree(tree, parentId)
      val projection = if (isLeaf) columns + idColumn else arrayOf(idColumn)
      val cursor = checkNotNull(activity.contentResolver.query(children, projection, null, null, null)) {
        "文件提供程序未返回目录内容"
      }
      cursor.use {
        check(!it.extras.getBoolean(DocumentsContract.EXTRA_LOADING) &&
          it.extras.getString(DocumentsContract.EXTRA_ERROR) == null) { "文件提供程序无法读取完整目录内容" }
        val idIndex = it.getColumnIndexOrThrow(idColumn)
        var found = false
        while (it.moveToNext()) {
          if (it.getString(idIndex) == childId) {
            found = true
            break
          }
        }
        if (!found) return null
        if (isLeaf) return documentSnapshot(tree, uri, it)
      }
      parentId = childId
      childId += '/'
    }
    error("文件标识无效")
  }

  private fun documentSnapshot(tree: Uri, uri: Uri, cursor: Cursor): JSObject {
    require(cursor.getString(1) != DocumentsContract.Document.MIME_TYPE_DIR) { "不能删除目录" }
    require(DocumentsContract.isChildDocument(activity.contentResolver, treeRoot(tree), uri)) { "无法确认文件属于授权目录" }
    require(!cursor.isNull(2) && !cursor.isNull(3)) { "文件提供程序无法核对文件大小和修改时间" }
    require(cursor.getInt(4) and DocumentsContract.Document.FLAG_SUPPORTS_DELETE != 0) { "文件提供程序不支持删除此文件" }
    return JSObject().apply {
      put("document_uri", uri.toString())
      put("display_name", cursor.getString(0))
      put("size", cursor.getLong(2))
      put("last_modified", cursor.getLong(3))
    }
  }
  @Command
  fun readClipboardText(invoke: Invoke) {
    try {
      val clipboard = activity.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
      val clip = clipboard.primaryClip
      val text =
        if (clip != null && clip.itemCount > 0) {
          clip.getItemAt(0).coerceToText(activity)?.toString().orEmpty()
        } else {
          ""
        }
      val response = JSObject()
      response.put("text", text)
      invoke.resolve(response)
    } catch (error: Exception) {
      invoke.reject(diagnosticError(error, "无法读取剪贴板"))
    }
  }

  @Command
  fun writeClipboardText(invoke: Invoke) {
    try {
      val args = invoke.parseArgs(ClipboardTextArgs::class.java)
      val clipboard = activity.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
      clipboard.setPrimaryClip(ClipData.newPlainText("BDL", args.text))
      invoke.resolve(JSObject())
    } catch (error: Exception) {
      invoke.reject(diagnosticError(error, "无法写入剪贴板"))
    }
  }

  private fun diagnosticSource(path: String): File {
    val source = File(path).canonicalFile
    val root = File(activity.applicationInfo.dataDir, "diagnostics").canonicalFile
    require(source.parentFile == root && source.name.startsWith("bdl-diagnostics-") && source.name.endsWith(".json") && source.isFile) {
      "诊断文件不在应用诊断目录中"
    }
    return source
  }

  @Command
  fun saveDiagnosticFile(invoke: Invoke) {
    try {
      val args = invoke.parseArgs(DiagnosticSaveArgs::class.java)
      val source = diagnosticSource(args.sourcePath)
      val intent = Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
        addCategory(Intent.CATEGORY_OPENABLE)
        type = "application/json"
        putExtra(Intent.EXTRA_TITLE, source.name)
      }
      startActivityForResult(invoke, intent, "saveDiagnosticFileResult")
    } catch (error: Exception) {
      invoke.reject(diagnosticError(error, "无法选择诊断保存位置"))
    }
  }

  @ActivityCallback
  fun saveDiagnosticFileResult(invoke: Invoke, result: ActivityResult) {
    if (result.resultCode == Activity.RESULT_CANCELED) {
      val response = JSObject(); response.put("saved", false); invoke.resolve(response); return
    }
    Thread {
      try {
        require(result.resultCode == Activity.RESULT_OK) { "系统未能选择诊断保存位置" }
        val uri = result.data?.data ?: throw IllegalStateException("系统未返回诊断保存位置")
        val source = diagnosticSource(invoke.parseArgs(DiagnosticSaveArgs::class.java).sourcePath)
        val output = activity.contentResolver.openOutputStream(uri, "w") ?: throw IllegalStateException("无法打开诊断保存位置")
        output.use { destination -> FileInputStream(source).use { it.copyTo(destination) } }
        val response = JSObject(); response.put("saved", true); invoke.resolve(response)
      } catch (error: Exception) {
        invoke.reject(diagnosticError(error, "保存诊断文件失败，应用内原诊断已保留"))
      }
    }.start()
  }

  @Command
  fun legacyGalleryPermissionRequired(invoke: Invoke) {
    val response = JSObject()
    response.put("required", Build.VERSION.SDK_INT < Build.VERSION_CODES.Q)
    invoke.resolve(response)
  }

  @Command
  fun saveImageToGallery(invoke: Invoke) {
    val args = try {
      invoke.parseArgs(SaveImageArgs::class.java)
    } catch (error: Exception) {
      invoke.reject(diagnosticError(error, "图片保存参数无效"))
      return
    }

    Thread {
      try {
        val response = saveImage(args)
        invoke.resolve(response)
      } catch (error: SecurityException) {
        invoke.reject(diagnosticError(error, "没有相册写入权限"))
      } catch (error: Exception) {
        invoke.reject(diagnosticError(error, "保存图片到相册失败"))
      }
    }.start()
  }

  @Command
  fun pickDirectory(invoke: Invoke) {
    val intent = Intent(Intent.ACTION_OPEN_DOCUMENT_TREE)
    intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_PREFIX_URI_PERMISSION)
    if (invoke.parseArgs(PickDirectoryArgs::class.java).persist) {
      intent.addFlags(Intent.FLAG_GRANT_WRITE_URI_PERMISSION or Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION)
    }
    startActivityForResult(invoke, intent, "pickDirectoryResult")
  }

  @ActivityCallback
  fun pickDirectoryResult(invoke: Invoke, result: ActivityResult) {
    if (result.resultCode == Activity.RESULT_CANCELED) {
      invoke.resolve(JSObject())
      return
    }
    if (result.resultCode != Activity.RESULT_OK) {
      invoke.reject("选择保存目录失败")
      return
    }

    val data = result.data
    val treeUri = data?.data
    if (treeUri == null) {
      invoke.reject("系统未返回保存目录")
      return
    }

    try {
      val takeFlags =
        data.flags and (Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
      if (invoke.parseArgs(PickDirectoryArgs::class.java).persist) {
        activity.contentResolver.takePersistableUriPermission(treeUri, takeFlags)
      }
      val directory = JSObject()
      directory.put("tree_uri", treeUri.toString())
      directory.put("display_name", displayName(treeUri))
      val response = JSObject()
      response.put("directory", directory)
      invoke.resolve(response)
    } catch (error: Exception) {
      invoke.reject(diagnosticError(error, "无法保存目录访问权限"))
    }
  }

  @Command
  fun exportFile(invoke: Invoke) {
    val args = try {
      invoke.parseArgs(ExportFileArgs::class.java)
    } catch (error: Exception) {
      invoke.reject(diagnosticError(error, "导出参数无效"))
      return
    }

    Thread {
      try {
        invoke.resolve(export(args))
      } catch (error: SecurityException) {
        invoke.reject(diagnosticError(error, "保存目录权限已失效，请重新选择目录"))
      } catch (error: Exception) {
        invoke.reject(diagnosticError(error, "文件导出失败"))
      }
    }.start()
  }

  @Command
  fun openExportFile(invoke: Invoke) {
    val args = try {
      invoke.parseArgs(OpenExportArgs::class.java)
    } catch (error: Exception) {
      invoke.reject(diagnosticError(error, "打开文件参数无效"))
      return
    }

    try {
      val documentUri = resolveExportDocument(args)
      val type = documentMimeType(documentUri) ?: mimeType(relativeParts(args.relativePath).last())
      val intent = Intent(Intent.ACTION_VIEW).apply {
        setDataAndType(documentUri, type)
        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
      }
      try {
        activity.startActivity(intent)
      } catch (_: ActivityNotFoundException) {
        openDirectoryIntent(resolveExportDirectory(args))
      }
      invoke.resolve(JSObject())
    } catch (error: SecurityException) {
      invoke.reject(diagnosticError(error, "保存目录权限已失效，请重新选择目录"))
    } catch (error: Exception) {
      invoke.reject(diagnosticError(error, "无法打开导出文件"))
    }
  }

  @Command
  fun openExportDirectory(invoke: Invoke) {
    val args = try {
      invoke.parseArgs(OpenExportArgs::class.java)
    } catch (error: Exception) {
      invoke.reject(diagnosticError(error, "打开目录参数无效"))
      return
    }

    try {
      openDirectoryIntent(resolveExportDirectory(args))
      invoke.resolve(JSObject())
    } catch (error: SecurityException) {
      invoke.reject(diagnosticError(error, "保存目录权限已失效，请重新选择目录"))
    } catch (error: Exception) {
      invoke.reject(diagnosticError(error, "无法打开导出目录"))
    }
  }

  internal data class ExportPlan(
    val parent: Uri,
    val relativePath: String,
    val finalName: String,
    val overwritten: Uri?,
    val skipped: Uri?
  )

  internal fun planExport(treeUri: Uri, relativePath: String, strategy: String): ExportPlan {
    val parts = relativeParts(relativePath)
    var parent = treeRoot(treeUri)
    for (segment in parts.dropLast(1)) {
      parent = ensureDirectory(treeUri, parent, segment)
    }

    val requestedName = parts.last()
    val existing = findChild(treeUri, parent, requestedName)
    val finalName = when (strategy) {
      "append_suffix" -> if (existing == null) requestedName else availableName(treeUri, parent, requestedName)
      "overwrite_existing", "skip_existing" -> requestedName
      else -> throw IllegalArgumentException("未知重名处理策略")
    }
    return ExportPlan(
      parent, parts.dropLast(1).plus(finalName).joinToString("/"), finalName,
      existing.takeIf { strategy == "overwrite_existing" },
      existing.takeIf { strategy == "skip_existing" }
    )
  }

  private fun export(args: ExportFileArgs): JSObject {
    val source = File(args.sourcePath)
    require(source.isFile) { "待导出的文件不存在" }

    val treeUri = Uri.parse(args.treeUri)
    val (parent, relativePath, finalName, overwritten, skipped) =
      planExport(treeUri, args.relativePath, args.duplicateNamingStrategy)
    if (skipped != null) return exportResponse("skipped_existing", relativePath, skipped)
    val tempName = ".bdl-${System.nanoTime()}.tmp"
    val tempUri = DocumentsContract.createDocument(
      activity.contentResolver,
      parent,
      mimeType(finalName),
      tempName
    ) ?: throw IllegalStateException("无法创建临时导出文件")

    var committed = false
    var backupUri: Uri? = null
    try {
      FileInputStream(source).use { input ->
        activity.contentResolver.openOutputStream(tempUri, "w").use { output ->
          requireNotNull(output) { "无法打开目标文件" }
          input.copyTo(output)
          output.flush()
        }
      }

      if (overwritten != null) {
        val backupName = ".bdl-backup-${System.nanoTime()}.tmp"
        backupUri = DocumentsContract.renameDocument(
          activity.contentResolver,
          overwritten,
          backupName
        ) ?: throw IllegalStateException("无法备份已有文件")
      }

      val finalUri = DocumentsContract.renameDocument(
        activity.contentResolver,
        tempUri,
        finalName
      ) ?: throw IllegalStateException("无法提交导出文件")
      committed = true
      backupUri?.let { backup ->
        runCatching {
          DocumentsContract.deleteDocument(activity.contentResolver, backup)
        }
      }
      return exportResponse(
        "exported",
        relativePath,
        finalUri
      )
    } finally {
      if (!committed) {
        runCatching {
          DocumentsContract.deleteDocument(activity.contentResolver, tempUri)
        }
        backupUri?.let { backup ->
          runCatching {
            if (findChild(treeUri, parent, finalName) == null) {
              DocumentsContract.renameDocument(activity.contentResolver, backup, finalName)
            }
          }
        }
      }
    }
  }

  private fun saveImage(args: SaveImageArgs): JSObject {
    val fileName = File(args.fileName).name
    require(fileName.isNotBlank()) { "图片文件名无效" }
    require(args.mimeType.startsWith("image/")) { "图片类型无效" }
    val bytes = Base64.decode(args.base64Data, Base64.DEFAULT)
    require(bytes.isNotEmpty()) { "图片内容为空" }

    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
      val resolver = activity.contentResolver
      val values = ContentValues().apply {
        put(MediaStore.Images.Media.DISPLAY_NAME, fileName)
        put(MediaStore.Images.Media.MIME_TYPE, args.mimeType)
        put(MediaStore.Images.Media.RELATIVE_PATH, "${Environment.DIRECTORY_PICTURES}/BDL")
        put(MediaStore.Images.Media.IS_PENDING, 1)
      }
      val uri = resolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values)
        ?: throw IllegalStateException("无法创建相册图片")
      var committed = false
      try {
        resolver.openOutputStream(uri, "w").use { output ->
          requireNotNull(output) { "无法写入相册图片" }
          output.write(bytes)
          output.flush()
        }
        values.clear()
        values.put(MediaStore.Images.Media.IS_PENDING, 0)
        resolver.update(uri, values, null, null)
        committed = true
        return galleryResponse(uri.toString())
      } finally {
        if (!committed) {
          runCatching { resolver.delete(uri, null, null) }
        }
      }
    }

    val pictures = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_PICTURES)
    val directory = File(pictures, "BDL")
    if (!directory.exists() && !directory.mkdirs()) {
      throw IllegalStateException("无法创建 BDL 相册目录")
    }
    val output = uniqueFile(directory, fileName)
    output.writeBytes(bytes)
    MediaScannerConnection.scanFile(
      activity,
      arrayOf(output.absolutePath),
      arrayOf(args.mimeType),
      null,
    )
    return galleryResponse(output.absolutePath)
  }

  private fun uniqueFile(directory: File, requestedName: String): File {
    val direct = File(directory, requestedName)
    if (!direct.exists()) return direct
    val dot = requestedName.lastIndexOf('.')
    val hasExtension = dot > 0 && dot < requestedName.length - 1
    val stem = if (hasExtension) requestedName.substring(0, dot) else requestedName
    val extension = if (hasExtension) requestedName.substring(dot) else ""
    var suffix = 1
    while (suffix < 10000) {
      val candidate = File(directory, "$stem ($suffix)$extension")
      if (!candidate.exists()) return candidate
      suffix += 1
    }
    throw IllegalStateException("无法生成可用的图片文件名")
  }

  private fun galleryResponse(uri: String): JSObject {
    val response = JSObject()
    response.put("uri", uri)
    return response
  }

  private fun resolveExportDocument(args: OpenExportArgs): Uri {
    args.documentUri?.takeIf { it.isNotBlank() }?.let { return Uri.parse(it) }
    return resolveExportPath(Uri.parse(args.treeUri), args.relativePath)
  }

  internal fun resolveExportPath(treeUri: Uri, relativePath: String): Uri {
    val parts = relativeParts(relativePath)
    var parent = treeRoot(treeUri)
    for (segment in parts.dropLast(1)) {
      parent = findChild(treeUri, parent, segment)
        ?: throw IllegalStateException("找不到导出目录：$segment")
      if (documentMimeType(parent) != DocumentsContract.Document.MIME_TYPE_DIR) {
        throw IllegalStateException("导出路径中的目录已不存在：$segment")
      }
    }
    return findChild(treeUri, parent, parts.last())
      ?: throw IllegalStateException("导出文件已不存在")
  }

  private fun resolveExportDirectory(args: OpenExportArgs): Uri {
    val treeUri = Uri.parse(args.treeUri)
    if (args.relativePath.isEmpty()) return treeRoot(treeUri)
    val parts = relativeParts(args.relativePath)
    var parent = treeRoot(treeUri)
    for (segment in parts.dropLast(1)) {
      parent = findChild(treeUri, parent, segment)
        ?: throw IllegalStateException("找不到导出目录：$segment")
      if (documentMimeType(parent) != DocumentsContract.Document.MIME_TYPE_DIR) {
        throw IllegalStateException("导出路径中的目录已不存在：$segment")
      }
    }
    return parent
  }

  private fun openDirectoryIntent(directoryUri: Uri) {
    val flags = Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
    val viewIntent = Intent(Intent.ACTION_VIEW).apply {
      setDataAndType(directoryUri, DocumentsContract.Document.MIME_TYPE_DIR)
      addFlags(flags)
    }
    try {
      activity.startActivity(viewIntent)
      return
    } catch (_: ActivityNotFoundException) {
      // Some Android file managers do not register ACTION_VIEW for document-tree directories.
    }

    val pickerIntent = Intent(Intent.ACTION_OPEN_DOCUMENT_TREE).apply {
      addFlags(
        flags or
          Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION or
          Intent.FLAG_GRANT_PREFIX_URI_PERMISSION
      )
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
        putExtra(DocumentsContract.EXTRA_INITIAL_URI, directoryUri)
      }
    }
    activity.startActivity(pickerIntent)
  }

  private fun relativeParts(relativePath: String): List<String> {
    val parts = relativePath
      .replace('\\', '/')
      .split('/')
      .filter { it.isNotBlank() && it != "." }
    require(parts.isNotEmpty() && parts.none { it == ".." }) { "导出相对路径无效" }
    return parts
  }

  private fun treeRoot(treeUri: Uri): Uri {
    val rootId = DocumentsContract.getTreeDocumentId(treeUri)
    return DocumentsContract.buildDocumentUriUsingTree(treeUri, rootId)
  }

  private fun ensureDirectory(treeUri: Uri, parent: Uri, name: String): Uri {
    val child = findChild(treeUri, parent, name)
    if (child != null) {
      if (documentMimeType(child) != DocumentsContract.Document.MIME_TYPE_DIR) {
        throw IllegalStateException("导出路径中的目录名已被同名文件占用：$name")
      }
      return child
    }
    return DocumentsContract.createDocument(
      activity.contentResolver,
      parent,
      DocumentsContract.Document.MIME_TYPE_DIR,
      name
    ) ?: throw IllegalStateException("无法创建导出目录：$name")
  }

  internal fun findChild(treeUri: Uri, parent: Uri, name: String, requireListing: Boolean = false): Uri? {
    val parentId = DocumentsContract.getDocumentId(parent)
    val children = DocumentsContract.buildChildDocumentsUriUsingTree(treeUri, parentId)
    val columns = arrayOf(
      DocumentsContract.Document.COLUMN_DOCUMENT_ID,
      DocumentsContract.Document.COLUMN_DISPLAY_NAME
    )
    activity.contentResolver.query(children, columns, null, null, null).use { cursor ->
      if (cursor == null) {
        if (requireListing) throw java.io.IOException("无法读取保存目录")
        return null
      }
      val idIndex = cursor.getColumnIndexOrThrow(DocumentsContract.Document.COLUMN_DOCUMENT_ID)
      val nameIndex = cursor.getColumnIndexOrThrow(DocumentsContract.Document.COLUMN_DISPLAY_NAME)
      while (cursor.moveToNext()) {
        if (cursor.getString(nameIndex) == name) {
          return DocumentsContract.buildDocumentUriUsingTree(treeUri, cursor.getString(idIndex))
        }
      }
    }
    return null
  }

  private fun availableName(treeUri: Uri, parent: Uri, requestedName: String): String {
    val dot = requestedName.lastIndexOf('.')
    val hasExtension = dot > 0 && dot < requestedName.length - 1
    val stem = if (hasExtension) requestedName.substring(0, dot) else requestedName
    val extension = if (hasExtension) requestedName.substring(dot) else ""
    var suffix = 1
    while (suffix < 10000) {
      val candidate = "$stem ($suffix)$extension"
      if (findChild(treeUri, parent, candidate) == null) return candidate
      suffix += 1
    }
    throw IllegalStateException("无法生成可用的重名文件名")
  }

  private fun displayName(uri: Uri): String {
    val document = treeRoot(uri)
    val column = DocumentsContract.Document.COLUMN_DISPLAY_NAME
    activity.contentResolver.query(document, arrayOf(column), null, null, null).use { cursor ->
      if (cursor != null && cursor.moveToFirst()) {
        return cursor.getString(cursor.getColumnIndexOrThrow(column))
      }
    }
    return uri.lastPathSegment ?: "已选择目录"
  }

  private fun documentMimeType(uri: Uri): String? {
    val column = DocumentsContract.Document.COLUMN_MIME_TYPE
    activity.contentResolver.query(uri, arrayOf(column), null, null, null).use { cursor ->
      if (cursor != null && cursor.moveToFirst()) {
        return cursor.getString(cursor.getColumnIndexOrThrow(column))
      }
    }
    return null
  }

  internal fun mimeType(fileName: String): String {
    val extension = fileName.substringAfterLast('.', "").lowercase()
    if (extension == "m4s") return "audio/mp4"
    if (extension == "mp3") return "audio/mpeg"
    if (extension == "ass") return "text/x-ssa"
    if (extension == "srt") return "application/x-subrip"
    return MimeTypeMap.getSingleton().getMimeTypeFromExtension(extension)
      ?: "application/octet-stream"
  }

  internal fun exportResponse(outcome: String, relativePath: String, uri: Uri): JSObject {
    val response = JSObject()
    response.put("outcome", outcome)
    response.put("relative_path", relativePath)
    response.put("document_uri", uri.toString())
    return response
  }

  private fun diagnosticError(error: Throwable, summary: String): String {
    val code = when (error) {
      is SecurityException -> "storage_unavailable"
      is java.io.FileNotFoundException -> "file_not_found"
      is java.io.IOException -> "local_io_failed"
      else -> "platform_error"
    }
    val causes = generateSequence(error) { it.cause }.take(8)
      .joinToString(" <- ") { "${it.javaClass.name}: ${it.message}" }
    val frames = error.stackTrace.take(8).joinToString(" <- ") { it.toString() }
    return "$summary\n[stage=android_storage code=$code] cause=$causes stack=$frames"
  }
}
