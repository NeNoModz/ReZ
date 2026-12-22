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
    assert(controllerBoost(0x40)&&!controllerBoost(0xc0)&&!controllerBoost(0x80)&&!controllerBoost(0x300));
    for(unsigned buttons=0;buttons<65536;++buttons){
        // Every controller-state combination is movement-only; no raw chord reaches the toggle.
        assert(controllerBoost(buttons)==((buttons&0xc0)==0x40));
        assert(!toggleRequested(false,false,true));
    }
    assert(toggleRequested(true,false,false)); // explicit menu action
    assert(toggleRequested(false,true,true)); // key 7 in foreground
    assert(!toggleRequested(false,true,false)); // ignore key 7 in other windows/menus
    assert(!toggleRequested(false,false,false));
    assert(clearanceLift(1.3f,0,.15f,1,.04f,0)>.15f);
    assert(clearanceLift(1.3f,0,2,1,.04f,0)==0);
    assert(clearanceLift(1.3f,0,.15f,1,.04f,-1)==0);
    assert(clearanceLift(5,0,.15f,1,.04f,0)==0);
    assert(clearanceLift(1.3f,0,.15f,1,.04f,0)<=.16f);
    {
        Motion m;m.start(0);
        Input i{};i.position={0,0,1.3f};i.origin=i.position;i.groundKnown=i.focus=true;i.ground=0;i.rootHeight=1;i.dt=.016f;i.forward=1;
        for(int n=0;n<90;n++){auto s=m.tick(i);assert(s.valid);i.position=i.position+s.delta;}
        assert(i.position.z>1.6f&&i.position.z<1.9f); // settle into clearance, not forced ascent
        i.position.z=10;i.strafe=1;i.boost=true;
        float roll=0;for(int n=0;n<90;n++){auto s=m.tick(i);assert(s.valid);i.position=i.position+s.delta;roll=std::max(roll,std::abs(s.bank));}
        assert(roll>.1f);
    }
    assert(!carrierJoint(0,-1,0,0).used); // no double root tilt
    assert(!carrierJoint(10,NAN,0,0).used);
    auto left=carrierJoint(10,0,0,0),right=carrierJoint(11,0,0,0);
    assert(left.used&&right.used&&std::abs(left.y+right.y)<.001f);
    assert(carrierJoint(10,-1.32f,0,0).x<left.x);
    assert(carrierJoint(18,0,0,0).x<carrierJoint(18,-1.32f,0,0).x);
    for(int j=0;j<23;j++)for(float p:{-2.f,-1.f,0.f,.2f})for(float b:{-1.f,0.f,1.f}){
        auto a=carrierJoint(j,p,b,100);assert(std::abs(a.x)<=.55f&&std::abs(a.y)<=.4f);}
    Vec slide=tangent({1,1,.2f},{-1,0,0});assert(std::abs(slide.x)<.001f&&slide.y>.99f&&slide.z>.19f);
    assert(tangent({1,0,0},{-1,0,0}).norm()<.001f);
    assert(tangent({1,1,.2f},{0,0,0}).norm()==0);
    float a[6]={.25f,1.f,.5f,-.8f,0.f,0.f};
    auto gi=gameInputFrame(0x4|0x400|0x800|0x1000,a);
    assert(gi.buttons==(0x1000|0x100|0x200|0x40)&&gi.lx==.5f&&gi.ly==-.8f&&gi.rt==1.f);
    a[2]=INFINITY;assert(gameInputFrame(0,a).lx==0);
    std::cout<<"player flight: bounds, unknown floor, landing, analog input and focus-chord removal passed\n";
}

