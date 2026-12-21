from pathlib import Path
from shutil import copyfile
src=Path("build/rez-menu/source/src")
for name in ("mk46_core.h","mark85.inl","flight_assist.h"):
    copyfile(Path('iron-man')/name,src/name)
def insert(file,anchor,line):
    p=src/file
    s=p.read_text(encoding='utf8')
    assert s.count(anchor)==1,anchor
    p.write_text(s.replace(anchor,line+'\n'+anchor),encoding='utf8')
insert('peds.cpp','#include "menu.h"','#include "mk46_core.h"\n#include "flight_assist.h"')
insert('peds.cpp','void tick(double now) {','#include "mark85.inl"')
insert('peds.cpp','    if (ui::hotkeyPressed(ui::Hotkey::RestoreCharacter))','    armor::tick();')
insert('main.cpp','#include "rez_radio.h"','namespace peds { int buildMark85(); }')
insert('main.cpp','    const int radioM','    const int armorM = peds::buildMark85();')
insert('main.cpp','            .link("Player & Movement"','            .link("Iron Man | Mark 85", armorM, "Equip, fly, check reactor and restore your character.")')
