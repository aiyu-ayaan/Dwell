plugins {
    alias(libs.plugins.android.library)
    alias(libs.plugins.compose)
    alias(libs.plugins.maven.publish)
}

android {
    namespace = "io.github.aiyuayaan.dwell.feedback"
    resourcePrefix = "dwell_"
    buildFeatures.compose = true
}

dependencies {
    api(project(":dwell"))
    api(platform(libs.compose.bom))
    api(libs.compose.material3)
    implementation(libs.compose.preview)
    implementation(libs.viewmodel.compose)
    debugImplementation(libs.compose.tooling)
    debugImplementation(libs.compose.test.manifest)
    testImplementation(libs.compose.test)
    testImplementation(libs.robolectric)
    testImplementation(libs.junit)
}
