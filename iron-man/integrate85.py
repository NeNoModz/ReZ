from pathlib import Path
from shutil import copyfile
src=Path("build/rez-menu/source/src")
for name in ("mk46_core.h","mark85.inl","flight_assist.h","flight_v2.h","flight_pose.inl","flight_pose_api.inl"):
    copyfile(Path('iron-man')/name,src/name)
for name in ("carrier_probe.h","carrier_native.inl","scripted_anim_block.h"):
    copyfile(Path('iron-man/endgame-port/probe')/name,src/name)
for name in ("player_flight.h","player_flight_native.inl"):
    copyfile(Path('iron-man/endgame-port/flight')/name,src/name)
def insert(file,anchor,line):
    p=src/file
    s=p.read_text(encoding='utf8')
    assert s.count(anchor)==1,anchor
    p.write_text(s.replace(anchor,line+'\n'+anchor),encoding='utf8')
insert('peds.cpp','#include "menu.h"','#include "mk46_core.h"\n#include "flight_assist.h"\n#include "flight_v2.h"\n#include "carrier_probe.h"\n#include "scripted_anim_block.h"\n#include "player_flight.h"')
insert('peds.cpp','namespace peds {','namespace bodyshape { bool armorPoseSet(const Ped&,int,float,float,float,float); }')
p=src/'peds.cpp'
s=p.read_text(encoding='utf8')
s=s.replace('namespace peds {','namespace peds {\nstatic bool carrierRestoreBlocked();',1)
s=s.replace('void restoreOriginal() {','void restoreOriginal() {\n    if (carrierRestoreBlocked()) return;',1)
p.write_text(s,encoding='utf8')
insert('peds.cpp','void tick(double now) {','#include "mark85.inl"')
insert('peds.cpp','    if (ui::hotkeyPressed(ui::Hotkey::RestoreCharacter))','    carrierdiag::recover();\n    armor::tick();')
insert('main.cpp','#include "rez_radio.h"','namespace peds { int buildMark85(); }')
insert('main.cpp','    const int radioM','    const int armorM = peds::buildMark85();')
insert('main.cpp','            .link("Player & Movement"','            .link("Iron Man | Mark 85", armorM, "Equip, fly, check reactor and restore your character.")')

insert('bodyshape.cpp','#include "menu.h"','#include "player_flight.h"')
insert('bodyshape.cpp','void poseCallback(uintptr_t skel) {','#include "flight_pose.inl"')
p=src/'bodyshape.cpp'
s=p.read_text(encoding='utf8')
s=s.replace('        hipPose(skel);','        armorPoseCallback(skel);\n        hipPose(skel);')
s=s.replace('        g_poseFault.store(1);','        g_poseFault.store(1);',1)
p.write_text(s,encoding='utf8')
insert('bodyshape.cpp','bool supported(std::string* why) {','#include "flight_pose_api.inl"')
insert('peds.cpp','#include "mark85.inl"','') if False else None
insert('main.cpp','namespace peds { int buildMark85(); }','namespace peds { void armorStop(); }')
insert('main.cpp','            bogdy::holdInput(false);','            peds::armorStop();')



# REZ85 flight input: sample the layer's original GameInput reading before filters.
insert('core.h','bool cameraPadKept();','bool readFlightLayerPad(uint32_t state[7]);')
insert('pads.cpp','bool cameraPadKept() { return g_filterEnabled && !g_stubs.empty(); }',"""bool readFlightLayerPad(uint32_t state[7]) {
    if (!g_giInput || g_giUnreachable) return false;
    static bool fault=false;
    if(fault)return false;
    const int result=giLayerPadGuarded(state);
    if(result<0){fault=true;util::log("REZ85: GameInput flight fallback unavailable");}
    return result==1;
}""")
insert('pads.cpp','bool cameraPadKept() { return true; }  // the simulated game reads no pad of its own: nothing turns twice','bool readFlightLayerPad(uint32_t state[7]) { (void)state; return false; }')
