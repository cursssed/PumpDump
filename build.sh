#!/usr/bin/env bash
set -eu
mkdir -p build
cxx=${CXX:-x86_64-w64-mingw32-clang++}
flags=(-std=c++20 -DUNICODE -D_UNICODE -DNOMINMAX -Ivendor -Isrc -static -Wall -Wextra -O2)
"$cxx" "${flags[@]}" -c src/app.cpp -o build/app.o
"$cxx" -static -shared -s build/app.o -o build/PumpDump.dll -lgdiplus -lwinhttp -lwindowscodecs -lole32 -luuid -lgdi32 -luser32
if [[ ${1:-} == test ]]; then
 "$cxx" "${flags[@]}" tests/ledger.cpp -o build/ledger.exe
 ./build/ledger.exe
 "$cxx" "${flags[@]}" tests/host.cpp -o build/host.exe -luser32
 ./build/host.exe
 "$cxx" "${flags[@]}" tests/screens.cpp -o build/screens.exe -lgdiplus -lwinhttp -lwindowscodecs -lole32 -luuid -lgdi32 -luser32
 ./build/screens.exe
 "$cxx" "${flags[@]}" tests/console.cpp -o build/sandbox.exe
 "$cxx" "${flags[@]}" tests/navigation.cpp -o build/navigation.exe -lwinhttp -lwindowscodecs -lole32 -luuid
fi
if [[ ${1:-} == live ]]; then
 "$cxx" "${flags[@]}" tests/live.cpp -o build/live.exe -lwinhttp -lwindowscodecs -lole32 -luuid
 ./build/live.exe
 "$cxx" "${flags[@]}" tests/icons.cpp -o build/icons.exe -lwinhttp -lwindowscodecs -lole32 -luuid
 ./build/icons.exe
fi
