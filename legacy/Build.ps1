$ErrorActionPreference="Stop"
$settings = Join-Path $PSScriptRoot 'LocalSettings.cs'
if (-not (Test-Path -LiteralPath $settings)) {
    $settings = Join-Path $PSScriptRoot 'LocalSettings.example.cs'
    Write-Warning 'Building with example settings. Copy LocalSettings.example.cs to LocalSettings.cs and customize for your PC.'
}
$fx="$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319"
& "$fx\csc.exe" /nologo /target:winexe /platform:x64 /optimize+ /out:"$PSScriptRoot\DevPanel.exe" /r:"$fx\System.Xaml.dll" /r:"$fx\WPF\WindowsBase.dll" /r:"$fx\WPF\PresentationCore.dll" /r:"$fx\WPF\PresentationFramework.dll" "$PSScriptRoot\DevPanel.cs" "$settings"
if ($LASTEXITCODE -ne 0) {throw "Compilation failed"}
