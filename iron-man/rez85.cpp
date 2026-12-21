// Experimental offline ViceHook controller for the user-converted rezmk85 model.
#define NOMINMAX
#include <windows.h>
#include <cstring>
#include <cstdint>
#include <type_traits>
#include "mk46_core.h"
using namespace mk46;
using U=uint64_t;
struct Entity { U a,b; };
struct V { float x,y,z,w; };
extern "C" {
__declspec(dllimport) void scriptRegister(HMODULE, void(*)());
__declspec(dllimport) void scriptUnregister(HMODULE);
__declspec(dllimport) void scriptWait(DWORD);
__declspec(dllimport) void nativeInit(U);
__declspec(dllimport) void nativePush64(U);
__declspec(dllimport) U* nativeCall();
}
template<class T> void arg(T x){
    static_assert(sizeof(x)<=16);
    U cells[2]={}; std::memcpy(cells,&x,sizeof(x)); nativePush64(cells[0]);
    if constexpr(sizeof(x)>8)nativePush64(cells[1]);
}
template<class T=void,class... A> T call(U id,A... a){
    nativeInit(id); (arg(a),...); auto* result=nativeCall();
    if constexpr(!std::is_void_v<T>){T x{};if(result)std::memcpy(&x,result,sizeof(x));return x;}
}
static bool key(int k){return (GetAsyncKeyState(k)&0x8000)!=0;}
static void glow(V p,float radius,float intensity){
    call(0xF206D80B2D261FB3ULL,p,105,210,255,radius,intensity);
}
static void loop(){
    Controller suit;
    Entity last{};
    bool toggle=false,fly=false;
    float lift=0;
    Output state;
    for(;;){
        scriptWait(0);
        DWORD pid=0; GetWindowThreadProcessId(GetForegroundWindow(),&pid);
        if(pid!=GetCurrentProcessId())continue;
        float dt=call<float>(0xEB31C3C7A18DFDD6ULL);
        if(!(dt>0 && dt<1))continue;
        bool arm=key(VK_F6),launch=key(VK_F7);
        bool change=arm&&!toggle,thrust=launch&&!fly;
        toggle=arm;fly=launch;
        if(!change&&state.mode==Mode::Off)continue;
        auto ped=call<Entity>(0x6471F11FF69D8A77ULL);
        auto model=(ped.a||ped.b)?call<U>(0x6DEF2C9A2589560CULL,ped):0;
        if((model!=0x5CD86381D74039F8ULL && uint32_t(model)!=0x0B8183B0u) ||
           call<int>(0x18AFB44582A4E077ULL,ped)||call<int>(0xE2DA35F466854298ULL,ped,0,0,0)||
           (state.mode!=Mode::Off&&(last.a!=ped.a||last.b!=ped.b))){
            suit=Controller{}; state={};lift=0;continue;
        }
        last=ped;
        Input in{};in.dt=dt;in.assetReady=in.rigReady=true;
        in.altitude=call<float>(0x5F709C16F2C4A451ULL,ped,0);
        in.groundKnown=std::isfinite(in.altitude)&&in.altitude>=0;
        lift=std::max(0.f,lift-dt);
        in.grounded=in.groundKnown&&in.altitude<1.12f&&lift<=0;
        in.suitUp=change&&state.mode==Mode::Off;in.suitDown=change&&!in.suitUp;
        in.takeoff=thrust&&state.mode==Mode::Grounded;in.land=thrust&&state.applyFlight;
        auto rot=call<V>(0xA7D6A859FDAD2D4AULL,2);
        float yaw=rot.z*0.017453293f,pitch=rot.x*0.017453293f;
        Vec forward{-sinf(yaw)*cosf(pitch),cosf(yaw)*cosf(pitch),sinf(pitch)};
        Vec right{cosf(yaw),sinf(yaw),0};
        if(!forward.finite())continue;
        in.move=forward*float(key('W')-key('S'))+right*float(key('D')-key('A'))+Vec{0,0,float(key(VK_SPACE)-key(VK_CONTROL))};
        in.boost=key(VK_SHIFT);in.repulsor=key('J');in.unibeam=key('K');
        state=suit.tick(in);
        if(state.mode==Mode::Off)continue;
        if(in.takeoff&&state.applyFlight)lift=.38f;
        auto offset=[&](float x,float y,float z){return call<V>(0x4F1ED7B7E7660CD7ULL,ped,V{x,y,z,0});};
        V chest=offset(0,.23f,.4f);
        glow(chest,.55f,state.deployment*(1+state.charge*4));
        if(state.applyFlight){
            Vec v=state.velocity;
            call(0x91692E90E3664484ULL,ped,V{v.x,v.y,lift>0?7.f:v.z+.15f,0});
            glow(offset(0,0,-1),1.4f,3.f);
        }
        if(state.handPulse||state.chestPulse){
            V p=state.chestPulse?chest:offset(.38f,.45f,.2f);
            int count=state.chestPulse?20:5;
            for(int i=0;i<count;++i){
                glow(p,state.chestPulse?2.f:1.f,6.f);
                p.x+=forward.x;p.y+=forward.y;p.z+=forward.z;
            }
        }
    }
}
BOOL WINAPI DllMain(HMODULE h,DWORD why,LPVOID){
    if(why==DLL_PROCESS_ATTACH)scriptRegister(h,loop);
    if(why==DLL_PROCESS_DETACH)scriptUnregister(h);
    return TRUE;
}
