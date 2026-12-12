import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import fs from 'node:fs'
import path from 'node:path'
import process from 'node:process'
import { fileURLToPath } from 'node:url'
import { resolveCargoTargetDir } from '../../../scripts/cargo-target.mjs'

const scriptDir = path.dirname(fileURLToPath(import.meta.url))
const desktopDir = path.resolve(scriptDir, '..')
const repoRoot = path.resolve(desktopDir, '..', '..')
process.env.CARGO_TARGET_DIR = resolveCargoTargetDir(repoRoot)

const javaMajorVersion = (javaHome) => {
  if (!javaHome) return null
  try {
    const release = fs.readFileSync(path.join(javaHome, 'release'), 'utf8')
    const match = release.match(/^JAVA_VERSION="(\d+)/m)
    return match ? Number.parseInt(match[1], 10) : null
  } catch {
    return null
  }
}

const androidStudioJavaHomes = () => {
  if (process.platform === 'win32') {
    return [path.join(process.env.ProgramFiles ?? 'C:\\Program Files', 'Android', 'Android Studio', 'jbr')]
  }
  if (process.platform === 'darwin') {
    return ['/Applications/Android Studio.app/Contents/jbr/Contents/Home']
  }
  return ['/opt/android-studio/jbr']
}

const configureAndroidJava = () => {
  if (process.argv[2] !== 'android') return

  const configuredHome = process.env.BDL_ANDROID_JAVA_HOME
  const currentMajor = javaMajorVersion(process.env.JAVA_HOME)
  if (!configuredHome && currentMajor !== null && currentMajor <= 21) return

  const javaHome = [configuredHome, ...androidStudioJavaHomes()].find(
    (candidate) => candidate && fs.existsSync(path.join(candidate, 'bin', process.platform === 'win32' ? 'java.exe' : 'java')),
  )
  if (!javaHome) return

  process.env.JAVA_HOME = javaHome
  process.env.PATH = `${path.join(javaHome, 'bin')}${path.delimiter}${process.env.PATH ?? ''}`
}

const configureAndroidMedia = () => {
  if (process.argv[2] !== 'android' || !['build', 'dev'].includes(process.argv[3])) return

  const env = process.env
  const out = path.resolve(env.BDL_ANDROID_MEDIA_DIR ?? path.join(env.CARGO_TARGET_DIR, 'android-media'))
  if (process.platform === 'linux' && !env.BDL_ANDROID_MEDIA_DIR) {
    execFileSync('bash', [path.join(repoRoot, 'scripts/build-android-media.sh'), out], { stdio: 'inherit' })
  }
  env.BDL_ANDROID_MEDIA_DIR = out
  const manifest = path.join(out, 'media.sha256')
  if (!fs.existsSync(manifest)) {
    throw new Error(`Build the Android media library in ${out} first. See docs/ANDROID_MEDIA.md.`)
  }
  const hashes = new Map(fs.readFileSync(manifest, 'utf8').trim().split(/\r?\n/).map((line) => [line.slice(66), line.slice(0, 64)]))
  const native = 'crates/bdl-mobile-media/native'
  const sources = fs.readdirSync(path.join(repoRoot, native)).filter((name) => /\.[ch]$/.test(name))
  const verify = (root, name) => {
    const hash = createHash('sha256').update(fs.readFileSync(path.join(root, name))).digest('hex')
    if (hash !== hashes.get(name)) throw new Error(`Rebuild Android media for changed file ${name}. See docs/ANDROID_MEDIA.md.`)
  }
  verify(repoRoot, 'scripts/build-android-media.sh')
  for (const name of sources) verify(repoRoot, `${native}/${name}`)
  const artifacts = [
    'jniLibs/arm64-v8a/libbdl_media.so',
    'assets/licenses/FFmpeg-COPYING.txt',
    'assets/licenses/LAME-COPYING.txt',
  ]
  for (const name of artifacts) verify(out, name)

  // Use the library module's standard main source set. The Android Gradle
  // plugin shipped with a fresh Tauri project uses a different source set DSL.
  const main = path.join(repoRoot, 'crates/bdl-mobile-media/android/src/main')
  for (const name of artifacts) {
    const target = path.join(main, name)
    fs.mkdirSync(path.dirname(target), { recursive: true })
    fs.copyFileSync(path.join(out, name), target)
    verify(main, name)
  }

  // Scope size optimization to Android. Desktop binaries keep their existing profile.
  env.CARGO_PROFILE_RELEASE_STRIP = 'symbols'
  env.CARGO_PROFILE_RELEASE_OPT_LEVEL = 's'
  env.CARGO_PROFILE_RELEASE_LTO = 'thin'
  env.CARGO_PROFILE_RELEASE_CODEGEN_UNITS = '1'
}

const configureAndroidReleaseSigning = () => {
  if (process.argv[2] !== 'android' || process.env.BDL_ANDROID_RELEASE_SIGNING !== '1') return

  const buildFile = path.join(desktopDir, 'src-tauri', 'gen', 'android', 'app', 'build.gradle.kts')
  if (!fs.existsSync(buildFile)) {
    throw new Error(`Unable to configure Android release signing: missing ${buildFile}`)
  }

  let source = fs.readFileSync(buildFile, 'utf8')
  const fileInputStreamImport = 'import java.io.FileInputStream'
  if (!source.includes(fileInputStreamImport)) {
    const importAnchor = 'import java.util.Properties'
    if (!source.includes(importAnchor)) {
      throw new Error(`Unable to configure Android release signing: missing Properties import in ${buildFile}`)
    }
    source = source.replace(importAnchor, `${fileInputStreamImport}\n${importAnchor}`)
  }

  const signingMarker = '    // BDL: Android release signing'
  if (!source.includes(signingMarker)) {
    const buildTypesAnchor = '    buildTypes {'
    if (!source.includes(buildTypesAnchor)) {
      throw new Error(`Unable to configure Android release signing: missing buildTypes block in ${buildFile}`)
    }

    const signingBlock = [
      signingMarker,
      '    signingConfigs {',
      '        create("release") {',
      '            val keystorePropertiesFile = rootProject.file("keystore.properties")',
      '            require(keystorePropertiesFile.exists()) {',
      '                "Missing Android release signing properties: ${keystorePropertiesFile.path}"',
      '            }',
      '            val keystoreProperties = Properties().apply {',
      '                FileInputStream(keystorePropertiesFile).use { load(it) }',
      '            }',
      '            keyAlias = keystoreProperties.getProperty("keyAlias")',
      '            keyPassword = keystoreProperties.getProperty("keyPassword")',
      '            storeFile = file(keystoreProperties.getProperty("storeFile"))',
      '            storePassword = keystoreProperties.getProperty("storePassword")',
      '        }',
      '    }',
      '',
    ].join('\n')
    source = source.replace(buildTypesAnchor, `${signingBlock}${buildTypesAnchor}`)
  }

  const signingConfigRule = '            signingConfig = signingConfigs.getByName("release")'
  if (!source.includes(signingConfigRule)) {
    const releaseAnchor = '        getByName("release") {'
    if (!source.includes(releaseAnchor)) {
      throw new Error(`Unable to configure Android release signing: missing release build type in ${buildFile}`)
    }
    source = source.replace(releaseAnchor, `${releaseAnchor}\n${signingConfigRule}`)
  }

  fs.writeFileSync(buildFile, source)
}

const syncAndroidIcons = () => {
  if (process.argv[2] !== 'android') return

  const sourceRoot = path.join(desktopDir, 'src-tauri', 'icons', 'android')
  const targetRoot = path.join(desktopDir, 'src-tauri', 'gen', 'android', 'app', 'src', 'main', 'res')
  if (!fs.existsSync(sourceRoot) || !fs.existsSync(targetRoot)) return

  for (const sourcePath of fs.readdirSync(sourceRoot, { recursive: true, withFileTypes: true })) {
    if (!sourcePath.isFile()) continue
    const sourceFile = path.join(sourcePath.parentPath, sourcePath.name)
    const relativePath = path.relative(sourceRoot, sourceFile)
    const targetFile = path.join(targetRoot, relativePath)
    fs.mkdirSync(path.dirname(targetFile), { recursive: true })
    fs.copyFileSync(sourceFile, targetFile)
  }
}

const syncAndroidActivity = () => {
  if (process.argv[2] !== 'android') return
  const targetDir = path.join(desktopDir, 'src-tauri', 'gen', 'android', 'app', 'src', 'main', 'java', 'com', 'yueli', 'bdl')
  if (!fs.existsSync(targetDir)) return
  const source = path.join(desktopDir, 'src-tauri', 'android', 'MainActivity.kt')
  const target = path.join(targetDir, 'MainActivity.kt')
  const content = fs.readFileSync(source, 'utf8')
  if (!fs.existsSync(target) || fs.readFileSync(target, 'utf8') !== content) fs.writeFileSync(target, content)
}

configureAndroidJava()
configureAndroidMedia()
configureAndroidReleaseSigning()
syncAndroidIcons()
syncAndroidActivity()

await import('@tauri-apps/cli/tauri.js')
