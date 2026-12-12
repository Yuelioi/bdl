plugins {
    id("com.android.library")
}

android {
    namespace = "com.yueli.bdl.media"
    compileSdk = 37
    defaultConfig { minSdk = 24 }

    val mediaDir = providers.environmentVariable("BDL_ANDROID_MEDIA_DIR")
    sourceSets.getByName("main") {
        jniLibs.srcDir(mediaDir.map { file("$it/jniLibs") })
        assets.srcDir(mediaDir.map { file("$it/assets") })
    }
}
