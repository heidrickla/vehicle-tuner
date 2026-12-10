plugins {
    id("com.android.application") version "9.4.1" apply false
    id("com.android.library") version "9.5.3" apply false
    id("org.jetbrains.kotlin.plugin.compose") version "2.4.21" apply false
}

// A build that carries the relay token goes outside the checkout (-PbuildRoot), so no file in the tree holds it.
providers.gradleProperty("buildRoot").orNull?.let { root ->
    allprojects { layout.buildDirectory.set(file("$root/$name")) }
}

// The build itself refuses a token unless every project's build directory and gradle's project
// cache (whose execution history records task inputs) are outside the checkout and the build cache
// is off, and refuses one in a build marked -Punpaired. It runs before any task, so a refused
// build writes no token.
val tokenKeys = listOf("RELAY_TOKEN", "SENSOR_RELAY_TOKEN")
val heldTokens = tokenKeys.filter { !System.getenv(it).isNullOrBlank() }
if (heldTokens.isNotEmpty()) {
    if (providers.gradleProperty("unpaired").isPresent) {
        throw GradleException("$heldTokens set in an unpaired build; nothing built")
    }
    // The shared build cache (~/.gradle/caches) keeps task outputs, BuildConfig included.
    if (gradle.startParameter.isBuildCacheEnabled) {
        throw GradleException("$heldTokens set with the build cache on; build with --no-build-cache (tools/install-phone-app.sh); nothing built")
    }
    val checkout = rootDir.parentFile.canonicalFile.toPath()
    val projectCache = gradle.startParameter.projectCacheDir ?: rootDir.resolve(".gradle")
    gradle.projectsEvaluated {
        val inside = (rootProject.allprojects.map { it.layout.buildDirectory.get().asFile } + projectCache)
            .filter { it.canonicalFile.toPath().startsWith(checkout) }
        if (inside.isNotEmpty()) {
            throw GradleException(
                "$heldTokens set while ${inside.joinToString()} is inside the checkout $checkout; " +
                    "build with -PbuildRoot and --project-cache-dir outside it (tools/install-phone-app.sh); nothing built",
            )
        }
    }
}
