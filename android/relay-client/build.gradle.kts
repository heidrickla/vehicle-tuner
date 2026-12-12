plugins {
    id("com.android.library")
}

android {
    namespace = "com.heidrickla.relayclient"
    compileSdk = 37

    defaultConfig {
        minSdk = 31
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

// RelayInteropTest runs against a real console-relay only when CONSOLE_RELAY_E2E names its data directory.
tasks.withType<Test>().configureEach {
    System.getenv("CONSOLE_RELAY_E2E")?.let { environment("CONSOLE_RELAY_E2E", it) }
    inputs.property("relayE2e", System.getenv("CONSOLE_RELAY_E2E") ?: "")
}

dependencies {
    implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.13.0")

    testImplementation("junit:junit:4.13.2")
}
