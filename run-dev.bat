@echo off
rem Runs PDF Studio from source and writes everything (build errors, warnings, runtime output) to logs\run-dev.log.
rem The window stays open at the end so errors can be read. Arguments are passed to the app, e.g.:
rem   run-dev.bat "C:\path\file.pdf"      run-dev.bat --edit "C:\path\file.pdf"
setlocal
cd /d "%~dp0"

set PDFSTUDIO_NO_MONITOR=1
set RUST_BACKTRACE=1
set CARGO_TERM_COLOR=never

if not exist logs mkdir logs
set LOG=%~dp0logs\run-dev.log

echo ==== PDF Studio dev run %DATE% %TIME% ==== > "%LOG%"
echo Folder: %CD% >> "%LOG%"
where cargo >> "%LOG%" 2>&1
if errorlevel 1 (
  echo Rust/cargo was not found. Install Rust from https://rustup.rs and reopen the terminal. >> "%LOG%"
  type "%LOG%"
  pause
  exit /b 1
)
cargo --version >> "%LOG%" 2>&1
rustc --version >> "%LOG%" 2>&1
rustup show active-toolchain >> "%LOG%" 2>&1
echo. >> "%LOG%"

echo Building and starting PDF Studio... output is also saved to logs\run-dev.log
echo.

rem PowerShell Tee-Object shows the output live and appends it to the log at the same time.
powershell -NoProfile -ExecutionPolicy Bypass -Command ^
  "$ErrorActionPreference='Continue';" ^
  "& cargo run --release -- %* 2>&1 | ForEach-Object { \"$_\" } | Tee-Object -FilePath $env:LOG -Append;" ^
  "exit $LASTEXITCODE"
set EXITCODE=%ERRORLEVEL%

echo. >> "%LOG%"
echo ==== Exit code %EXITCODE% ==== >> "%LOG%"

rem Include the app's own crash log if it wrote one.
if exist "%APPDATA%\PDF Studio\crash.log" (
  echo. >> "%LOG%"
  echo ==== %%APPDATA%%\PDF Studio\crash.log ==== >> "%LOG%"
  type "%APPDATA%\PDF Studio\crash.log" >> "%LOG%"
)

echo.
if "%EXITCODE%"=="0" (
  echo Finished. Log: %LOG%
) else (
  echo Something failed ^(exit code %EXITCODE%^). Send this file: %LOG%
)
pause
endlocal
