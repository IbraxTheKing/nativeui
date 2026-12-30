import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    kotlin("jvm")
}

base.archivesName = "nativeui-kotlin-coroutines"

dependencies {
    api(project(":java"))
    api("org.jetbrains.kotlinx:kotlinx-coroutines-core:1.10.2")
}

java {
    withSourcesJar()
    // Vide, mais Maven Central en demande un.
    withJavadocJar()
}

tasks.withType<JavaCompile>().configureEach { options.release = 11 }

kotlin {
    explicitApi()
    compilerOptions {
        jvmTarget = JvmTarget.JVM_11
        freeCompilerArgs.add("-Xjdk-release=11")
        allWarningsAsErrors = true
    }
}

publishing {
    publications {
        create<MavenPublication>("kotlin") {
            artifactId = "nativeui-kotlin-coroutines"
            from(components["java"])
            pom.description = "NativeUI avec les coroutines de Kotlin"
        }
    }
}
