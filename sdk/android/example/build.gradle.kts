plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.compose)
}

android {
    namespace = "io.github.aiyuayaan.dwell.example"
    defaultConfig {
        // With 37, Android 17 asks the user before an app may reach the local network, and 10.0.2.2 is part of it. A Dwell on the internet is not.
        targetSdk = 36
        versionCode = 1
        versionName = "1.0.0"
        // ./gradlew :example:installDebug -Pdwell.url=https://dwell.example.com -Pdwell.key=app_...
        buildConfigField("String", "DWELL_URL", "\"${providers.gradleProperty("dwell.url").getOrElse("http://10.0.2.2:18080")}\"")
        buildConfigField("String", "DWELL_KEY", "\"${providers.gradleProperty("dwell.key").getOrElse("")}\"")
    }
    lint.disable += setOf("OldTargetApi", "DataExtractionRules")
    buildFeatures {
        compose = true
        buildConfig = true
    }
    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"))
            // Only to try the release build on a device. This app is never published.
            signingConfig = signingConfigs.getByName("debug")
        }
    }
}

dependencies {
    implementation(project(":dwell-feedback"))
    implementation(libs.activity.compose)
}
