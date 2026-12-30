plugins {
    `java-library`
}

base.archivesName = "nativeui"

dependencies {
    // Seulement des annotations : ce qui peut être null, vérifié par Kotlin et les éditeurs.
    api("org.jspecify:jspecify:1.0.0")
}

java {
    withSourcesJar()
    withJavadocJar()
}

tasks.withType<JavaCompile>().configureEach {
    options.release = 11
    options.encoding = "UTF-8"
    options.compilerArgs.addAll(listOf("-Xlint:all,-try", "-Werror"))
}

tasks.withType<Javadoc>().configureEach {
    (options as StandardJavadocDocletOptions).apply {
        encoding = "UTF-8"
        addBooleanOption("Xdoclint:none", true)
        addBooleanOption("quiet", true)
    }
}

// Le paquet, et la bibliothèque native d'un système à part : `-Pnatives=<dossier>`
// contient un sous-dossier par système, comme `linux-x86_64`.
publishing {
    publications {
        create<MavenPublication>("java") {
            artifactId = "nativeui"
            from(components["java"])
            pom.description = "Interfaces natives sous Windows, Linux et macOS : WinUI 3, GTK 4 et AppKit"
            providers.gradleProperty("natives").orNull?.let { natives ->
                file(natives).listFiles().orEmpty().filter { it.isDirectory }.forEach { systeme ->
                    artifact(tasks.register<Jar>("natives-${systeme.name}") {
                        archiveClassifier = "natives-${systeme.name}"
                        from(systeme) { into("ax/ibr/nativeui/native/${systeme.name}") }
                    })
                }
            }
        }
    }
}
