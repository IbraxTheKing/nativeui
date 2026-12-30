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

// Les scénarios de docs/ffi/conformite.md, sans affichage puis sur l'interface du
// système. `NATIVEUI_JNI` : la bibliothèque à essayer.
for (native in listOf(false, true)) {
    tasks.register<JavaExec>(if (native) "conformiteNative" else "conformite") {
        group = "verification"
        description = "Scénarios de conformité" + if (native) ", interface réelle du système" else ", sans affichage"
        mainClass = "Conformite"
        classpath = sourceSets.test.get().runtimeClasspath
        if (native) args("natif")
        providers.environmentVariable("NATIVEUI_JNI").orNull?.let { systemProperty("nativeui.library", it) }
        jvmArgs("-Xcheck:jni")
        // Sans langue choisie, Java refuserait les noms de fichiers accentués.
        if (System.getProperty("os.name") == "Linux") environment("LC_ALL", "C.UTF-8")
        // AppKit veut le premier thread du processus.
        if (native && System.getProperty("os.name").startsWith("Mac")) jvmArgs("-XstartOnFirstThread")
        outputs.upToDateWhen { false }
    }
}

// Les exemples : compilés avec les essais, lancés par `:java:exemple -Pnom=Taches`.
val exemples by sourceSets.creating {
    java.srcDir(rootDir.resolve("../../examples/java"))
    compileClasspath += sourceSets.main.get().output + configurations.compileClasspath.get()
    runtimeClasspath += output + compileClasspath
}
tasks.check { dependsOn(exemples.classesTaskName) }
tasks.register<JavaExec>("exemple") {
    group = "application"
    description = "Lance un exemple : -Pnom=Taches"
    mainClass = providers.gradleProperty("nom").orElse("Bonjour")
    classpath = exemples.runtimeClasspath
    providers.environmentVariable("NATIVEUI_JNI").orNull?.let { systemProperty("nativeui.library", it) }
    if (System.getProperty("os.name").startsWith("Mac")) jvmArgs("-XstartOnFirstThread")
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
                        from(systeme) { into("org/nativeui/native/${systeme.name}") }
                    })
                }
            }
        }
    }
}
