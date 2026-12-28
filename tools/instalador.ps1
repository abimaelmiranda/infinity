# Monta o instalador, a versão portátil e o pacote de atualização, com o Velopack.
# Precisa da ferramenta dele, uma vez: dotnet tool install --global vpk --version 1.2.161
# -Repositorio é de onde o app busca versões novas (https://github.com/dono/nome). Sem ele, o app não se atualiza.
# Para as pessoas baixarem só a diferença, deixe em -Saida os pacotes da versão anterior.
# Exemplo: .\tools\instalador.ps1 -Repositorio https://github.com/dono/nome
param([string]$Repositorio, [string]$Saida = "$PSScriptRoot\..\target\instalador", [string]$Vpk = 'vpk')
$ErrorActionPreference = 'Stop'
Push-Location "$PSScriptRoot\.."
$antes = $env:INFINITY_REPOSITORY, $env:CARGO_PROFILE_RELEASE_DEBUG, $env:CARGO_PROFILE_RELEASE_STRIP
try {
  $versao = [regex]::Match((Get-Content Cargo.toml -Raw), '(?m)^version = "(.+?)"').Groups[1].Value
  $env:INFINITY_REPOSITORY = if ($Repositorio) { $Repositorio } else { $null }
  # Os símbolos saem em um .pdb à parte: sem eles, o relatório de uma falha não diz a linha do erro.
  $env:CARGO_PROFILE_RELEASE_DEBUG = 'line-tables-only'; $env:CARGO_PROFILE_RELEASE_STRIP = 'none'
  .\tools\modulo.ps1 -Final
  cargo build --release
  if ($LASTEXITCODE) { throw 'O app não compilou.' }
  $pronto = if ($env:CARGO_TARGET_DIR) { "$env:CARGO_TARGET_DIR\release" } else { 'target\release' }
  $simbolos = "target\simbolos\$versao"
  New-Item -ItemType Directory -Force $simbolos | Out-Null
  Copy-Item "$pronto\infinity.pdb", "$pronto\infinity.exe" $simbolos -Force
  # Só o que vai para a pessoa: a pasta do cargo tem muito mais.
  $pacote = Join-Path ([IO.Path]::GetTempPath()) "infinity-pacote-$PID"
  New-Item -ItemType Directory -Force $pacote | Out-Null
  foreach ($arquivo in 'infinity.exe', 'infinity-sensores.exe', 'infinity_overlay.dll', 'infinity_overlay32.dll') {
    Copy-Item "$pronto\$arquivo" $pacote
  }
  & $Vpk pack --runtime win-x64 --packId Infinity --packTitle Infinity --packVersion $versao --packDir $pacote --mainExe infinity.exe `
    --icon assets\infinity.ico --outputDir $Saida
  if ($LASTEXITCODE) { throw 'O Velopack não montou o pacote.' }
  # O instalador é o próprio app com o do Velopack no fim: marca, tamanho e conteúdo, como src/installer/payload.rs lê.
  $velopack = Join-Path $Saida 'Infinity-win-Setup.exe'
  $instalador = Join-Path $Saida 'Infinity-Instalador.exe'
  Copy-Item "$pacote\infinity.exe" $instalador -Force
  $marca = [Text.Encoding]::ASCII.GetBytes("INFINITY-PACOTE`0")
  $conteudo = [IO.File]::ReadAllBytes((Resolve-Path $velopack))
  $fim = [IO.File]::Open((Resolve-Path $instalador), 'Append')
  try { foreach ($parte in $marca, [BitConverter]::GetBytes([uint64]$conteudo.Length), $conteudo) { $fim.Write($parte, 0, $parte.Length) } }
  finally { $fim.Dispose() }
  # Só o nosso pergunta a pasta: o do Velopack iria direto para o AppData.
  Remove-Item $velopack
  Get-ChildItem $Saida -File | ForEach-Object { "$($_.Name)  $([math]::Round($_.Length / 1MB, 1)) MB" }
} finally {
  $env:INFINITY_REPOSITORY, $env:CARGO_PROFILE_RELEASE_DEBUG, $env:CARGO_PROFILE_RELEASE_STRIP = $antes
  if ($pacote) { Remove-Item $pacote -Recurse -Force -ErrorAction SilentlyContinue }
  Pop-Location
}
