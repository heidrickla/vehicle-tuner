plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

// The built-in relay pairings, from the environment that tools/install-phone-app.sh sets (RELAY,
// RELAY_NAME, RELAY_TOKEN, and SENSOR_RELAY_NAME, SENSOR_RELAY_TOKEN for the sensor session).
// Without them the app is built unpaired: it keeps whatever pairing the phone holds. The root
// build refuses a token unless the build and gradle's project cache are outside the checkout.
fun relayValue(key: String) = "\"" + (System.getenv(key) ?: "").trim() + "\""

android {
    namespace = "com.heidrickla.vehicletuner.bridge"
    compileSdk {
        version = release(37) {
            minorApiLevel = 1
        }
    }

    defaultConfig {
        applicationId = "com.heidrickla.vehicletuner.bridge"
        minSdk = 31
        targetSdk = 37
        versionCode = 4
        versionName = "0.2.2"
        buildConfigField("String", "RELAY", relayValue("RELAY"))
        buildConfigField("String", "RELAY_NAME", relayValue("RELAY_NAME"))
        buildConfigField("String", "RELAY_TOKEN", relayValue("RELAY_TOKEN"))
        buildConfigField("String", "SENSOR_RELAY_NAME", relayValue("SENSOR_RELAY_NAME"))
        buildConfigField("String", "SENSOR_RELAY_TOKEN", relayValue("SENSOR_RELAY_TOKEN"))
    }

    buildTypes {
        release {
            isMinifyEnabled = false
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures {
        compose = true
        buildConfig = true
    }
}

// ManifestTest reads the manifest and SensorLinesTest the stream fixture the Rust reader shares,
// so an edit to either reruns the unit tests.
tasks.withType<Test>().configureEach {
    inputs.file("src/main/AndroidManifest.xml")
    inputs.file("../../crates/vt-log/tests/fixtures/phone-sensors.jsonl")
}

dependencies {
    implementation(project(":relay-client"))
    implementation(project(":qr"))
    implementation(platform("androidx.compose:compose-bom:2026.12.00"))
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.core:core-ktx:1.15.0")
    implementation("androidx.activity:activity-compose:1.10.1")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.10.2")
    implementation("androidx.security:security-crypto:1.1.0")
    implementation("androidx.camera:camera-camera2:1.6.2")
    implementation("androidx.camera:camera-lifecycle:1.6.2")
    implementation("androidx.camera:camera-view:1.6.2")

    testImplementation("junit:junit:4.13.2")
}
