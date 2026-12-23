@echo off
chcp 65001 >nul
cd /d "%~dp0"
echo === VECTOR ARENA v2.0 デスクトップ版(CPU対戦)を起動します ===
where cargo >nul 2>nul || (echo Rustが必要です。https://rustup.rs からインストールしてください & pause & exit /b 1)
cargo run --release -p arena-client
pause
