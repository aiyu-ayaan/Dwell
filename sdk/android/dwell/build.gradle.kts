plugins {
    alias(libs.plugins.android.library)
    `maven-publish`
}

android {
    namespace = "io.github.aiyuayaan.dwell"
    // What WorkManager asks of an app, and not the newest that this is compiled with.
    defaultConfig.aarMetadata.minCompileSdk = 35
    publishing.singleVariant("release") { withSourcesJar() }
}

dependencies {
    implementation(libs.work.runtime)
    testImplementation(libs.work.testing)
    testImplementation(libs.robolectric)
    testImplementation(libs.junit)
}

// The cases stay in the contract folder, so all libraries run the same file.
tasks.withType<Test>().configureEach {
    val cases = rootDir.resolve("../../contract/cases.json")
    inputs.file(cases).withPathSensitivity(PathSensitivity.NONE)
    systemProperty("dwell.cases", cases.path)
    // Java, unlike Android, sends a POST again by itself when the connection was cut.
    systemProperty("sun.net.http.retryPost", "false")
}

afterEvaluate { publishing.publications.register<MavenPublication>("release") { from(components["release"]) } }
