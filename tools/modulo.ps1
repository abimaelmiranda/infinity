# Compila o módulo do contador injetado, em 64 e em 32 bits, e o deixa ao lado do infinity.exe.
# O de 32 bits precisa, uma vez, de: rustup target add i686-pc-windows-msvc
# Exemplo: .\tools\modulo.ps1 -Final        Sem -Final, compila para os testes, com os jogos falsos.
param([switch]$Final)
$ErrorActionPreference = 'Stop'
$velho = 'i686-pc-windows-msvc'
$modo = if ($Final) { '--release' } else { '--examples' }
$pasta = if ($Final) { 'release' } else { 'debug' }
Push-Location "$PSScriptRoot\.."
try {
  foreach ($alvo in @(), @('--target', $velho)) {
    cargo build --package infinity-overlay --lib $modo @alvo
    if ($LASTEXITCODE) { throw 'O módulo não compilou.' }
  }
  $saida = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
  Copy-Item "$saida\$velho\$pasta\infinity_overlay.dll" "$saida\$pasta\infinity_overlay32.dll" -Force
  Get-Item "$saida\$pasta\infinity_overlay*.dll" | ForEach-Object { "$($_.Name)  $([math]::Round($_.Length / 1KB)) KB" }
} finally { Pop-Location }
