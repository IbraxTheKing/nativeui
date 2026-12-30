import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    kotlin("jvm")
}

base.archivesName = "nativeui-kotlin"

dependencies {
    api(project(":java"))
    testImplementation(project(":coroutines"))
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

// Les exemples de examples/kotlin.
kotlin.sourceSets.matching { it.name == "exemples" }.configureEach { kotlin.srcDir(rootDir.resolve("../../examples/kotlin")) }

publishing {
    publications {
        create<MavenPublication>("kotlin") {
            artifactId = "nativeui-kotlin"
            from(components["java"])
            pom.description = "NativeUI pour Kotlin : propriétés et constructeurs avec bloc"
        }
    }
}
