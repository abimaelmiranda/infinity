# Abre o Infinity em janela, manda teclas só para ele e salva capturas da própria janela.
# Passos: foto:nome, quadro:nome (sem esperar, para animações), espera:segundos, texto:palavra, ou uma tecla de $teclas.
# Exemplo: .\tools\captura.ps1 -Passos "foto:inicio","right","right","foto:lado" -Saida C:\temp\fotos
param([string[]]$Passos = @("foto:inicio"), [Parameter(Mandatory)][string]$Saida, [string]$Exe = "$PSScriptRoot\..\target\debug\infinity.exe", [int]$Espera = 6, [switch]$DaTela, [switch]$TelaCheia)
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Janela {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint flags);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
}
'@
[void][Janela]::SetProcessDPIAware()
$teclas = @{ left=0x25; up=0x26; right=0x27; down=0x28; enter=0x0D; esc=0x1B; m=0x4D; o=0x4F; f=0x46; e=0x45; q=0x51; pagedown=0x22; pageup=0x21; backspace=0x08 }
function Tecla($h, [int]$vk) {
  [void][Janela]::PostMessageW($h, 0x100, [IntPtr]$vk, [IntPtr]1); [void][Janela]::PostMessageW($h, 0x101, [IntPtr]$vk, [IntPtr]0xC0000001L)
  Start-Sleep -Milliseconds 120
}
New-Item -ItemType Directory -Force $Saida | Out-Null
# Não toma o lugar do que a pessoa está fazendo.
$quieto = $env:INFINITY_QUIET; $env:INFINITY_QUIET = '1'
$p = if ($TelaCheia) { Start-Process $Exe -PassThru } else { Start-Process $Exe -ArgumentList '--janela' -PassThru }
try {
  for ($i = 0; $i -lt 40 -and $p.MainWindowHandle -eq 0; $i++) { Start-Sleep -Milliseconds 250; $p.Refresh() }
  if ($p.MainWindowHandle -eq 0) { throw 'a janela não abriu' }
  $h = $p.MainWindowHandle
  Start-Sleep $Espera
  foreach ($passo in $Passos) {
    $p.Refresh(); if ($p.HasExited) { throw "fechou sozinho com código $($p.ExitCode)" }
    if ($passo -like 'foto:*' -or $passo -like 'quadro:*') {
      if ($passo -like 'foto:*') { Start-Sleep -Milliseconds 900 }
      $r = New-Object Janela+R; [void][Janela]::GetWindowRect($h, [ref]$r)
      $bmp = New-Object Drawing.Bitmap ($r.r - $r.l), ($r.b - $r.t)
      $g = [Drawing.Graphics]::FromImage($bmp)
      if ($DaTela) { $g.CopyFromScreen($r.l, $r.t, 0, 0, $bmp.Size) }
      else { $dc = $g.GetHdc(); [void][Janela]::PrintWindow($h, $dc, 2); $g.ReleaseHdc($dc) }
      $g.Dispose()
      $bmp.Save((Join-Path $Saida ($passo.Split(':', 2)[1] + '.png'))); $bmp.Dispose()
    } elseif ($passo -like 'espera:*') { Start-Sleep ([int]$passo.Substring(7)) }
    elseif ($passo -like 'texto:*') { foreach ($letra in $passo.Substring(6).ToUpper().ToCharArray()) { Tecla $h ([int]$letra) } }
    else { Tecla $h $teclas[$passo] }
  }
  $p.Refresh(); "memoria: $([int]($p.WorkingSet64 / 1MB)) MB"
} finally { $env:INFINITY_QUIET = $quieto; if (-not $p.HasExited) { [void]$p.CloseMainWindow(); if (-not $p.WaitForExit(4000)) { $p.Kill() } } }
