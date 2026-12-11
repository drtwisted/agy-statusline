[CmdletBinding()]
param(
    [string]$Version = "latest",
    [string]$InstallDir = "",
    [string]$BaseUrl = "",
    [string]$Repo = "drtwisted/agy-statusline"
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$BinaryName = "agy-statusline.exe"
$TargetTriple = "x86_64-pc-windows-msvc"

function Assert-SupportedArchitecture {
    $arch = $env:PROCESSOR_ARCHITECTURE
    if ([System.Environment]::Is64BitOperatingSystem -and ($arch -eq "AMD64" -or $arch -eq "X64")) {
        return
    }
    throw "Unsupported Windows architecture '$arch'. Only x64 (AMD64) is supported."
}

function Resolve-ReleaseTag {
    param(
        [string]$RequestedVersion,
        [string]$Repository,
        [string]$OverrideBaseUrl
    )

    if ($RequestedVersion -eq "latest") {
        if (-not [string]::IsNullOrWhiteSpace($OverrideBaseUrl)) {
            throw "-Version must be specified explicitly when -BaseUrl is set and -Version is 'latest'."
        }

        $apiUrl = "https://api.github.com/repos/$Repository/releases/latest"
        $headers = @{ "User-Agent" = "agy-statusline-installer" }
        $release = Invoke-RestMethod -Uri $apiUrl -Headers $headers -UseBasicParsing
        if (-not $release -or [string]::IsNullOrWhiteSpace($release.tag_name)) {
            throw "Failed to resolve latest release tag from $apiUrl."
        }
        return [string]$release.tag_name
    }

    if ($RequestedVersion.StartsWith("v")) {
        return $RequestedVersion
    }

    return "v$RequestedVersion"
}

function Download-ReleaseFile {
    param(
        [string]$SourceUrl,
        [string]$DestinationPath
    )

    $uri = [System.Uri]$SourceUrl
    if ($uri.IsFile) {
        Copy-Item -LiteralPath $uri.LocalPath -Destination $DestinationPath -Force
        return
    }

    Invoke-WebRequest -Uri $SourceUrl -OutFile $DestinationPath -UseBasicParsing
}

function Get-ExpectedSha256 {
    param(
        [string]$SumsPath,
        [string]$ArchiveFilename
    )

    $lines = Get-Content -LiteralPath $SumsPath
    foreach ($line in $lines) {
        if ($line -match '^\s*([0-9a-fA-F]{64})\s+\*?(.+?)\s*$') {
            $digest = $Matches[1].ToLowerInvariant()
            $entryName = $Matches[2].Trim()
            if ($entryName.StartsWith("./")) {
                $entryName = $entryName.Substring(2)
            }
            if ($entryName -eq $ArchiveFilename) {
                return $digest
            }
        }
    }

    throw "Checksum entry for '$ArchiveFilename' not found in SHA256SUMS.txt."
}

Assert-SupportedArchitecture

if ([string]::IsNullOrWhiteSpace($InstallDir)) {
    if ([string]::IsNullOrWhiteSpace($env:LOCALAPPDATA)) {
        throw "InstallDir was not specified and LOCALAPPDATA is unset."
    }
    $InstallDir = Join-Path $env:LOCALAPPDATA "agy-statusline\bin"
}

$Tag = Resolve-ReleaseTag -RequestedVersion $Version -Repository $Repo -OverrideBaseUrl $BaseUrl
if ([string]::IsNullOrWhiteSpace($BaseUrl)) {
    $DownloadBase = "https://github.com/$Repo/releases/download/$Tag"
} else {
    $DownloadBase = $BaseUrl.TrimEnd("/")
}

$ArchiveName = "agy-statusline-$Tag-$TargetTriple.zip"
$TempDir = Join-Path ([System.IO.Path]::GetTempPath()) ("agy-statusline-" + [System.Guid]::NewGuid().ToString("N"))

try {
    New-Item -ItemType Directory -Path $TempDir -Force | Out-Null

    $ArchivePath = Join-Path $TempDir $ArchiveName
    $SumsPath = Join-Path $TempDir "SHA256SUMS.txt"

    Write-Host "Downloading $ArchiveName ($Tag)..."
    Download-ReleaseFile -SourceUrl "$DownloadBase/$ArchiveName" -DestinationPath $ArchivePath
    Download-ReleaseFile -SourceUrl "$DownloadBase/SHA256SUMS.txt" -DestinationPath $SumsPath

    $ExpectedSha = Get-ExpectedSha256 -SumsPath $SumsPath -ArchiveFilename $ArchiveName
    $ActualSha = (Get-FileHash -LiteralPath $ArchivePath -Algorithm SHA256).Hash.ToLowerInvariant()

    if ($ActualSha -ne $ExpectedSha) {
        throw "SHA256 checksum mismatch for $ArchiveName (expected $ExpectedSha, got $ActualSha)."
    }

    $ExtractDir = Join-Path $TempDir "extract"
    Expand-Archive -LiteralPath $ArchivePath -DestinationPath $ExtractDir -Force

    $ExtractedBin = Join-Path $ExtractDir $BinaryName
    if (-not (Test-Path -LiteralPath $ExtractedBin)) {
        throw "Archive $ArchiveName did not contain $BinaryName."
    }

    New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
    $DestBin = Join-Path $InstallDir $BinaryName
    Copy-Item -LiteralPath $ExtractedBin -Destination $DestBin -Force

    Write-Host "Installed agy-statusline to $DestBin"
    $pathEntries = ($env:PATH -split ";") | ForEach-Object { $_.TrimEnd("\") }
    if ($pathEntries -notcontains $InstallDir.TrimEnd("\")) {
        Write-Host "Note: '$InstallDir' is not in your PATH. Add it to User PATH if needed."
    }
}
finally {
    if (Test-Path -LiteralPath $TempDir) {
        Remove-Item -LiteralPath $TempDir -Recurse -Force -ErrorAction SilentlyContinue
    }
}
