plugins {
    kotlin("jvm") version "2.2.21" apply false
}

// Version et groupe communs aux paquets de la machine virtuelle Java. La version est
// celle de NativeUI, donnée par tools/empaqueter_jvm.py.
allprojects {
    group = "io.github.ibraxtheking"
    version = providers.gradleProperty("nativeuiVersion").getOrElse("0-SNAPSHOT")

    repositories { mavenCentral() }
}

// Un dépôt Maven dans un dossier : tools/empaqueter_jvm.py le livre et l'essaie. Rien
// n'est envoyé à Maven Central.
subprojects {
    apply(plugin = "maven-publish")
    // Aucun essai JUnit, ce que Gradle 9 refuse : les scénarios ont leurs tâches `conformite`.
    tasks.withType<Test>().configureEach { enabled = false }
    configure<PublishingExtension> {
        repositories {
            maven {
                name = "dossier"
                url = uri(providers.gradleProperty("depot").getOrElse(layout.buildDirectory.dir("depot").get().asFile.path))
            }
        }
        publications.withType<MavenPublication>().configureEach {
            pom {
                name = "NativeUI"
                url = "https://github.com/IbraxTheKing/nativeui"
                licenses {
                    license {
                        name = "MIT"
                        url = "https://opensource.org/license/mit"
                    }
                    license {
                        name = "Apache-2.0"
                        url = "https://www.apache.org/licenses/LICENSE-2.0"
                    }
                }
                developers { developer { name = "ib - IbraxTheKing" } }
                scm { url = "https://github.com/IbraxTheKing/nativeui" }
            }
        }
    }
}

// Java et Kotlin ont chacun leurs scénarios et leurs exemples.
for (langage in listOf("java", "kotlin")) project(":$langage") {
    val suffixe = if (langage == "kotlin") "Kt" else ""
    pluginManager.withPlugin(if (langage == "kotlin") "org.jetbrains.kotlin.jvm" else "java-library") {
        val sourceSets = the<SourceSetContainer>()

        // Les scénarios de docs/ffi/conformite.md, sans affichage puis sur l'interface du
        // système. `NATIVEUI_JNI` : la bibliothèque à essayer.
        for (native in listOf(false, true)) {
            tasks.register<JavaExec>(if (native) "conformiteNative" else "conformite") {
                group = "verification"
                description = "Scénarios de conformité" + if (native) ", interface réelle du système" else ", sans affichage"
                mainClass = "Conformite$suffixe"
                classpath = sourceSets["test"].runtimeClasspath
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

        // Les exemples : compilés par `check`, lancés par `:java:exemple -Pnom=Taches`.
        val exemples = sourceSets.create("exemples") {
            java.srcDir(rootDir.resolve("../../examples/$langage"))
            compileClasspath += sourceSets["test"].compileClasspath
            runtimeClasspath += sourceSets["test"].runtimeClasspath
        }
        tasks.named("check") { dependsOn(exemples.classesTaskName) }
        tasks.register<JavaExec>("exemple") {
            group = "application"
            description = "Lance un exemple : -Pnom=Taches"
            mainClass = providers.gradleProperty("nom").orElse("Bonjour").map { it + suffixe }
            classpath = exemples.runtimeClasspath
            providers.environmentVariable("NATIVEUI_JNI").orNull?.let { systemProperty("nativeui.library", it) }
            if (System.getProperty("os.name").startsWith("Mac")) jvmArgs("-XstartOnFirstThread")
        }
    }
}
