import com.android.build.api.dsl.CommonExtension
import com.android.build.api.dsl.LibraryExtension
import org.jetbrains.kotlin.gradle.dsl.ExplicitApiMode
import org.jetbrains.kotlin.gradle.dsl.KotlinAndroidProjectExtension

plugins {
    alias(libs.plugins.android.library) apply false
    alias(libs.plugins.android.application) apply false
    alias(libs.plugins.compose) apply false
}

// A disk without links or permissions, for example NTFS, needs the output elsewhere: -Pdwell.build=$HOME/.cache/dwell-android
val output = providers.gradleProperty("dwell.build")

allprojects {
    group = "io.github.aiyu-ayaan"
    version = "0.1.0"
    if (output.isPresent) layout.buildDirectory = file("${output.get()}/$name")
}

subprojects {
    afterEvaluate {
        extensions.configure<CommonExtension>("android") {
            compileSdk = 37
            // The lowest that WorkManager 2.12 allows.
            defaultConfig.minSdk = 24
            lint.warningsAsErrors = true
            // New versions of other libraries must not break a build that did not change.
            lint.disable += setOf("GradleDependency", "NewerVersionAvailable", "AndroidGradlePluginVersion")
            testOptions.unitTests.isIncludeAndroidResources = true
        }
        extensions.configure<KotlinAndroidProjectExtension>("kotlin") {
            compilerOptions.allWarningsAsErrors = true
            if (extensions.findByType<LibraryExtension>() != null) explicitApi = ExplicitApiMode.Strict
        }
        tasks.withType<Test>().configureEach { maxHeapSize = "2g" }
    }
}
