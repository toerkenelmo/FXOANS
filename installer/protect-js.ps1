# Stages the packages into dist\packages and makes our own OANS JavaScript hard to read:
# strips every comment and all indentation, so the shipped map code carries none of the
# explanations that make it easy to follow or to feed to an AI. It stays valid JavaScript
# (nothing but comments and whitespace is removed), so it runs unchanged in the simulator.
# Only our own packages are touched; the FlyByWire (GPL) code is copied as-is.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$src = Join-Path $root 'packages'
$dist = Join-Path $root 'dist\packages'

if (Test-Path $dist) { Remove-Item $dist -Recurse -Force }
New-Item -ItemType Directory -Force -Path $dist | Out-Null
Copy-Item (Join-Path $src '*') $dist -Recurse -Force

# Remove // and /* */ comments without touching strings (so http:// and regexes survive).
function Remove-JsComments([string]$text) {
    $sb = New-Object System.Text.StringBuilder
    $n = $text.Length
    $state = 0  # 0 code, 1 '..', 2 "..", 3 line comment, 4 block comment
    for ($i = 0; $i -lt $n; $i++) {
        $c = $text[$i]
        $d = if ($i + 1 -lt $n) { $text[$i + 1] } else { "`0" }
        switch ($state) {
            0 {
                if ($c -eq '/' -and $d -eq '/') { $state = 3; $i++ }
                elseif ($c -eq '/' -and $d -eq '*') { $state = 4; $i++ }
                elseif ($c -eq "'") { [void]$sb.Append($c); $state = 1 }
                elseif ($c -eq '"') { [void]$sb.Append($c); $state = 2 }
                else { [void]$sb.Append($c) }
            }
            1 {
                [void]$sb.Append($c)
                if ($c -eq '\') { [void]$sb.Append($d); $i++ }
                elseif ($c -eq "'") { $state = 0 }
            }
            2 {
                [void]$sb.Append($c)
                if ($c -eq '\') { [void]$sb.Append($d); $i++ }
                elseif ($c -eq '"') { $state = 0 }
            }
            3 { if ($c -eq "`n") { [void]$sb.Append("`n"); $state = 0 } }
            4 { if ($c -eq '*' -and $d -eq '/') { $i++; $state = 0 } }
        }
    }
    # Drop indentation and blank lines left behind; keep line breaks so semicolon
    # insertion is unchanged.
    $lines = $sb.ToString() -split "`r?`n" | ForEach-Object { $_.Trim() } | Where-Object { $_ -ne '' }
    return ($lines -join "`n")
}

$ours = 'msfs-a350-oans', 'msfs-a320-oans'
$count = 0
foreach ($pkg in $ours) {
    Get-ChildItem (Join-Path $dist $pkg) -Recurse -Filter *.js | ForEach-Object {
        $out = Remove-JsComments ([IO.File]::ReadAllText($_.FullName))
        [IO.File]::WriteAllText($_.FullName, $out)
        $count++
    }
}
Write-Host "protect-js: $count script(s) in $($ours -join ', ') obfuscated into dist\packages"
