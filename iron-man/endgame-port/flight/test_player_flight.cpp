#include "player_flight.h"
#include <cassert>
#include <iostream>
using namespace rez85::flight;
int main(){
    for(float fps:{20.f,30.f,60.f,144.f,240.f}){
        Motion m;m.start(0);Input i{};i.position={0,0,1.5f};i.origin={0,0,1};i.ground=0;i.rootHeight=1;i.groundKnown=true;i.focus=true;i.dt=1.f/fps;i.forward=1;i.boost=true;
        for(int n=0;n<int(60*fps);n++){auto s=m.tick(i);assert(s.valid&&s.delta.norm()<=1.251f);i.position=i.position+s.delta;assert(i.position.y<=maxRadius+.002f);}
        assert(i.position.y>maxRadius-2);
        i.forward=0;i.vertical=1;i.groundKnown=false;
        for(int n=0;n<int(20*fps);n++){auto s=m.tick(i);assert(s.valid);i.position=i.position+s.delta;assert(i.position.z<=101.001f);}
        assert(i.position.z>100);
        i.vertical=-1; m.brake(); auto level=m.tick(i);assert(level.valid&&level.delta.z>=0);
        i.land=true;assert(!m.tick(i).valid);
        i.groundKnown=true;bool done=false;
        for(int n=0;n<int(45*fps);n++){auto s=m.tick(i);assert(s.valid&&s.delta.x==0&&s.delta.y==0);i.position=i.position+s.delta;assert(i.position.z>=1.059f);if(s.touchdown){done=true;break;}}
        assert(done);
        i.dt=INFINITY;assert(!m.tick(i).valid);
        i.dt=1;i.land=false;i.vertical=1;i.position={0,0,1.5f};i.brake=true;assert(m.tick(i).delta.norm()==0);
    }
    assert(stick(.12f,.12f).norm()==0);assert(stick(1,1).norm()<=1.001f);
    assert(stick(0,.5f).y>.38f&&stick(0,.5f).y<.40f);
    HoldChord h;assert(!h.tick(true,true,1));assert(!h.tick(true,true,1.2));assert(h.tick(true,true,1.3));assert(!h.tick(true,true,2));
    assert(!h.tick(false,true,3));assert(!h.tick(true,false,4));assert(!h.tick(true,true,5));assert(!h.tick(false,true,6));assert(!h.tick(true,true,7));assert(h.tick(true,true,7.3));
    Vec slide=tangent({1,1,.2f},{-1,0,0});assert(std::abs(slide.x)<.001f&&slide.y>.99f&&slide.z>.19f);
    assert(tangent({1,0,0},{-1,0,0}).norm()<.001f);
    assert(tangent({1,1,.2f},{0,0,0}).norm()==0);
    float a[6]={.25f,1.f,.5f,-.8f,0.f,0.f};
    auto gi=gameInputFrame(0x4|0x400|0x800|0x1000,a);
    assert(gi.buttons==(0x1000|0x100|0x200|0x40)&&gi.lx==.5f&&gi.ly==-.8f&&gi.rt==1.f);
    a[2]=INFINITY;assert(gameInputFrame(0,a).lx==0);
    std::cout<<"player flight: bounds, unknown floor, landing, analog input and chord passed\n";
}

