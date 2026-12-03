#!/usr/bin/env sh
# Convert the sound effects extracted from the original SWF
# (decompiled/sounds/NNN_Name.wav.mp3) into OGG files named after their
# linkage ids (assets/sfx/Name.ogg). macroquad cannot decode MP3.
# The output is git-ignored: these are the original game's assets.
set -eu
cd "$(dirname "$0")/.."
command -v ffmpeg >/dev/null || { echo "ffmpeg is required" >&2; exit 1; }
mkdir -p assets/sfx
for f in decompiled/sounds/*_*.wav.mp3; do
    name=$(basename "$f" .wav.mp3)
    name=${name#*_}
    ffmpeg -loglevel error -y -i "$f" -ac 1 -ar 22050 -c:a libvorbis -q:a 4 "assets/sfx/$name.ogg"
done
echo "converted $(ls assets/sfx | wc -l) samples into assets/sfx/"
