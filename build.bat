@echo off
rem Builds the single portable publish\PdfStudio.exe (PDFium is embedded in the EXE).
setlocal
cd /d "%~dp0"

where cargo >nul 2>nul
if errorlevel 1 (
  echo Rust is not installed. Install it from https://rustup.rs ^(default MSVC toolchain^), then run build.bat again.
  exit /b 1
)

if not exist vendor\pdfium\windows\pdfium.dll (
  echo Downloading the PDFium engine...
  powershell -NoProfile -ExecutionPolicy Bypass -Command ^
    "$ErrorActionPreference='Stop';" ^
    "$t=Join-Path $env:TEMP 'pdfium-win-x64.tgz';" ^
    "Invoke-WebRequest 'https://github.com/bblanchon/pdfium-binaries/releases/latest/download/pdfium-win-x64.tgz' -OutFile $t;" ^
    "$d=Join-Path $env:TEMP 'pdfium-win-x64';" ^
    "New-Item -ItemType Directory -Force $d | Out-Null; tar -xzf $t -C $d;" ^
    "New-Item -ItemType Directory -Force 'vendor\pdfium\windows' | Out-Null;" ^
    "Copy-Item (Join-Path $d 'bin\pdfium.dll') 'vendor\pdfium\windows\pdfium.dll' -Force"
  if errorlevel 1 exit /b 1
)

cargo build --release
if errorlevel 1 exit /b 1

if exist publish rmdir /s /q publish
mkdir publish
copy /y target\release\PdfStudio.exe publish\PdfStudio.exe >nul

if exist signing\sign.ps1 (
  powershell -NoProfile -ExecutionPolicy Bypass -File signing\sign.ps1 publish\PdfStudio.exe
)

echo.
echo Built publish\PdfStudio.exe
for %%F in (publish\PdfStudio.exe) do echo Size: %%~zF bytes
endlocal
