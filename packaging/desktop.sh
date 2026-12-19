#!/bin/sh
# Usage: desktop.sh /absolute/path/to/ar-midea [tray]
set -eu
case "$1" in
    *'"'*|*'%'*|*'$'*|*'\'*|*'`'*) echo 'Unsupported path for a desktop launcher.' >&2; exit 1;;
esac
case "${2:-}" in
    tray) extra=" --tray";;
    '') extra="";;
    *) exit 2;;
esac
cat <<EOF
[Desktop Entry]
Type=Application
Version=1.0
Name=Midea AC Linux
GenericName=Air conditioner control
GenericName[pt]=Controle do ar-condicionado
Comment=Control your Midea AC and check energy use over the local network
Comment[pt]=Controle seu ar Midea e acompanhe o consumo pela rede local
Exec="$1"$extra
Icon=br.local.ArMidea
Terminal=false
StartupNotify=false
StartupWMClass=Ar-midea
Categories=Utility;
Keywords=air;conditioner;AC;Midea;SmartHome;climate;temperature;Ecomaster;
Keywords[pt]=ar;condicionado;Midea;SmartHome;clima;temperatura;Ecomaster;
EOF
if [ -n "$extra" ]; then
    echo 'X-GNOME-Autostart-enabled=true'
else
    cat <<EOF
Actions=Guide;Demo;

[Desktop Action Guide]
Name=Connection guide
Name[pt]=Guia rápido de conexão
Exec="$1" --guide

[Desktop Action Demo]
Name=Try demo mode
Name[pt]=Experimentar demonstração
Exec="$1" --demo
EOF
fi
