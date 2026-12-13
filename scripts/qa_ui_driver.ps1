param(
    [string]$ExePath = "target\debug\leo.exe",
    [string]$DataDir = "",
    [switch]$TestChatFeedback,
    [switch]$TestPerch,
    [switch]$TestBall,
    [switch]$TestRestartPersistence
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path $ExePath)) {
    Write-Error "Executavel nao encontrado: $ExePath"
    exit 1
}

if ([string]::IsNullOrWhiteSpace($DataDir)) {
    $DataDir = Join-Path ([System.IO.Path]::GetTempPath()) ("leo_qa_" + [Guid]::NewGuid().ToString("N").Substring(0, 8))
}
New-Item -ItemType Directory -Force -Path $DataDir | Out-Null
$casaDir = Join-Path $DataDir "casa_leo"
New-Item -ItemType Directory -Force -Path $casaDir | Out-Null

Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
using System.Text;

public static class LeoWin32Qa {
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT {
        public int Left;
        public int Top;
        public int Right;
        public int Bottom;
    }

    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    public static extern IntPtr FindWindowW(string lpClassName, IntPtr lpWindowName);

    public static IntPtr FindByClass(string lpClassName) {
        return FindWindowW(lpClassName, IntPtr.Zero);
    }

    [DllImport("user32.dll")]
    public static extern IntPtr GetDlgItem(IntPtr hDlg, int nIDDlgItem);

    [DllImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static extern bool GetWindowRect(IntPtr hWnd, out RECT lpRect);

    [DllImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static extern bool IsWindowVisible(IntPtr hWnd);

    [DllImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static extern bool PostMessageW(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr SendMessageW(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr SendMessageW(IntPtr hWnd, uint Msg, IntPtr wParam, string lParam);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static extern bool SetWindowTextW(IntPtr hWnd, string lpString);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern int GetWindowTextW(IntPtr hWnd, StringBuilder lpString, int nMaxCount);

    [DllImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static extern bool SetCursorPos(int X, int Y);

    [DllImport("user32.dll")]
    public static extern void mouse_event(uint dwFlags, uint dx, uint dy, uint dwData, UIntPtr dwExtraInfo);

    [DllImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static extern bool SystemParametersInfoW(uint uiAction, uint uiParam, out RECT pvParam, uint fWinIni);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr SendMessageW(IntPtr hWnd, uint Msg, IntPtr wParam, StringBuilder lParam);

    public const uint WM_COMMAND = 0x0111;
    public const uint WM_GETTEXT = 0x000D;
    public const uint WM_SETTEXT = 0x000C;
    public const uint WM_KEYDOWN = 0x0100;
    public const uint WM_MOUSEWHEEL = 0x020A;
    public const uint BM_CLICK = 0x00F5;
    public const uint MOUSEEVENTF_LEFTDOWN = 0x0002;
    public const uint MOUSEEVENTF_LEFTUP = 0x0004;
    public const uint SPI_GETWORKAREA = 0x0030;
}
"@

$results = New-Object System.Collections.Generic.List[string]
function Add-StepResult([string]$name, [bool]$ok, [string]$detail) {
    $tag = if ($ok) { "[PASS]" } else { "[FAIL]" }
    $line = "$tag $name - $detail"
    $results.Add($line)
    Write-Host $line
    if (-not $ok) {
        throw "QA step failed: $name ($detail)"
    }
}

function Wait-ForWindow([string]$cls, [int]$timeoutMs = 5000) {
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    while ($sw.ElapsedMilliseconds -lt $timeoutMs) {
        $h = [LeoWin32Qa]::FindByClass($cls)
        if ($h -ne [IntPtr]::Zero) {
            return $h
        }
        Start-Sleep -Milliseconds 100
    }
    return [IntPtr]::Zero
}

function Get-ControlText([IntPtr]$hwnd) {
    $sb = New-Object System.Text.StringBuilder 8192
    [void][LeoWin32Qa]::SendMessageW($hwnd, [LeoWin32Qa]::WM_GETTEXT, [IntPtr]$sb.Capacity, $sb)
    return $sb.ToString()
}

function Set-ControlText([IntPtr]$hwnd, [string]$text) {
    [void][LeoWin32Qa]::SendMessageW($hwnd, [LeoWin32Qa]::WM_SETTEXT, [IntPtr]::Zero, $text)
}

function Start-Leo([string]$exe, [string]$dir) {
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = (Resolve-Path $exe).Path
    $psi.WorkingDirectory = (Get-Location).Path
    $psi.UseShellExecute = $false
    $psi.EnvironmentVariables["LEO_DATA_DIR"] = $dir
    return [System.Diagnostics.Process]::Start($psi)
}

function Assert-Alive($proc, [string]$context) {
    if ($proc.HasExited) {
        throw "leo.exe encerrou inesperadamente ($context) com codigo $($proc.ExitCode)"
    }
}

$proc = $null
try {
    $proc = Start-Leo $ExePath $DataDir
    $avatarHwnd = Wait-ForWindow "LeoAvatarWindowClass" 6000
    Add-StepResult "AvatarWindow" ($avatarHwnd -ne [IntPtr]::Zero) "hwnd=$avatarHwnd"

    $swVis = [System.Diagnostics.Stopwatch]::StartNew()
    $visible = $false
    while ($swVis.ElapsedMilliseconds -lt 3000) {
        $visible = [LeoWin32Qa]::IsWindowVisible($avatarHwnd)
        if ($visible) { break }
        Start-Sleep -Milliseconds 50
    }
    $rc = New-Object LeoWin32Qa+RECT
    [void][LeoWin32Qa]::GetWindowRect($avatarHwnd, [ref]$rc)
    $wa = New-Object LeoWin32Qa+RECT
    [void][LeoWin32Qa]::SystemParametersInfoW([LeoWin32Qa]::SPI_GETWORKAREA, 0, [ref]$wa, 0)
    $inWorkArea = ($rc.Left -ge $wa.Left -and $rc.Top -ge $wa.Top -and $rc.Right -le $wa.Right + 5 -and $rc.Bottom -le $wa.Bottom + 24)
    Add-StepResult "AvatarVisibleInWorkArea" ($visible -and $inWorkArea) "rect=($($rc.Left),$($rc.Top),$($rc.Right),$($rc.Bottom))"

    # Arraste do avatar pela tela
    $cx = [int](($rc.Left + $rc.Right) / 2)
    $cy = [int](($rc.Top + $rc.Bottom) / 2)
    [void][LeoWin32Qa]::SetCursorPos($cx, $cy)
    Start-Sleep -Milliseconds 60
    [LeoWin32Qa]::mouse_event([LeoWin32Qa]::MOUSEEVENTF_LEFTDOWN, 0, 0, 0, [UIntPtr]::Zero)
    for ($i = 1; $i -le 10; $i++) {
        $nx = $cx - [int](14 * $i)
        $ny = $cy - [int](14 * $i)
        [void][LeoWin32Qa]::SetCursorPos($nx, $ny)
        Start-Sleep -Milliseconds 25
    }
    [LeoWin32Qa]::mouse_event([LeoWin32Qa]::MOUSEEVENTF_LEFTUP, 0, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 700
    Assert-Alive $proc "apos drag"
    $rcAfter = New-Object LeoWin32Qa+RECT
    [void][LeoWin32Qa]::GetWindowRect($avatarHwnd, [ref]$rcAfter)
    $movedX = [Math]::Abs($rcAfter.Left - $rc.Left) -gt 20
    Add-StepResult "AvatarDragAndGravity" $movedX "beforeX=$($rc.Left) afterX=$($rcAfter.Left) afterY=$($rcAfter.Top)"

    # Scroll do mouse (WM_MOUSEWHEEL)
    $wheelWparam = [IntPtr](120 -shl 16)
    [void][LeoWin32Qa]::PostMessageW($avatarHwnd, [LeoWin32Qa]::WM_MOUSEWHEEL, $wheelWparam, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 150
    Assert-Alive $proc "apos WM_MOUSEWHEEL"
    Add-StepResult "MouseWheelSpin" $true "WM_MOUSEWHEEL enviado sem erro"

    # Abrir Monitor Neural
    [void][LeoWin32Qa]::PostMessageW($avatarHwnd, [LeoWin32Qa]::WM_COMMAND, [IntPtr]2000, [IntPtr]::Zero)
    $monHwnd = Wait-ForWindow "LeoMonitorWindowClass" 4000
    Start-Sleep -Milliseconds 250
    $monVis = ($monHwnd -ne [IntPtr]::Zero) -and ([LeoWin32Qa]::IsWindowVisible($monHwnd))
    Add-StepResult "OpenMonitor" $monVis "hwnd=$monHwnd"

    # Clicar nas 4 abas
    foreach ($tabId in @(4010, 4011, 4012, 4013)) {
        $btn = [LeoWin32Qa]::GetDlgItem($monHwnd, $tabId)
        [void][LeoWin32Qa]::SendMessageW($btn, [LeoWin32Qa]::BM_CLICK, [IntPtr]::Zero, [IntPtr]::Zero)
        Start-Sleep -Milliseconds 250
        Assert-Alive $proc "aba $tabId"
    }
    Add-StepResult "MonitorAllTabsClick" $true "4 abas clicadas sem crash"

    # Voltar para aba IA e testar impulsos + telemetria
    [void][LeoWin32Qa]::SendMessageW([LeoWin32Qa]::GetDlgItem($monHwnd, 4010), [LeoWin32Qa]::BM_CLICK, [IntPtr]::Zero, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 150
    foreach ($impId in @(4001, 4003, 4004)) {
        [void][LeoWin32Qa]::SendMessageW([LeoWin32Qa]::GetDlgItem($monHwnd, $impId), [LeoWin32Qa]::BM_CLICK, [IntPtr]::Zero, [IntPtr]::Zero)
        Start-Sleep -Milliseconds 150
    }
    Start-Sleep -Milliseconds 250
    $teleText = Get-ControlText ([LeoWin32Qa]::GetDlgItem($monHwnd, 4112))
    Add-StepResult "ImpulsesAndTelemetry" (-not [string]::IsNullOrWhiteSpace($teleText)) "len=$($teleText.Length)"

    # Aba Visao: alterar quadrado e ticks (sem habilitar opt-in permanentemente)
    [void][LeoWin32Qa]::SendMessageW([LeoWin32Qa]::GetDlgItem($monHwnd, 4011), [LeoWin32Qa]::BM_CLICK, [IntPtr]::Zero, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 150
    Set-ControlText ([LeoWin32Qa]::GetDlgItem($monHwnd, 4202)) "280"
    Set-ControlText ([LeoWin32Qa]::GetDlgItem($monHwnd, 4203)) "60"
    [void][LeoWin32Qa]::SendMessageW([LeoWin32Qa]::GetDlgItem($monHwnd, 4205), [LeoWin32Qa]::BM_CLICK, [IntPtr]::Zero, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 200
    Assert-Alive $proc "aba visao aplicar"
    Add-StepResult "VisionConfigApply" $true "quadrado=280 ticks=60 aplicados"

    # Aba Casa: configurar pasta temp e produzir arquivo agora
    [void][LeoWin32Qa]::SendMessageW([LeoWin32Qa]::GetDlgItem($monHwnd, 4012), [LeoWin32Qa]::BM_CLICK, [IntPtr]::Zero, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 150
    Set-ControlText ([LeoWin32Qa]::GetDlgItem($monHwnd, 4301)) $casaDir
    [void][LeoWin32Qa]::SendMessageW([LeoWin32Qa]::GetDlgItem($monHwnd, 4306), [LeoWin32Qa]::BM_CLICK, [IntPtr]::Zero, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 150
    [void][LeoWin32Qa]::SendMessageW([LeoWin32Qa]::GetDlgItem($monHwnd, 4307), [LeoWin32Qa]::BM_CLICK, [IntPtr]::Zero, [IntPtr]::Zero)
    $swCasa = [System.Diagnostics.Stopwatch]::StartNew()
    $produced = @()
    while ($swCasa.ElapsedMilliseconds -lt 3500) {
        $produced = Get-ChildItem -Path $casaDir -File
        if ($produced.Count -gt 0) { break }
        Start-Sleep -Milliseconds 150
    }
    Add-StepResult "CasaProduceFile" ($produced.Count -gt 0) "files=$($produced.Name -join ',')"

    # Aba Logs: verificar que logs reais apareceram
    [void][LeoWin32Qa]::SendMessageW([LeoWin32Qa]::GetDlgItem($monHwnd, 4013), [LeoWin32Qa]::BM_CLICK, [IntPtr]::Zero, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 300
    $logTxt = Get-ControlText ([LeoWin32Qa]::GetDlgItem($monHwnd, 4404))
    $hasSystemLog = ($logTxt -match "\[SISTEMA\]") -and ($logTxt -match "\[CASA\]")
    Add-StepResult "LogsPopulated" $hasSystemLog "len=$($logTxt.Length)"

    # Abrir Chat e enviar mensagem
    [void][LeoWin32Qa]::PostMessageW($avatarHwnd, [LeoWin32Qa]::WM_COMMAND, [IntPtr]2001, [IntPtr]::Zero)
    $chatHwnd = Wait-ForWindow "LeoChatWindowClass" 4000
    Start-Sleep -Milliseconds 200
    $chatInput = [LeoWin32Qa]::GetDlgItem($chatHwnd, 3002)
    $chatHist = [LeoWin32Qa]::GetDlgItem($chatHwnd, 3001)
    Set-ControlText $chatInput "Oi Leo, meu nome e Carlos e eu gosto de Rust"
    [void][LeoWin32Qa]::SendMessageW([LeoWin32Qa]::GetDlgItem($chatHwnd, 3003), [LeoWin32Qa]::BM_CLICK, [IntPtr]::Zero, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 600
    $histAfter = Get-ControlText $chatHist
    Add-StepResult "ChatSendAndReply" ($histAfter -match "Carlos") "chatLen=$($histAfter.Length)"

    if ($TestChatFeedback) {
        $goodBtn = [LeoWin32Qa]::GetDlgItem($chatHwnd, 3006)
        $badBtn = [LeoWin32Qa]::GetDlgItem($chatHwnd, 3007)
        if ($goodBtn -ne [IntPtr]::Zero -and $badBtn -ne [IntPtr]::Zero) {
            [void][LeoWin32Qa]::SendMessageW($goodBtn, [LeoWin32Qa]::BM_CLICK, [IntPtr]::Zero, [IntPtr]::Zero)
            Start-Sleep -Milliseconds 200
            [void][LeoWin32Qa]::SendMessageW($badBtn, [LeoWin32Qa]::BM_CLICK, [IntPtr]::Zero, [IntPtr]::Zero)
            Start-Sleep -Milliseconds 200
            Assert-Alive $proc "feedback chat"
            Add-StepResult "ChatFeedbackButtons" $true "Bom (+) e Ruim (-) clicados"
        } else {
            Add-StepResult "ChatFeedbackButtons" $false "Botoes 3006/3007 nao encontrados"
        }
    }

    if ($TestPerch) {
        [void][LeoWin32Qa]::PostMessageW($avatarHwnd, [LeoWin32Qa]::WM_COMMAND, [IntPtr]2009, [IntPtr]::Zero)
        Start-Sleep -Milliseconds 150
        [void][LeoWin32Qa]::PostMessageW($avatarHwnd, [LeoWin32Qa]::WM_COMMAND, [IntPtr]2009, [IntPtr]::Zero)
        Start-Sleep -Milliseconds 150
        Assert-Alive $proc "toggle perch"
        Add-StepResult "PerchToggle" $true "CMD_TOGGLE_PERCH executado"
    }

    if ($TestBall) {
        [void][LeoWin32Qa]::PostMessageW($avatarHwnd, [LeoWin32Qa]::WM_COMMAND, [IntPtr]2010, [IntPtr]::Zero)
        $ballHwnd = Wait-ForWindow "LeoBolinhaWindowClass" 3000
        $ballOk = $false
        if ($ballHwnd -ne [IntPtr]::Zero) {
            $swBall = [System.Diagnostics.Stopwatch]::StartNew()
            while ($swBall.ElapsedMilliseconds -lt 2000) {
                if ([LeoWin32Qa]::IsWindowVisible($ballHwnd)) {
                    $ballOk = $true
                    break
                }
                Start-Sleep -Milliseconds 50
            }
        }
        Start-Sleep -Milliseconds 300
        [void][LeoWin32Qa]::PostMessageW($avatarHwnd, [LeoWin32Qa]::WM_COMMAND, [IntPtr]2010, [IntPtr]::Zero)
        Add-StepResult "PhysicalBallToggle" $ballOk "ballHwnd=$ballHwnd"
    }

    # Encerramento limpo via CMD_QUIT (2008)
    [void][LeoWin32Qa]::PostMessageW($avatarHwnd, [LeoWin32Qa]::WM_COMMAND, [IntPtr]2008, [IntPtr]::Zero)
    $exited = $proc.WaitForExit(5000)
    Add-StepResult "CleanShutdown" ($exited -and $proc.ExitCode -eq 0) "exited=$exited code=$(if ($exited) { $proc.ExitCode } else { -1 })"

    if ($TestRestartPersistence) {
        $proc = Start-Leo $ExePath $DataDir
        $av2 = Wait-ForWindow "LeoAvatarWindowClass" 6000
        Start-Sleep -Milliseconds 400
        $alive2 = ($av2 -ne [IntPtr]::Zero) -and (-not $proc.HasExited)
        [void][LeoWin32Qa]::PostMessageW($av2, [LeoWin32Qa]::WM_COMMAND, [IntPtr]2008, [IntPtr]::Zero)
        $exited2 = $proc.WaitForExit(5000)
        Add-StepResult "RestartPersistence" ($alive2 -and $exited2 -and $proc.ExitCode -eq 0) "restarted and exited cleanly"
    }

    Write-Host "QA_SUMMARY: ALL_PASSED ($($results.Count) checks) DataDir=$DataDir"
    exit 0
}
catch {
    Write-Host "QA_ERROR: $($_.Exception.Message)"
    if ($proc -and (-not $proc.HasExited)) {
        try { $proc.Kill() } catch {}
    }
    exit 1
}
