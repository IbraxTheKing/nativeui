# Installe Swift sur une machine de CI Windows, depuis l'installeur officiel, et le rend
# visible des étapes suivantes. Linux et macOS l'ont déjà.
$ErrorActionPreference = "Stop"
$version = "6.2.4"
$url = "https://download.swift.org/swift-$version-release/windows10/swift-$version-RELEASE/swift-$version-RELEASE-windows10.exe"
$installeur = "$env:RUNNER_TEMP\swift.exe"
$ProgressPreference = "SilentlyContinue"
Invoke-WebRequest $url -OutFile $installeur
$p = Start-Process $installeur -ArgumentList "/quiet", "/norestart" -Wait -PassThru
if ($p.ExitCode -notin 0, 3010) { throw "Installation de Swift : code $($p.ExitCode)" }

# L'installeur règle l'environnement de l'utilisateur, que cette session ne relit pas.
foreach ($cible in "Machine", "User") {
    $variables = [Environment]::GetEnvironmentVariables($cible)
    foreach ($dossier in "$($variables["Path"])".Split(";")) {
        if ($dossier -match "Swift") { $dossier >> $env:GITHUB_PATH }
    }
    if ($variables["SDKROOT"]) { "SDKROOT=$($variables["SDKROOT"])" >> $env:GITHUB_ENV }
}
