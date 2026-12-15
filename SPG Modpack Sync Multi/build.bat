@echo off
rem Compila los tres jars en dist\. Necesita un JDK 17 o superior con javac y jar en el PATH.
setlocal
cd /d "%~dp0"
set VERSION=1.0

if exist build rmdir /s /q build
if exist dist rmdir /s /q dist
mkdir build\classes dist

dir /s /b src\*.java > build\sources.txt
javac --release 17 -encoding UTF-8 -d build\classes @build\sources.txt || exit /b 1

for %%L in (Minecraft PolyMC Prism) do (
    (
        echo Main-Class: com.forgesync.%%LAgent
        echo Premain-Class: com.forgesync.%%LAgent
        echo Implementation-Title: SPG Modpack Sync ^(%%L^)
        echo Implementation-Version: %VERSION%
    ) > build\MANIFEST-%%L.MF
    jar --create --file dist\SPGModpackSync-%%L-%VERSION%.jar --manifest build\MANIFEST-%%L.MF -C build\classes . || exit /b 1
)

rmdir /s /q build
dir dist
