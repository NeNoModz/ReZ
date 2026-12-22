#pragma once
#include <array>
#include <cstdint>
#include <cstring>
// Settings layout documented by ViceHook, 0x000NULL/vicehook at
// b6695dbd2a27e79718d24f888623229fc720f272, menu/pages/animations.cpp (MIT).
// See bundled NOTICE-ViceHook.txt. This is the parameter buffer only, not game assets.
namespace rez85::probe {
struct alignas(16) ScriptedAnimBlock {
    std::array<uint8_t,256> bytes{};
};
inline ScriptedAnimBlock makeScriptedAnim(uint32_t dict,uint32_t clip,bool loop){
    ScriptedAnimBlock b{};
    auto write=[&](size_t offset,const auto& v){ std::memcpy(b.bytes.data()+8+offset,&v,sizeof(v)); };
    write(0,dict);write(4,clip);
    const float one=1.f,blend=.125f,end=-1.f;
    const int32_t duration=-1;
    const uint64_t repeat=loop?1:0,mode=1,flags=0x8000;
    write(12,one);write(16,one);write(24,blend);write(28,blend);
    write(32,duration);write(48,repeat);write(56,mode);write(64,flags);write(72,end);
    return b;
}
static_assert(sizeof(ScriptedAnimBlock)==256 && alignof(ScriptedAnimBlock)==16);
}
