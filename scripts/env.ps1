# Dev environment for PkgMngr. Usage: . .\scripts\env.ps1
$env:RUSTUP_HOME = 'D:\apps\rust\rustup'
$env:CARGO_HOME  = 'D:\apps\rust\cargo'
$env:PATH = 'D:\apps\rust\cargo\bin;C:\Program Files (x86)\Microsoft Visual Studio\Installer;' + $env:PATH
$vc = 'D:\apps\BuildTools\VC\Auxiliary\Build\vcvars64.bat'
$prev = $ErrorActionPreference; $ErrorActionPreference = 'Continue'
cmd /c "`"$vc`" >nul 2>nul && set" 2>$null | ForEach-Object { if ($_ -match '^(INCLUDE|LIB|LIBPATH|PATH|WindowsSdkDir|WindowsSDKVersion|VCINSTALLDIR)=(.*)$') { Set-Item "env:$($Matches[1])" $Matches[2] } }
$ErrorActionPreference = $prev
