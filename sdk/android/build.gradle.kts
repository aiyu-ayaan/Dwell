import com.android.build.api.dsl.CommonExtension
import com.android.build.api.dsl.LibraryExtension
import com.vanniktech.maven.publish.AndroidSingleVariantLibrary
import com.vanniktech.maven.publish.JavadocJar
import com.vanniktech.maven.publish.MavenPublishBaseExtension
import com.vanniktech.maven.publish.SourcesJar
import org.jetbrains.kotlin.gradle.dsl.ExplicitApiMode
import org.jetbrains.kotlin.gradle.dsl.KotlinAndroidProjectExtension

plugins {
    alias(libs.plugins.android.library) apply false
    alias(libs.plugins.android.application) apply false
    alias(libs.plugins.compose) apply false
    alias(libs.plugins.maven.publish) apply false
}

// A disk without links or permissions, for example NTFS, needs the output elsewhere: -Pdwell.build=$HOME/.cache/dwell-android
val output = providers.gradleProperty("dwell.build")

allprojects {
    group = "io.github.aiyu-ayaan"
    version = "0.1.0-alpha.2"
    if (output.isPresent) layout.buildDirectory = file("${output.get()}/$name")
}

subprojects {
    pluginManager.withPlugin("com.vanniktech.maven.publish") {
        extensions.configure<MavenPublishBaseExtension>("mavenPublishing") {
            configure(AndroidSingleVariantLibrary(JavadocJar.Empty(), SourcesJar.Sources(), "release"))
            publishToMavenCentral(automaticRelease = true)
            // Maven Central wants signatures. publishToMavenLocal works without a key.
            if (providers.gradleProperty("signingInMemoryKey").isPresent) signAllPublications()
            pom {
                name = project.name
                description = when (project.name) {
                    "dwell" -> "Usage events, remote controls and feedback for a Dwell server that a company hosts itself."
                    else -> "A ready feedback dialog in Jetpack Compose for the library dwell."
                }
                url = "https://github.com/aiyu-ayaan/Dwell"
                licenses { license { name = "MIT"; url = "https://opensource.org/license/mit" } }
                developers { developer { id = "aiyu-ayaan"; url = "https://github.com/aiyu-ayaan" } }
                scm {
                    url = "https://github.com/aiyu-ayaan/Dwell"
                    connection = "scm:git:https://github.com/aiyu-ayaan/Dwell.git"
                    developerConnection = "scm:git:ssh://git@github.com/aiyu-ayaan/Dwell.git"
                }
            }
        }
    }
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
