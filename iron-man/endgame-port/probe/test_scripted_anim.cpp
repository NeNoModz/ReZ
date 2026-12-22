#include "scripted_anim_block.h"
#include <cassert>
#include <iostream>
#include <utility>
using namespace rez85::probe;
template<typename T>T field(const ScriptedAnimBlock& b,size_t off){
    T out{};std::memcpy(&out,b.bytes.data()+8+off,sizeof(out));return out;
}
int main(){
    for(bool loop:{false,true}){
        const auto b=makeScriptedAnim(0x12345678u,0x44443333u,loop);
        assert(field<uint32_t>(b,0)==0x12345678u);
        assert(field<uint32_t>(b,4)==0x44443333u);
        assert(field<float>(b,12)==1&&field<float>(b,16)==1);
        assert(field<float>(b,24)==.125f&&field<float>(b,28)==.125f);
        assert(field<int32_t>(b,32)==-1);
        assert(field<uint64_t>(b,48)==(loop?1u:0u));
        assert(field<uint64_t>(b,56)==1&&field<uint64_t>(b,64)==0x8000);
        assert(field<float>(b,72)==-1.f);
        bool used[256]{};
        for(auto [off,n]:{std::pair<int,int>{0,8},{12,4},{16,4},{24,4},{28,4},{32,4},{48,8},{56,8},{64,8},{72,4}})
            for(int i=0;i<n;++i)used[8+off+i]=true;
        for(size_t i=0;i<b.bytes.size();++i)if(!used[i])assert(b.bytes[i]==0);
    }
    std::cout<<"Scripted animation buffer: 2 modes, exact fields and zero padding passed\n";
}
