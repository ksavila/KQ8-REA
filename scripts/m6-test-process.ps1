#Requires -Version 7.0

function Invoke-LoggedTestProcess {
    param(
        [Parameter(Mandatory)][Diagnostics.ProcessStartInfo]$StartInfo,
        [Parameter(Mandatory)][string]$LogPath,
        [Parameter(Mandatory)][ValidateRange(1,86400)][int]$TimeoutSeconds
    )

    $StartInfo.UseShellExecute = $false
    $StartInfo.RedirectStandardInput = $true
    $StartInfo.RedirectStandardOutput = $true
    $StartInfo.RedirectStandardError = $true
    $process = [Diagnostics.Process]::Start($StartInfo)
    try {
        $process.StandardInput.Close()
        $stdout = $process.StandardOutput.ReadToEndAsync()
        $stderr = $process.StandardError.ReadToEndAsync()
        $timedOut = !$process.WaitForExit($TimeoutSeconds * 1000)
        if ($timedOut -and !$process.HasExited) {
            try { $process.Kill($true) }
            catch { if (!$process.HasExited) { throw } }
        }

        # A descendant may still have a pipe open after the test has exited.
        $outputClosed = [Threading.Tasks.Task]::WaitAll(
            [Threading.Tasks.Task[]]@($stdout, $stderr), 5000
        )
        $report = @(
            if ($stdout.IsCompletedSuccessfully) { $stdout.Result }
            if ($stderr.IsCompletedSuccessfully) { $stderr.Result }
            if (!$outputClosed) { 'A test output pipe did not close.' }
            if ($timedOut) { "Test exceeded its $TimeoutSeconds-second deadline." }
        ) -join [Environment]::NewLine
        Set-Content -LiteralPath $LogPath -Value $report -Encoding utf8NoBOM
        if ($timedOut) { throw "Test timed out after $TimeoutSeconds seconds. See $LogPath" }
        if (!$outputClosed) { throw "Test output did not close. See $LogPath" }

        [pscustomobject]@{ ExitCode = $process.ExitCode; Report = $report }
    } finally {
        try {
            if (!$process.HasExited) {
                try { $process.Kill($true) }
                catch { if (!$process.HasExited) { throw } }
                $null = $process.WaitForExit(5000)
            }
        } finally {
            $process.Dispose()
        }
    }
}
