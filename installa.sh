#!/usr/bin/env bash
# Compila e installa per l'utente corrente. Nessun sudo.
set -euo pipefail
cd "$(dirname "$0")"
PATH="$HOME/.cargo/bin:$PATH" cargo build --release
apps=~/.local/share/applications; icone=~/.local/share/icons/hicolor/256x256/apps
mkdir -p ~/.local/bin "$apps" "$icone"
install -m755 target/release/larp-music ~/.local/bin/larp-music
install -m644 icona.png "$icone/larp-music.png"
cat > "$apps/larp-music.desktop" <<D
[Desktop Entry]
Type=Application
Name=larp-music
Comment=Apple Music for Linux
Exec=$HOME/.local/bin/larp-music
Icon=larp-music
Categories=AudioVideo;Audio;Player;
StartupWMClass=larp-music
D
echo "installed: larp-music"
