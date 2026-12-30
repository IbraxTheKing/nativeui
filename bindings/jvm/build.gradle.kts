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
