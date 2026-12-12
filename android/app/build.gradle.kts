plugins {
    id("com.android.application")
}

android {
    namespace = "net.nennneko5787.dragondaughter"
    compileSdk = 35

    defaultConfig {
        applicationId = "net.nennneko5787.dragondaughter"
        minSdk = 24
        targetSdk = 35
        versionCode = 1
        versionName = "0.1.0"
    }

    signingConfigs {
        create("release") {
            val path = System.getenv("DRAGONDAUGHTER_KEYSTORE")
            if (path != null) {
                storeFile = file(path)
                storePassword = System.getenv("DRAGONDAUGHTER_KEYSTORE_PASSWORD")
                keyAlias = System.getenv("DRAGONDAUGHTER_KEY_ALIAS") ?: "dragondaughter"
                keyPassword = System.getenv("DRAGONDAUGHTER_KEY_PASSWORD") ?: storePassword
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            isShrinkResources = false
            signingConfig = signingConfigs.getByName("release").takeIf { it.storeFile != null }
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_1_8
        targetCompatibility = JavaVersion.VERSION_1_8
    }

    packaging {
        jniLibs {
            useLegacyPackaging = false
        }
    }
}
