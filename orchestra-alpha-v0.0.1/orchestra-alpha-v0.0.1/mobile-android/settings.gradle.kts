pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}
dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        val mlkitRepoDir = listOfNotNull(
            providers.gradleProperty("mlkitMavenDir").orNull,
            System.getenv("ORCHESTRA_MLKIT_M2"),
            "${System.getProperty("user.home")}/.local/share/orchestra/mlkit-m2",
            "/tmp/mlkit-m2"
        ).map { file(it) }.firstOrNull { it.isDirectory }
        if (mlkitRepoDir != null) {
            maven {
                url = mlkitRepoDir.toURI()
                content {
                    includeGroup("com.google.mlkit")
                    includeGroup("com.google.android.gms")
                    includeGroup("com.google.android.datatransport")
                    includeGroup("com.google.firebase")
                    includeGroup("com.google.guava")
                    includeGroup("com.google.code.findbugs")
                    includeGroup("org.checkerframework")
                    includeGroup("com.google.errorprone")
                    includeGroup("com.google.j2objc")
                    includeGroup("org.sonatype.oss")
                    includeGroup("javax.inject")
                    includeGroup("com.google.auto.value")
                    includeModule("org.jetbrains.kotlin", "kotlin-stdlib")
                    includeModule("org.jetbrains.kotlin", "kotlin-stdlib-common")
                    includeModule("org.jetbrains.kotlinx", "kotlinx-coroutines-guava")
                    includeModule("org.jetbrains.kotlinx", "kotlinx-coroutines-bom")
                }
            }
        }
        google()
        mavenCentral()
    }
}
rootProject.name = "OrchestraMobile"
include(":app")
