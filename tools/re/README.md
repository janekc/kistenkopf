# Reverse-engineering pipeline

Reproduces `decompiled/` and `assets/maps/` from `assets/original/boxhead.swf`.
Requires Java 17+ and [JPEXS FFDec](https://github.com/jindrapetrik/jpexs-decompiler) 26.x (`ffdec-cli.jar`).

```sh
FF=path/to/ffdec-cli.jar
# 1. FFDec's AS1/2 deobfuscator stalls on the 4.6 MB model-data script in sprite 755; strip it first
python3 -I tools/re/strip_big_doaction.py assets/original/boxhead.swf /tmp/stripped.swf
java -jar $FF -config autoDeobfuscate=1,simplifyExpressions=1 -onerror ignore -export script decompiled /tmp/stripped.swf
# 2. sounds, texts and the (unstripped) model data
java -jar $FF -onerror ignore -export sound,text decompiled assets/original/boxhead.swf
java -jar $FF -onerror ignore -export script /tmp/raw assets/original/boxhead.swf
cp /tmp/raw/scripts/DefineSprite_755_*/frame_1/DoAction.as decompiled/models/xsi_model_data.as
python3 -I tools/re/xsi_info.py decompiled/models/xsi_model_data.as > decompiled/models/xsi_info.json
python3 -I tools/re/gen_gun_offsets.py decompiled/models/xsi_info.json src/sim/gun_offsets.rs
# 3. room layouts
java -jar $FF -swf2xml assets/original/boxhead.swf /tmp/boxhead.xml
python3 -I tools/re/rooms.py /tmp/boxhead.xml assets/maps
```
